use std::collections::{HashMap, HashSet};
use std::future::Future;

use gpui::Context;
use serde::Deserialize;
use serde_json::json;
use tokio_util::sync::CancellationToken;

use crate::{
    comandos::social_launcher::{
        self as api, operacoes_sociais::cancelar_transferencia_social_local,
        pacotes_sociais::Temporario,
    },
    dome_social::api_publica,
    social_tempo_real::FalhaTransferencia,
};

use super::{AmigoLauncherApi, Launcher};

mod revisao;
mod tela;

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Direcao {
    Envio,
    Recebimento,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Situacao {
    Pendente,
    AguardandoUpload,
    ProntoDownload,
    Concluido,
    Cancelado,
    Recusado,
    Expirado,
    #[serde(other)]
    Desconhecida,
}

impl Situacao {
    fn terminal(self) -> bool {
        matches!(
            self,
            Self::Cancelado | Self::Recusado | Self::Expirado | Self::Concluido
        )
    }

    fn rotulo(self) -> &'static str {
        match self {
            Self::Pendente => "Aguardando aceite",
            Self::AguardandoUpload => "Preparando envio",
            Self::ProntoDownload => "Pronta para receber",
            Self::Concluido => "Concluída",
            Self::Cancelado => "Cancelada",
            Self::Recusado => "Recusada",
            Self::Expirado => "Expirada",
            Self::Desconhecida => "Status indisponível",
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Pedido {
    pedido_id: String,
    direcao: Direcao,
    status: Situacao,
    friend_profile_id: String,
    instancia_id: Option<String>,
    instancia_nome: Option<String>,
    token_upload: Option<String>,
    token_download: Option<String>,
}

impl Pedido {
    fn nome(&self) -> &str {
        self.instancia_nome
            .as_deref()
            .unwrap_or("Instância personalizada")
    }

    fn pendente_envio(&self) -> bool {
        self.direcao == Direcao::Envio && self.status == Situacao::Pendente
    }
}

#[derive(Deserialize)]
struct RespostaPedidos {
    pedidos: Vec<Pedido>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::interface) struct Progresso {
    pub(super) pedido_id: String,
    pub(super) etapa: String,
    pub(super) bytes: u64,
    pub(super) total: Option<u64>,
}

enum Andamento {
    EmCurso {
        cancelar: CancellationToken,
        progresso: Option<Progresso>,
    },
    Erro(String),
    Concluido,
}

impl Andamento {
    fn cancelar(&self, id: &str) {
        if let Self::EmCurso { cancelar, .. } = self {
            cancelar.cancel();
            let _ = cancelar_transferencia_social_local(id.into());
        }
    }
}

#[derive(Default)]
pub(super) struct Transferencias {
    pedidos: Vec<Pedido>,
    andamento: HashMap<String, Andamento>,
    revisao: Option<revisao::Revisao>,
    preparando_revisao: HashSet<String>,
    acoes: HashSet<String>,
    solicitando: HashSet<String>,
    consultando: bool,
    consulta_falhou: bool,
    consultar_novamente: bool,
    pub(super) mensagem: Option<String>,
}

impl Transferencias {
    pub(super) fn em_curso(&self) -> bool {
        !self.andamento.is_empty() || !self.acoes.is_empty() || !self.solicitando.is_empty()
    }

    pub(super) fn cancelar_locais(&self) {
        for (id, andamento) in &self.andamento {
            andamento.cancelar(id);
        }
    }

    fn pedido(&self, id: &str) -> Option<&Pedido> {
        self.pedidos.iter().find(|pedido| pedido.pedido_id == id)
    }

    pub(super) fn total_pendentes(&self) -> usize {
        self.pedidos
            .iter()
            .filter(|pedido| pedido.pendente_envio())
            .count()
    }

    pub(super) fn recuperacao_pendente(&self) -> bool {
        self.consulta_falhou || self.pedidos.iter().any(|pedido| !pedido.status.terminal())
    }

    fn pronto_para_receber(&self, pedido: &Pedido) -> bool {
        pedido.direcao == Direcao::Recebimento
            && pedido.status == Situacao::ProntoDownload
            && pedido.token_download.is_some()
            && !self.andamento.contains_key(&pedido.pedido_id)
            && !self.acoes.contains(&pedido.pedido_id)
    }
}

impl Launcher {
    pub(super) fn carregar_transferencias(&mut self, cx: &mut Context<Self>) {
        let painel = &mut self.social_dome;
        let Some(perfil) = painel.perfil_no_canal.clone() else {
            return;
        };
        let transferencias = &mut painel.transferencias;
        if transferencias.consultando {
            transferencias.consultar_novamente = true;
            return;
        }
        transferencias.consultando = true;
        let servico = painel.servico.clone();
        let geracao = painel.geracao;
        let tarefa = self.runtime.spawn(async move {
            let token = servico.token_para_perfil(&perfil).await?;
            let valor =
                api::gerenciar_transferencias_sociais(api_publica(), token, "listar".into(), None)
                    .await?;
            serde_json::from_value::<RespostaPedidos>(valor)
                .map_err(|_| "A Dome retornou uma lista de transferências inválida.".to_string())
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.social_dome;
                if painel.geracao != geracao {
                    return;
                }
                painel.transferencias.consultando = false;
                painel.transferencias.consulta_falhou = resultado.is_err();
                if let Ok(resposta) = resultado {
                    tela.atualizar_transferencias(resposta.pedidos, cx);
                }
                if std::mem::take(&mut tela.social_dome.transferencias.consultar_novamente) {
                    tela.carregar_transferencias(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn atualizar_transferencias(&mut self, pedidos: Vec<Pedido>, cx: &mut Context<Self>) {
        let painel = &mut self.social_dome;
        let transferencias = &mut painel.transferencias;
        if pedidos.iter().any(|pedido| {
            pedido.pendente_envio()
                && !transferencias
                    .pedido(&pedido.pedido_id)
                    .is_some_and(Pedido::pendente_envio)
        }) {
            painel.lista.abrir_pedidos();
        }
        for pedido in &pedidos {
            if pedido.status.terminal() {
                if let Some(andamento) = transferencias.andamento.remove(&pedido.pedido_id) {
                    if pedido.status != Situacao::Concluido {
                        andamento.cancelar(&pedido.pedido_id);
                    }
                }
                if transferencias
                    .revisao
                    .as_ref()
                    .is_some_and(|revisao| revisao.id == pedido.pedido_id)
                {
                    transferencias.revisao = None;
                }
            }
        }
        let receber: Vec<_> = pedidos
            .iter()
            .filter(|pedido| transferencias.pronto_para_receber(pedido))
            .cloned()
            .collect();
        transferencias
            .andamento
            .retain(|id, _| pedidos.iter().any(|p| &p.pedido_id == id));
        transferencias.pedidos = pedidos;
        for pedido in receber {
            self.receber_transferencia(pedido, cx);
        }
    }

    pub(super) fn falha_transferencia(&mut self, falha: FalhaTransferencia) {
        let transferencias = &mut self.social_dome.transferencias;
        if transferencias
            .pedido(&falha.pedido_id)
            .is_some_and(|pedido| {
                pedido.direcao == Direcao::Recebimento
                    && pedido.status == Situacao::AguardandoUpload
            })
        {
            transferencias
                .andamento
                .insert(falha.pedido_id, Andamento::Erro(falha.mensagem));
        }
    }

    pub(super) fn solicitar_transferencia(
        &mut self,
        amigo: AmigoLauncherApi,
        cx: &mut Context<Self>,
    ) {
        let painel = &mut self.social_dome;
        let Some(atividade) = amigo
            .atividade_atual
            .filter(|a| a.tipo == "instancia_personalizada")
        else {
            return;
        };
        let Some(cliente) = painel.canal.cliente(painel.geracao) else {
            painel.transferencias.mensagem =
                Some("Conexão social indisponível para solicitar a transferência.".into());
            cx.notify();
            return;
        };
        let amigo = amigo.friend_profile_id;
        let transferencias = &mut painel.transferencias;
        if !transferencias.solicitando.insert(amigo.clone()) {
            return;
        }
        transferencias.mensagem = Some("Enviando solicitação de transferência...".into());
        let geracao = painel.geracao;
        let dados = json!({
            "alvoPerfilId": amigo,
            "instanciaId": atividade.instancia_id,
            "instanciaNome": atividade.instancia_nome,
        });
        let tarefa = self
            .runtime
            .spawn(async move { cliente.confirmar("social:sync:solicitar", dados).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.social_dome;
                if painel.geracao != geracao {
                    return;
                }
                painel.transferencias.solicitando.remove(&amigo);
                painel.transferencias.mensagem = Some(match resultado {
                    Ok(resposta) if resposta.pedido_id.is_some() => {
                        "Aguardando o amigo aceitar a transferência...".into()
                    }
                    Ok(_) => "A Dome não retornou o número do pedido.".into(),
                    Err(erro) => erro,
                });
                tela.carregar_transferencias(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn revisar_transferencia(&mut self, pedido: Pedido, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let transferencias = &mut self.social_dome.transferencias;
        let Some(instancia) = pedido.instancia_id else {
            transferencias.mensagem = Some("Instância solicitada indisponível.".into());
            cx.notify();
            return;
        };
        let id = pedido.pedido_id;
        if !transferencias.preparando_revisao.insert(id.clone()) {
            return;
        }
        let geracao = self.social_dome.geracao;
        let tarefa = self
            .runtime
            .spawn(async move { api::obter_previa_pacote_social(instancia, &estado).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.social_dome;
                if painel.geracao != geracao {
                    return;
                }
                let transferencias = &mut painel.transferencias;
                transferencias.preparando_revisao.remove(&id);
                if transferencias
                    .pedido(&id)
                    .is_some_and(|pedido| !pedido.status.terminal())
                {
                    match resultado {
                        Ok(previa) => {
                            transferencias.revisao = Some(revisao::Revisao::nova(id, previa))
                        }
                        Err(erro) => transferencias.mensagem = Some(erro),
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn responder_transferencia(
        &mut self,
        id: String,
        arquivos: Option<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        let painel = &mut self.social_dome;
        let transferencias = &mut painel.transferencias;
        let Some(pedido) = transferencias.pedido(&id).cloned() else {
            return;
        };
        if pedido.status == Situacao::AguardandoUpload {
            if let (Some(arquivos), Some(token)) = (arquivos, pedido.token_upload.clone()) {
                self.enviar_transferencia(pedido, token, arquivos, cx);
            }
            return;
        }
        if pedido.status != Situacao::Pendente {
            return;
        }
        let Some(cliente) = painel.canal.cliente(painel.geracao) else {
            transferencias.mensagem = Some("Conexão social indisponível para responder.".into());
            cx.notify();
            return;
        };
        if !transferencias.acoes.insert(id.clone()) {
            return;
        }
        let geracao = painel.geracao;
        let dados = json!({ "pedidoId": id, "aceitar": arquivos.is_some() });
        let tarefa = self
            .runtime
            .spawn(async move { cliente.confirmar("social:sync:responder", dados).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.social_dome;
                if painel.geracao != geracao {
                    return;
                }
                painel.transferencias.acoes.remove(&id);
                match resultado {
                    Ok(resposta) => {
                        if let (Some(arquivos), Some(token)) = (arquivos, resposta.token_upload) {
                            tela.enviar_transferencia(pedido, token, arquivos, cx);
                        }
                    }
                    Err(erro) => painel.transferencias.mensagem = Some(erro),
                }
                tela.carregar_transferencias(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn enviar_transferencia(
        &mut self,
        pedido: Pedido,
        token_upload: String,
        arquivos: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let painel = &self.social_dome;
        let (Some(estado), Some(perfil), Some(instancia)) = (
            self.estado.clone(),
            painel.perfil_no_canal.clone(),
            pedido.instancia_id.clone(),
        ) else {
            return;
        };
        let servico = painel.servico.clone();
        let cliente = painel.canal.cliente(painel.geracao);
        let eventos = self.eventos.clone();
        self.executar_transferencia(pedido, cx, move |id, cancelar| async move {
            let resultado = async {
                let pacote = api::export_launcher_social_sync_package(
                    instancia,
                    Some(arquivos),
                    None,
                    &estado,
                )
                .await?;
                let _temporario = Temporario(pacote.caminho_arquivo.clone().into());
                let token = servico.token_para_perfil(&perfil).await?;
                if cancelar.is_cancelled() {
                    return Err("Transferência cancelada.".into());
                }
                let enviar = api::upload_launcher_social_sync_package(
                    eventos,
                    api_publica(),
                    token,
                    api::PayloadUploadSyncSocial {
                        pedido_id: id.clone(),
                        token_upload,
                        caminho_arquivo: pacote.caminho_arquivo,
                    },
                );
                tokio::select! {
                    resultado = enviar => resultado.map(|_| ()),
                    _ = cancelar.cancelled() => Err("Transferência cancelada.".into()),
                }
            }
            .await;
            if let (Err(erro), Some(cliente)) = (&resultado, cliente) {
                if !cancelar.is_cancelled() {
                    cliente.informar_falha(&id, erro).await;
                }
            }
            resultado
        });
    }

    fn receber_transferencia(&mut self, pedido: Pedido, cx: &mut Context<Self>) {
        let painel = &self.social_dome;
        let (Some(estado), Some(perfil), Some(token_download)) = (
            self.estado.clone(),
            painel.perfil_no_canal.clone(),
            pedido.token_download.clone(),
        ) else {
            return;
        };
        let servico = painel.servico.clone();
        let eventos = self.eventos.clone();
        self.executar_transferencia(pedido, cx, move |id, cancelar| async move {
            servico.token_para_perfil(&perfil).await?;
            if cancelar.is_cancelled() {
                return Err("Transferência cancelada.".into());
            }
            api::download_import_launcher_social_sync_package(
                eventos,
                api_publica(),
                id.clone(),
                token_download,
                &estado,
                None,
            )
            .await?;
            let token = servico.token_para_perfil(&perfil).await?;
            api::gerenciar_transferencias_sociais(
                api_publica(),
                token,
                "confirmar".into(),
                Some(id),
            )
            .await?;
            Ok(())
        });
    }

    fn executar_transferencia<F, T>(&mut self, pedido: Pedido, cx: &mut Context<Self>, executar: F)
    where
        F: FnOnce(String, CancellationToken) -> T,
        T: Future<Output = Result<(), String>> + Send + 'static,
    {
        let recebimento = pedido.direcao == Direcao::Recebimento;
        let id = pedido.pedido_id;
        let painel = &mut self.social_dome;
        let transferencias = &mut painel.transferencias;
        if matches!(
            transferencias.andamento.get(&id),
            Some(Andamento::EmCurso { .. })
        ) {
            return;
        }
        let cancelar = CancellationToken::new();
        transferencias.andamento.insert(
            id.clone(),
            Andamento::EmCurso {
                cancelar: cancelar.clone(),
                progresso: None,
            },
        );
        let geracao = painel.geracao;
        let tarefa = self.runtime.spawn(executar(id.clone(), cancelar));
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.social_dome;
                if painel.geracao != geracao {
                    return;
                }
                let transferencias = &mut painel.transferencias;
                if matches!(
                    transferencias.andamento.get(&id),
                    Some(Andamento::EmCurso { .. })
                ) {
                    let andamento = match resultado {
                        Ok(_) => Andamento::Concluido,
                        Err(erro) => Andamento::Erro(erro),
                    };
                    transferencias.andamento.insert(id, andamento);
                }
                if recebimento {
                    tela.recarregar_instancias(cx);
                }
                tela.carregar_transferencias(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn cancelar_transferencia(&mut self, id: String, cx: &mut Context<Self>) {
        let painel = &mut self.social_dome;
        let Some(perfil) = painel.perfil_no_canal.clone() else {
            return;
        };
        if !painel.transferencias.acoes.insert(id.clone()) {
            return;
        }
        let servico = painel.servico.clone();
        let geracao = painel.geracao;
        let pedido = id.clone();
        let tarefa = self.runtime.spawn(async move {
            let token = servico.token_para_perfil(&perfil).await?;
            api::gerenciar_transferencias_sociais(
                api_publica(),
                token,
                "cancelar".into(),
                Some(pedido),
            )
            .await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.social_dome;
                if painel.geracao != geracao {
                    return;
                }
                let transferencias = &mut painel.transferencias;
                transferencias.acoes.remove(&id);
                match resultado {
                    Ok(_) => {
                        if let Some(andamento) = transferencias.andamento.remove(&id) {
                            andamento.cancelar(&id);
                        }
                        if let Some(pedido) = transferencias
                            .pedidos
                            .iter_mut()
                            .find(|p| p.pedido_id == id)
                        {
                            pedido.status = Situacao::Cancelado;
                        }
                    }
                    Err(erro) => transferencias.mensagem = Some(erro),
                }
                tela.carregar_transferencias(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::interface) fn progresso_transferencia(
        &mut self,
        evento: Progresso,
        cx: &mut Context<Self>,
    ) {
        self.acompanhar_compartilhamento(&evento, cx);
        if let Some(Andamento::EmCurso { progresso, .. }) = self
            .social_dome
            .transferencias
            .andamento
            .get_mut(&evento.pedido_id)
        {
            *progresso = Some(evento);
            cx.notify();
        }
    }
}
