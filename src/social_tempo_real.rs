use std::time::Duration;

use futures::FutureExt;
use rust_socketio::{
    asynchronous::{Client, ClientBuilder},
    Payload, TransportType,
};
use serde::Deserialize;
use serde_json::json;
use tokio::{
    runtime::Handle,
    sync::{mpsc, oneshot, watch},
    time::{interval_at, sleep, timeout, Instant},
};

use crate::{
    comandos::social_launcher::{AtividadeSocialLauncherApi, MensagemChatLauncherApi},
    dome_social::{api_publica, ServicoSocial},
};

const HEARTBEAT: Duration = Duration::from_secs(20);
const LIMITE_CONEXAO: Duration = Duration::from_secs(8);

#[derive(Clone, PartialEq, Eq)]
struct Sessao {
    perfil: String,
    geracao: u64,
}

pub(crate) struct CanalSocial {
    sessao: watch::Sender<Option<Sessao>>,
    atividade: watch::Sender<AtividadeSocialLauncherApi>,
    conexao: watch::Receiver<Option<(u64, Client)>>,
}

pub(crate) struct EventoSocial {
    pub geracao: u64,
    pub evento: Evento,
}

pub(crate) enum Evento {
    Conectado,
    Desconectado,
    Amigos,
    Mensagem(MensagemChatLauncherApi),
    Transferencias,
    Compartilhamentos,
    FalhaTransferencia(FalhaTransferencia),
}

