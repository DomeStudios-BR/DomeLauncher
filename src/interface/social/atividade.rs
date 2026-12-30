use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgba, Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::{
    comandos::{
        atualizacao_modpacks,
        progresso_operacao::ProgressoOperacao,
        social_launcher::{modpacks_dome, AtividadeSocialLauncherApi},
    },
    dome_social::api_publica,
    favoritos::ProjetoFavorito,
};

use super::{id, AmigoLauncherApi, Launcher};
use crate::interface::componentes::acao;

#[derive(Default)]
pub(super) struct Instalacao {
    cancelamento: Option<CancellationToken>,
    progresso: Option<ProgressoOperacao>,
    resultado: Option<Result<String, String>>,
}

impl Instalacao {
    pub(super) fn em_curso(&self) -> bool {
        self.cancelamento.is_some()
    }

    pub(super) fn cancelar(&self) {
        if let Some(cancelamento) = &self.cancelamento {
            cancelamento.cancel();
        }
    }
}

impl Launcher {
    pub(super) fn instalar_atividade_botao(
        &self,
        amigo: &AmigoLauncherApi,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let atividade = amigo.atividade_atual.as_ref()?;
        if atividade.tipo != "modpack_exato" {
            return None;
        }
        let instalando = self.social_dome.instalacao_atividade.cancelamento.is_some();
        let atividade = atividade.clone();
        Some(
            acao(
                id("instalar-atividade", &amigo.friend_profile_id),
                "Instalar",
                "download",
            )
            .px_2()
            .py_1()
            .text_size(px(9.))
            .border_color(rgba(0x34d39933))
            .bg(rgba(0x34d39912))
            .text_color(rgba(0xa7f3d0dd))
            .when(instalando, |botao| botao.opacity(0.5).cursor_not_allowed())
            .when(!instalando, |botao| {
                botao.on_click(cx.listener(move |tela, _, _, cx| {
                    tela.instalar_atividade_social(&atividade, cx);
                }))
            }),
        )
    }

    pub(super) fn estado_instalacao_atividade(&self) -> Option<impl IntoElement> {
        let instalacao = &self.social_dome.instalacao_atividade;
        let (mensagem, erro) = if instalacao.cancelamento.is_some() {
            let mensagem = instalacao.progresso.as_ref().map_or_else(
                || "Preparando instalação exata do modpack…".into(),
                |progresso| format!("{} · {}%", progresso.etapa, progresso.porcentagem),
            );
            (mensagem, false)
        } else {
            match instalacao.resultado.as_ref()? {
                Ok(mensagem) => (mensagem.clone(), false),
                Err(erro) => (erro.clone(), true),
            }
        };
        Some(
            div()
                .px_3()
                .py_2()
                .text_size(px(9.))
                .text_color(rgba(if erro { 0xfca5a5ff } else { 0xd1fae599 }))
                .child(mensagem),
        )
    }

    fn instalar_atividade_social(
        &mut self,
        atividade: &AtividadeSocialLauncherApi,
        cx: &mut Context<Self>,
    ) {
        let instalacao = &mut self.social_dome.instalacao_atividade;
        if instalacao.cancelamento.is_some() {
            return;
        }
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let (projeto, versao) = match modpack_exato(atividade) {
            Ok(dados) => dados,
            Err(erro) => {
                instalacao.resultado = Some(Err(erro.into()));
                cx.notify();
                return;
            }
        };
        let cancelamento = CancellationToken::new();
        instalacao.cancelamento = Some(cancelamento.clone());
        instalacao.resultado = None;
        let geracao = self.social_dome.geracao;
        let (canal, mut progresso) = mpsc::unbounded_channel();
        let tarefa = self.runtime.spawn(async move {
            let instalar = async move {
                let progresso = Some(canal);
                if projeto.source == "dome" {
                    modpacks_dome::instalar_modpack_dome(
                        api_publica(),
                        projeto.id,
                        versao,
                        None,
                        false,
                        &estado,
                        progresso,
                    )
                    .await?;
                    return Ok(
                        "Modpack Dome instalado. A instância está disponível na biblioteca."
                            .to_owned(),
                    );
                }
                let nome = format!("{} (social)", projeto.title);
                atualizacao_modpacks::instalar_modpack_publico(
                    &estado,
                    projeto,
                    versao,
                    Some(nome),
                    progresso,
                )
                .await?;
                Ok("Modpack exato instalado com sucesso.".to_owned())
            };
            tokio::select! {
                resultado = instalar => resultado,
                _ = cancelamento.cancelled() => Err("Sessão social encerrada.".into()),
            }
        });
        cx.spawn(async move |tela, cx| {
            while let Some(atual) = progresso.recv().await {
                if tela
                    .update(cx, |tela, cx| {
                        if tela.social_dome.geracao == geracao {
                            tela.social_dome.instalacao_atividade.progresso = Some(atual);
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                if resultado.is_ok() {
                    tela.recarregar_instancias(cx);
                }
                if tela.social_dome.geracao == geracao {
                    let instalacao = &mut tela.social_dome.instalacao_atividade;
                    instalacao.cancelamento = None;
                    instalacao.progresso = None;
                    instalacao.resultado = Some(resultado);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }
}

fn modpack_exato(
    atividade: &AtividadeSocialLauncherApi,
) -> Result<(ProjetoFavorito, String), &'static str> {
    let (Some(fonte @ ("modrinth" | "curseforge" | "dome")), Some(id), Some(versao)) = (
        atividade.source.as_deref(),
        atividade.project_id.as_deref().filter(|id| !id.is_empty()),
        atividade.version_id.as_deref().filter(|id| !id.is_empty()),
    ) else {
        return Err("Metadados da versão exata indisponíveis.");
    };
    Ok((
        ProjetoFavorito {
            id: id.to_owned(),
            source: fonte.to_owned(),
            title: atividade
                .modpack_nome
                .as_deref()
                .or(atividade.instancia_nome.as_deref())
                .filter(|nome| !nome.trim().is_empty())
                .unwrap_or("Instância social")
                .to_owned(),
            description: String::new(),
            icon_url: atividade.icone_url.clone().unwrap_or_default(),
            author: "Social".into(),
            tipo: "modpack".into(),
            slug: id.to_owned(),
            downloads: None,
        },
        versao.to_owned(),
    ))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn usa_o_identificador_da_versao_anunciada_pelas_tres_fontes() {
        for fonte in ["modrinth", "curseforge", "dome"] {
            let mut atividade = AtividadeSocialLauncherApi {
                source: Some(fonte.into()),
                project_id: Some("projeto".into()),
                version_id: Some("versao-exata".into()),
                file_id: Some("outro-arquivo".into()),
                modpack_nome: Some("Modpack de teste".into()),
                ..Default::default()
            };
            let (projeto, versao) = modpack_exato(&atividade).unwrap();
            assert_eq!(
                (
                    projeto.source.as_str(),
                    projeto.id.as_str(),
                    versao.as_str()
                ),
                (fonte, "projeto", "versao-exata")
            );
            atividade.version_id = None;
            assert!(modpack_exato(&atividade).is_err());
        }
    }
}
