use std::{
    collections::HashMap,
    future::Future,
    sync::{Arc, Mutex},
};

use gpui::{Context, Window};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::{
    comandos::social_launcher::{
        self as api,
        pacotes_sociais::{PreviaSocial, Temporario},
        vinculos_sociais::{self, VinculoSocial},
    },
    dome_social::{api_publica, ServicoSocial},
};

use super::{transferencias::Progresso, Launcher};

mod tela;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Publicacao {
    id: String,
    nome: String,
    dono: String,
    instancia_id: Option<String>,
    versao: Option<Versao>,
    #[serde(default)]
    membros: Vec<String>,
    #[serde(default)]
    convidados: Vec<String>,
    #[serde(default)]
    convites: Vec<Convite>,
    #[serde(default)]
    nomes_membros: HashMap<String, String>,
    #[serde(default)]
    convite_pendente: bool,
    publica_amigos: Option<bool>,
}

#[derive(Clone, Deserialize)]
struct Versao {
    numero: u32,
    previa: PreviaSocial,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Convite {
    id: String,
    expira_em: String,
    usos: u32,
    limite_usos: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Alteracoes {
    instancia_id: Option<String>,
    adicionados: Vec<String>,
    alterados: Vec<String>,
    removidos: Vec<String>,
    conflitos: Vec<String>,
}

struct Recebimento {
    id: String,
    nome: String,
    versao: Versao,
    alteracoes: Alteracoes,
    publico: bool,
    aceita_conflitos: bool,
}

#[derive(Clone)]
pub(super) struct Preparacao {
    id: String,
    instancia_id: String,
    tornar_publica: bool,
}

#[derive(Deserialize)]
struct Lista {
    itens: Vec<Publicacao>,
}

#[derive(Deserialize)]
struct Criada {
    id: String,
}

#[derive(Deserialize)]
struct Link {
    convite: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envio {
    pedido_id: String,
    token_upload: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Download {
    pedido_id: String,
    token_download: String,
    versao: u32,
    previa: PreviaSocial,
}

#[derive(Default)]
pub(super) struct Compartilhamentos {
    aberto: bool,
    focar_ao_abrir: bool,
    itens: Vec<Publicacao>,
    link: Option<String>,
    erro: Option<String>,
    mensagem: Option<String>,
    ocupacao: Option<&'static str>,
    pedido_ativo: Arc<Mutex<Option<String>>>,
    progresso: Option<Progresso>,
    cancelamento: CancellationToken,
    consulta: u64,
    recebimento: Option<Recebimento>,
    convidando: Option<String>,
}

impl Compartilhamentos {
    pub(super) fn em_curso(&self) -> bool {
        self.ocupacao.is_some()
    }

    pub(super) fn cancelar(&self) {
        self.cancelamento.cancel();
    }

    pub(super) fn publico(&self, instancia: &str) -> Option<&str> {
        self.itens
            .iter()
            .find(|item| {
                item.publica_amigos == Some(true)
                    && item.versao.is_some()
                    && item.instancia_id.as_deref() == Some(instancia)
            })
            .map(|item| item.id.as_str())
    }
}

struct Sessao {
    servico: ServicoSocial,
    perfil: String,
    base: String,
    pedido_ativo: Arc<Mutex<Option<String>>>,
}

impl Sessao {
    fn acompanhar(&self, id: &str) {
        *self
            .pedido_ativo
            .lock()
            .unwrap_or_else(|erro| erro.into_inner()) = Some(id.to_owned());
    }

    async fn chamar<T: DeserializeOwned>(&self, acao: &str, dados: Value) -> Result<T, String> {
        let token = self.servico.token_para_perfil(&self.perfil).await?;
        let resposta =
            api::gerenciar_compartilhamentos_sociais(self.base.clone(), token, acao.into(), dados)
                .await?;
        serde_json::from_value(resposta)
            .map_err(|_| "Resposta de compartilhamento inválida.".into())
    }
}

impl Launcher {
    fn sessao_compartilhamentos(&self) -> Option<Sessao> {
        Some(Sessao {
            servico: self.social_dome.servico.clone(),
            perfil: self.social_dome.perfil_no_canal.clone()?,
            base: api_publica(),
            pedido_ativo: self.social_dome.compartilhamentos.pedido_ativo.clone(),
        })
    }

    pub(super) fn carregar_compartilhamentos(&mut self, cx: &mut Context<Self>) {
        let Some(sessao) = self.sessao_compartilhamentos() else {
            return;
        };
        let painel = &mut self.social_dome;
        let geracao = painel.geracao;
        painel.compartilhamentos.consulta += 1;
        let consulta = painel.compartilhamentos.consulta;
        let tarefa = self
            .runtime
            .spawn(async move { sessao.chamar::<Lista>("listar", json!({})).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.social_dome;
                if painel.geracao != geracao || painel.compartilhamentos.consulta != consulta {
                    return;
                }
                match resultado {
                    Ok(lista) => {
                        painel.compartilhamentos.itens = lista.itens;
                        tela.atualizar_atividade_social(cx);
                    }
                    Err(erro) if painel.compartilhamentos.aberto => {
                        painel.compartilhamentos.erro = Some(erro);
                    }
                    Err(_) => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn executar_compartilhamento<T, F>(
        &mut self,
        mensagem: &'static str,
        cx: &mut Context<Self>,
        operar: impl FnOnce(Sessao) -> F,
        concluir: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, String>> + Send + 'static,
    {
        let Some(sessao) = self.sessao_compartilhamentos() else {
            self.mostrar_erro("Entre no social para gerenciar compartilhamentos.", cx);
            return;
        };
        let painel = &mut self.social_dome;
        let estado = &mut painel.compartilhamentos;
        if estado.ocupacao.is_some() {
            return;
        }
        estado.ocupacao = Some(mensagem);
        estado.erro = None;
        estado.mensagem = None;
        let cancelamento = estado.cancelamento.clone();
        let geracao = painel.geracao;
        let operacao = operar(sessao);
        let tarefa = self.runtime.spawn(async move {
            tokio::select! {
                resposta = operacao => resposta,
                _ = cancelamento.cancelled() => Err("Sessão social encerrada.".into()),
            }
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.social_dome;
                if painel.geracao != geracao {
                    return;
                }
                let estado = &mut painel.compartilhamentos;
                estado.ocupacao = None;
                estado.progresso = None;
                estado
                    .pedido_ativo
                    .lock()
                    .unwrap_or_else(|erro| erro.into_inner())
                    .take();
                match resultado {
                    Ok(valor) => concluir(tela, valor, cx),
                    Err(erro) => painel.compartilhamentos.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn acompanhar_compartilhamento(
        &mut self,
        progresso: &Progresso,
        cx: &mut Context<Self>,
    ) {
        let estado = &mut self.social_dome.compartilhamentos;
        let ativo = estado
            .pedido_ativo
            .lock()
            .unwrap_or_else(|erro| erro.into_inner());
        if ativo.as_deref() == Some(progresso.pedido_id.as_str()) {
            estado.progresso = Some(progresso.clone());
            cx.notify();
        }
    }

    pub(in crate::interface) fn abrir_compartilhamentos(&mut self, cx: &mut Context<Self>) {
        let estado = &mut self.social_dome.compartilhamentos;
        if !estado.aberto {
            estado.aberto = true;
            estado.focar_ao_abrir = true;
        }
        self.carregar_compartilhamentos(cx);
        cx.notify();
    }

    pub(in crate::interface) fn focar_compartilhamentos(&mut self, janela: &mut Window) {
        if std::mem::take(&mut self.social_dome.compartilhamentos.focar_ao_abrir) {
            self.foco.focus(janela);
        }
    }

    pub(in crate::interface) fn fechar_compartilhamentos(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        let estado = &mut self.social_dome.compartilhamentos;
        if estado.recebimento.take().is_some() {
            cx.notify();
            return true;
        }
        if !estado.aberto {
            return false;
        }
        if estado.ocupacao.is_none() {
            estado.aberto = false;
            estado.convidando = None;
            estado.link = None;
            estado.erro = None;
            cx.notify();
        }
        true
    }

    pub(super) fn aceitar_link(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let convite = self
            .social_dome
            .convite_compartilhado
            .read(cx)
            .value()
            .trim()
            .to_owned();
        if convite.is_empty() || self.social_dome.compartilhamentos.ocupacao.is_some() {
            return;
        }
        let campo = self.social_dome.convite_compartilhado.clone();
        let janela = janela.window_handle();
        self.executar_compartilhamento(
            "Aceitando convite…",
            cx,
            move |sessao| async move {
                sessao
                    .chamar::<Value>("aceitar", json!({ "convite": convite }))
                    .await
            },
            move |tela, _, cx| {
                cx.defer(move |app| {
                    let _ = janela.update(app, |_, janela, cx| {
                        campo.update(cx, |campo, cx| campo.set_value("", janela, cx));
                    });
                });
                tela.carregar_compartilhamentos(cx);
            },
        );
    }

    pub(in crate::interface) fn publicacao_social_da_instancia(&self, id: &str) -> Option<String> {
        self.social_dome
            .compartilhamentos
            .publico(id)
            .map(str::to_owned)
    }

    pub(in crate::interface) fn tornar_publicacao_privada(
        &mut self,
        id: String,
        cx: &mut Context<Self>,
    ) {
        self.abrir_compartilhamentos(cx);
        self.acao_compartilhamento(
            "definir_publica",
            json!({ "id": id, "publicaAmigos": false }),
            cx,
        );
    }

    pub(in crate::interface) fn preparar_publicacao(
        &mut self,
        instancia_id: String,
        nome: String,
        tornar_publica: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        self.abrir_compartilhamentos(cx);
        let anterior = self
            .social_dome
            .compartilhamentos
            .itens
            .iter()
            .find(|item| item.instancia_id.as_deref() == Some(instancia_id.as_str()))
            .cloned();
        self.executar_compartilhamento(
            "Lendo arquivos…",
            cx,
            move |sessao| async move {
                let previa = api::obter_previa_pacote_social(instancia_id.clone(), &estado).await?;
                let (id, anterior) = match anterior {
                    Some(item) => (item.id, item.versao.map(|versao| versao.previa.arquivos)),
                    None => {
                        let criada: Criada = sessao
                            .chamar(
                                "criar",
                                json!({ "instanciaId": instancia_id, "nome": nome }),
                            )
                            .await?;
                        (criada.id, None)
                    }
                };
                Ok((
                    Preparacao {
                        id,
                        instancia_id,
                        tornar_publica,
                    },
                    previa,
                    anterior,
                ))
            },
            |tela, (publicacao, previa, anterior), cx| {
                tela.revisar_publicacao_social(publicacao, previa, anterior);
                tela.carregar_compartilhamentos(cx);
            },
        );
    }

    pub(super) fn publicar_compartilhamento(
        &mut self,
        publicacao: Preparacao,
        previa: PreviaSocial,
        arquivos: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let eventos = self.eventos.clone();
        let tornar_publica = publicacao.tornar_publica;
        self.executar_compartilhamento(
            "Preparando e enviando pacote…",
            cx,
            move |sessao| async move {
                let pacote = api::export_launcher_social_sync_package(
                    publicacao.instancia_id,
                    Some(arquivos),
                    Some(previa.arquivos),
                    &estado,
                )
                .await?;
                let _temporario = Temporario(pacote.caminho_arquivo.clone().into());
                let pedido: Envio = sessao
                    .chamar(
                        "publicar",
                        json!({ "id": publicacao.id, "previa": pacote.previa }),
                    )
                    .await?;
                sessao.acompanhar(&pedido.pedido_id);
                let token = sessao.servico.token_para_perfil(&sessao.perfil).await?;
                api::upload_launcher_social_sync_package(
                    eventos,
                    sessao.base.clone(),
                    token,
                    api::PayloadUploadSyncSocial {
                        pedido_id: pedido.pedido_id,
                        token_upload: pedido.token_upload,
                        caminho_arquivo: pacote.caminho_arquivo,
                    },
                )
                .await?;
                if tornar_publica {
                    sessao
                        .chamar::<Value>(
                            "definir_publica",
                            json!({ "id": publicacao.id, "publicaAmigos": true }),
                        )
                        .await?;
                }
                Ok(())
            },
            move |tela, (), cx| {
                tela.social_dome.compartilhamentos.mensagem = Some(
                    if tornar_publica {
                        "Instância pública para amigos. Eles já podem baixar pela sua atividade."
                    } else {
                        "Versão publicada. Os participantes já podem atualizar."
                    }
                    .into(),
                );
                tela.carregar_compartilhamentos(cx);
            },
        );
    }

    fn revisar_recebimento(&mut self, item: Publicacao, cx: &mut Context<Self>) {
        let (Some(estado), Some(versao)) = (self.estado.clone(), item.versao) else {
            return;
        };
        self.executar_compartilhamento(
            "Comparando arquivos…",
            cx,
            move |sessao| async move {
                Self::comparar_recebimento(&estado, sessao.base, item.id, item.nome, versao, false)
                    .await
            },
            |tela, revisao, _| tela.social_dome.compartilhamentos.recebimento = Some(revisao),
        );
    }

    async fn comparar_recebimento(
        estado: &crate::launcher::LauncherState,
        base: String,
        id: String,
        nome: String,
        versao: Versao,
        publico: bool,
    ) -> Result<Recebimento, String> {
        let alteracoes = vinculos_sociais::revisar_atualizacao_compartilhada(
            base,
            id.clone(),
            versao.previa.arquivos.clone(),
            estado,
        )
        .await?;
        Ok(Recebimento {
            id,
            nome,
            versao,
            publico,
            aceita_conflitos: false,
            alteracoes: serde_json::from_value(alteracoes).map_err(|e| e.to_string())?,
        })
    }

    pub(super) fn revisar_compartilhamento_publico(
        &mut self,
        id: String,
        nome: String,
        cx: &mut Context<Self>,
    ) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        self.abrir_compartilhamentos(cx);
        self.executar_compartilhamento(
            "Comparando arquivos…",
            cx,
            move |sessao| async move {
                let pedido: Download = sessao
                    .chamar("receber_publica", json!({ "id": id }))
                    .await?;
                Self::comparar_recebimento(
                    &estado,
                    sessao.base,
                    id,
                    nome,
                    Versao {
                        numero: pedido.versao,
                        previa: pedido.previa,
                    },
                    true,
                )
                .await
            },
            |tela, revisao, _| tela.social_dome.compartilhamentos.recebimento = Some(revisao),
        );
    }

    fn receber_compartilhamento(&mut self, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let painel = &mut self.social_dome.compartilhamentos;
        if painel.ocupacao.is_some()
            || painel.recebimento.as_ref().is_some_and(|revisao| {
                !revisao.alteracoes.conflitos.is_empty() && !revisao.aceita_conflitos
            })
        {
            return;
        }
        let Some(revisao) = painel.recebimento.take() else {
            return;
        };
        let eventos = self.eventos.clone();
        self.executar_compartilhamento(
            "Baixando e preparando a versão…",
            cx,
            move |sessao| async move {
                let acao = if revisao.publico {
                    "receber_publica"
                } else {
                    "receber"
                };
                let pedido: Download = sessao.chamar(acao, json!({ "id": revisao.id })).await?;
                if pedido.versao != revisao.versao.numero
                    || manifesto(&pedido.previa) != manifesto(&revisao.versao.previa)
                {
                    return Err(
                        "Uma nova versão foi publicada. Revise novamente antes de atualizar."
                            .into(),
                    );
                }
                let vinculo = VinculoSocial {
                    api_base_url: sessao.base.clone(),
                    compartilhamento_id: revisao.id,
                    versao: pedido.versao,
                    arquivos: revisao.versao.previa.arquivos,
                    substituir_alteracoes_locais: revisao.aceita_conflitos,
                };
                sessao.acompanhar(&pedido.pedido_id);
                api::download_import_launcher_social_sync_package(
                    eventos,
                    sessao.base.clone(),
                    pedido.pedido_id.clone(),
                    pedido.token_download,
                    &estado,
                    Some(vinculo),
                )
                .await?;
                let confirmacao = async {
                    let token = sessao.servico.token_para_perfil(&sessao.perfil).await?;
                    api::gerenciar_transferencias_sociais(
                        sessao.base,
                        token,
                        "confirmar".into(),
                        Some(pedido.pedido_id),
                    )
                    .await
                }
                .await;
                Ok(confirmacao)
            },
            |tela, confirmacao, cx| {
                tela.recarregar_instancias(cx);
                tela.social_dome.compartilhamentos.mensagem =
                    Some("Instância disponível na biblioteca.".into());
                if let Err(erro) = confirmacao {
                    tela.social_dome.compartilhamentos.erro = Some(erro);
                }
                tela.carregar_compartilhamentos(cx);
            },
        );
    }

    fn sair_compartilhamento(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        self.executar_compartilhamento(
            "Desvinculando instância…",
            cx,
            move |sessao| async move {
                sessao.chamar::<Value>("sair", json!({ "id": id })).await?;
                tokio::task::spawn_blocking(move || {
                    vinculos_sociais::desvincular_instancia_compartilhada(sessao.base, id, &estado)
                })
                .await
                .map_err(|e| e.to_string())?
            },
            |tela, (), cx| {
                tela.social_dome.compartilhamentos.mensagem =
                    Some("Você saiu. A cópia local permanece independente.".into());
                tela.carregar_compartilhamentos(cx);
            },
        );
    }

    fn gerar_link(&mut self, id: String, cx: &mut Context<Self>) {
        self.executar_compartilhamento("Gerando convite…", cx, move |sessao| async move {
            sessao.chamar::<Link>("convidar", json!({ "id": id })).await
        }, |tela, link, cx| {
            tela.social_dome.compartilhamentos.link = Some(link.convite);
            tela.carregar_compartilhamentos(cx);
        });
    }

    fn acao_compartilhamento(&mut self, acao: &'static str, dados: Value, cx: &mut Context<Self>) {
        self.executar_compartilhamento(
            "Atualizando compartilhamento…",
            cx,
            move |sessao| async move { sessao.chamar::<Value>(acao, dados).await },
            move |tela, _, cx| {
                let painel = &mut tela.social_dome.compartilhamentos;
                if matches!(acao, "revogar" | "encerrar") {
                    painel.link = None;
                }
                painel.convidando = None;
                tela.carregar_compartilhamentos(cx);
            },
        );
    }
}

fn manifesto(previa: &PreviaSocial) -> HashMap<&str, &str> {
    previa
        .arquivos
        .iter()
        .map(|arquivo| (arquivo.caminho.as_str(), arquivo.sha256.as_str()))
        .collect()
}