#[derive(Deserialize)]
struct NovaMensagem {
    mensagem: MensagemChatLauncherApi,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FalhaTransferencia {
    pub pedido_id: String,
    pub mensagem: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RespostaTransferencia {
    sucesso: bool,
    erro: Option<String>,
    pub pedido_id: Option<String>,
    pub token_upload: Option<String>,
}

pub(crate) struct ClienteSocial(Client);

impl ClienteSocial {
    pub(crate) async fn confirmar(
        &self,
        evento: &'static str,
        dados: serde_json::Value,
    ) -> Result<RespostaTransferencia, String> {
        let limite = Duration::from_secs(15);
        let (enviar, receber) = oneshot::channel();
        let mut enviar = Some(enviar);
        timeout(limite, async {
            self.0
                .emit_with_ack(evento, dados, limite, move |dados, _| {
                    let enviar = enviar.take();
                    async move {
                        if let Some(enviar) = enviar {
                            let _ = enviar.send(conteudo_ack(dados));
                        }
                    }
                    .boxed()
                })
                .await
                .map_err(|_| "Conexão social indisponível.")?;
            let resposta: RespostaTransferencia = receber
                .await
                .ok()
                .flatten()
                .ok_or("A Dome não retornou uma resposta à transferência.")?;
            if resposta.sucesso {
                Ok(resposta)
            } else {
                Err(resposta
                    .erro
                    .unwrap_or_else(|| "A Dome recusou a operação.".into()))
            }
        })
        .await
        .map_err(|_| "A Dome demorou para confirmar a transferência.")?
    }

    pub(crate) async fn informar_falha(&self, pedido: &str, mensagem: &str) {
        let _ = timeout(
            LIMITE_CONEXAO,
            self.0.emit(
                "social:sync:falha",
                json!({ "pedidoId": pedido, "mensagem": mensagem }),
            ),
        )
        .await;
    }
}

fn conteudo<T: serde::de::DeserializeOwned>(dados: Payload) -> Option<T> {
    let Payload::Text(valores) = dados else {
        return None;
    };
    serde_json::from_value(valores.into_iter().next()?).ok()
}

fn conteudo_ack(dados: Payload) -> Option<RespostaTransferencia> {
    let Payload::Text(valores) = dados else {
        return None;
    };
    let primeiro = valores.into_iter().next()?;
    // rust_socketio entrega os argumentos serializados do ACK como um único valor JSON.
    let resposta = match primeiro {
        serde_json::Value::Array(argumentos) => argumentos.into_iter().next()?,
        resposta => resposta,
    };
    serde_json::from_value(resposta).ok()
}

impl CanalSocial {
    pub fn novo(runtime: &Handle, servico: ServicoSocial) -> (Self, mpsc::Receiver<EventoSocial>) {
        let (sessao, sessoes) = watch::channel(None);
        let (atividade, atividades) = watch::channel(AtividadeSocialLauncherApi::launcher());
        let (enviar, receber) = mpsc::channel(128);
        let (publicar_conexao, conexao) = watch::channel(None);
        runtime.spawn(supervisionar(
            servico,
            sessoes,
            atividades,
            enviar,
            publicar_conexao,
        ));
        (
            Self {
                sessao,
                atividade,
                conexao,
            },
            receber,
        )
    }

    pub fn atualizar_sessao(&self, perfil: Option<&str>, geracao: u64) {
        let proxima = perfil.map(|perfil| Sessao {
            perfil: perfil.into(),
            geracao,
        });
        self.sessao.send_if_modified(|atual| {
            if *atual == proxima {
                return false;
            }
            *atual = proxima;
            true
        });
    }

    pub(crate) fn cliente(&self, geracao: u64) -> Option<ClienteSocial> {
        let conexao = self.conexao.borrow();
        let (atual, cliente) = conexao.as_ref()?;
        (*atual == geracao).then(|| ClienteSocial(cliente.clone()))
    }

    pub fn atualizar_atividade(&self, atividade: AtividadeSocialLauncherApi) {
        self.atividade.send_if_modified(|atual| {
            if *atual == atividade {
                return false;
            }
            *atual = atividade;
            true
        });
    }
}

async fn supervisionar(
    servico: ServicoSocial,
    mut sessoes: watch::Receiver<Option<Sessao>>,
    mut atividades: watch::Receiver<AtividadeSocialLauncherApi>,
    enviar: mpsc::Sender<EventoSocial>,
    conexao_ativa: watch::Sender<Option<(u64, Client)>>,
) {
    let mut intervalo_reconexao = Duration::from_secs(1);
    loop {
        let sessao = sessoes.borrow_and_update().clone();
        let Some(sessao) = sessao else {
            intervalo_reconexao = Duration::from_secs(1);
            if sessoes.changed().await.is_err() || enviar.is_closed() {
                return;
            }
            continue;
        };

        let (notificar, mut notificacoes) = mpsc::channel(128);
        let tentativa = async {
            let token = servico.token_para_perfil(&sessao.perfil).await.ok()?;
            let cliente = conectar(&token, notificar).await?;
            Some((cliente, token))
        };
        let conexao = tokio::select! {
            alteracao = sessoes.changed() => {
                if alteracao.is_err() { return; }
                intervalo_reconexao = Duration::from_secs(1);
                continue;
            }
            _ = enviar.closed() => return,
            resultado = tentativa => resultado,
        };

        if let Some((cliente, token)) = conexao {
            let contexto = ContextoConexao {
                servico: &servico,
                sessao: &sessao,
                enviar: &enviar,
                token,
                conexao: &conexao_ativa,
            };
            let conectado = receber_eventos(
                &cliente,
                &contexto,
                &mut sessoes,
                &mut atividades,
                &mut notificacoes,
            )
            .await;
            conexao_ativa.send_replace(None);
            let _ = timeout(Duration::from_secs(3), cliente.disconnect()).await;
            if conectado {
                intervalo_reconexao = Duration::from_secs(1);
                let _ = enviar
                    .send(EventoSocial {
                        geracao: sessao.geracao,
                        evento: Evento::Desconectado,
                    })
                    .await;
            }
        }
        let Ok(mudou) = sessoes.has_changed() else {
            return;
        };
        if mudou || sessoes.borrow().as_ref() != Some(&sessao) {
            intervalo_reconexao = Duration::from_secs(1);
            continue;
        }
        tokio::select! {
            alteracao = sessoes.changed() => {
                if alteracao.is_err() { return; }
                intervalo_reconexao = Duration::from_secs(1);
            }
            _ = enviar.closed() => return,
            _ = sleep(intervalo_reconexao) => {
                intervalo_reconexao = (intervalo_reconexao * 2).min(Duration::from_secs(30));
            }
        }
    }
}

async fn conectar(token: &str, notificar: mpsc::Sender<Evento>) -> Option<Client> {
    for transporte in [TransportType::Websocket, TransportType::Polling] {
        let abriu = notificar.clone();
        let fechou = notificar.clone();
        let falhou = notificar.clone();
        let amigos = notificar.clone();
        let chat = notificar.clone();
        let sync_pedido = notificar.clone();
        let sync_status = notificar.clone();
        let sync_falha = notificar.clone();
        let compartilhamentos = notificar.clone();
        let socket = ClientBuilder::new(api_publica())
            .transport_type(transporte)
            .auth(json!({ "accessToken": token }))
            .reconnect(false)
            .reconnect_on_disconnect(false)
            .on("open", move |_, _| {
                notificar_evento(abriu.clone(), Evento::Conectado).boxed()
            })
            .on("close", move |_, _| {
                notificar_evento(fechou.clone(), Evento::Desconectado).boxed()
            })
            .on("error", move |_, _| {
                notificar_evento(falhou.clone(), Evento::Desconectado).boxed()
            })
            .on("social:amigos:atualizar", move |_, _| {
                notificar_evento(amigos.clone(), Evento::Amigos).boxed()
            })
            .on("social:chat:nova", move |payload, _| {
                let chat = chat.clone();
                async move {
                    if let Some(NovaMensagem { mensagem }) = conteudo(payload) {
                        notificar_evento(chat, Evento::Mensagem(mensagem)).await;
                    }
                }
                .boxed()
            })
            .on("social:compartilhamentos:atualizar", move |_, _| {
                notificar_evento(compartilhamentos.clone(), Evento::Compartilhamentos).boxed()
            })
            .on("social:sync:pedido", move |_, _| {
                notificar_evento(sync_pedido.clone(), Evento::Transferencias).boxed()
            })
            .on("social:sync:status", move |_, _| {
                notificar_evento(sync_status.clone(), Evento::Transferencias).boxed()
            })
            .on("social:sync:falha", move |dados, _| {
                let notificar = sync_falha.clone();
                async move {
                    if let Some(falha) = conteudo(dados) {
                        notificar_evento(notificar, Evento::FalhaTransferencia(falha)).await;
                    }
                }
                .boxed()
            });
        if let Ok(Ok(cliente)) = timeout(LIMITE_CONEXAO, socket.connect()).await {
            return Some(cliente);
        }
    }
    None
}

async fn notificar_evento(canal: mpsc::Sender<Evento>, evento: Evento) {
    let _ = canal.send(evento).await;
}

struct ContextoConexao<'a> {
    servico: &'a ServicoSocial,
    sessao: &'a Sessao,
    enviar: &'a mpsc::Sender<EventoSocial>,
    token: String,
    conexao: &'a watch::Sender<Option<(u64, Client)>>,
}

async fn receber_eventos(
    cliente: &Client,
    contexto: &ContextoConexao<'_>,
    sessoes: &mut watch::Receiver<Option<Sessao>>,
    atividades: &mut watch::Receiver<AtividadeSocialLauncherApi>,
    notificacoes: &mut mpsc::Receiver<Evento>,
) -> bool {
    let mut conectado = false;
    let mut batimentos = interval_at(Instant::now() + HEARTBEAT, HEARTBEAT);
    let limite = sleep(LIMITE_CONEXAO);
    tokio::pin!(limite);
    loop {
        tokio::select! {
            _ = sessoes.changed() => break,
            _ = contexto.enviar.closed() => break,
            _ = &mut limite, if !conectado => break,
            mudou = atividades.changed(), if conectado => {
                if mudou.is_err() || !publicar_presenca(cliente, atividades).await {
                    break;
                }
            }
            _ = batimentos.tick(), if conectado => {
                let token_atual = contexto.servico.token_para_perfil(&contexto.sessao.perfil);
                if !matches!(timeout(LIMITE_CONEXAO, token_atual).await, Ok(Ok(atual)) if atual == contexto.token)
                    || !publicar_presenca(cliente, atividades).await
                {
                    break;
                }
            }
            evento = notificacoes.recv() => {
                let Some(evento) = evento else { break };
                match evento {
                    Evento::Conectado => {
                        if !publicar_presenca(cliente, atividades).await {
                            break;
                        }
                        conectado = true;
                        contexto.conexao.send_replace(Some((contexto.sessao.geracao, cliente.clone())));
                        batimentos.reset();
                    }
                    Evento::Desconectado => break,
                    _ if !conectado => continue,
                    _ => {}
                }
                if contexto.enviar.send(EventoSocial { geracao: contexto.sessao.geracao, evento }).await.is_err() {
                    break;
                }
            }
        }
    }
    conectado
}

async fn publicar_presenca(
    cliente: &Client,
    atividades: &mut watch::Receiver<AtividadeSocialLauncherApi>,
) -> bool {
    let mut atividade = atividades.borrow_and_update().clone();
    atividade.atualizado_em = chrono::Utc::now().to_rfc3339();
    let payload =
        json!({ "emJogo": atividade.instancia_id.is_some(), "atividadeAtual": atividade });
    matches!(
        timeout(
            LIMITE_CONEXAO,
            cliente.emit("social:presenca:heartbeat", payload)
        )
        .await,
        Ok(Ok(()))
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn interpreta_argumentos_do_ack_socket_io() {
        let ack = Payload::from(r#"[{"sucesso":true,"pedidoId":"pedido","tokenUpload":"token"}]"#);
        let resposta = conteudo_ack(ack).unwrap();
        assert!(resposta.sucesso);
        assert_eq!(resposta.pedido_id.as_deref(), Some("pedido"));
        assert_eq!(resposta.token_upload.as_deref(), Some("token"));
    }
}
