use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::input::{Input, InputState};

use crate::{
    aplicacao::{instancias_basicas, instancias_criacao},
    comandos::progresso_operacao::ProgressoOperacao,
};

use super::{
    componentes::{acao, painel, texto_minecraft},
    rolagem, Launcher,
};

pub(super) struct Criacao {
    nome: Entity<InputState>,
    versoes: Vec<String>,
    versao: Option<String>,
    loader: &'static str,
    versoes_loader: Vec<String>,
    versao_loader: Option<String>,
    consultando_loader: bool,
    progresso: Option<ProgressoOperacao>,
    erro: Option<String>,
}

impl Launcher {
    pub(super) fn abrir_criacao(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.criacao.is_some() || self.estado.is_none() {
            return;
        }
        let nome = cx.new(|cx| InputState::new(janela, cx).placeholder("Nome da instância"));
        nome.update(cx, |campo, cx| campo.focus(janela, cx));
        self.criacao = Some(Criacao {
            nome: nome.clone(),
            versoes: Vec::new(),
            versao: None,
            loader: "vanilla",
            versoes_loader: Vec::new(),
            versao_loader: None,
            consultando_loader: false,
            progresso: None,
            erro: None,
        });
        let snapshots = self
            .configuracoes
            .as_ref()
            .is_some_and(|config| config.show_snapshots);
        let tarefa = self
            .runtime
            .spawn(instancias_basicas::get_minecraft_versions());
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                let Some(criacao) = tela.criacao.as_mut().filter(|criacao| criacao.nome == nome)
                else {
                    return;
                };
                match resultado {
                    Ok(manifesto) => {
                        criacao.versoes = manifesto
                            .versions
                            .into_iter()
                            .filter(|versao| {
                                versao.r#type == "release"
                                    || snapshots && versao.r#type == "snapshot"
                            })
                            .map(|versao| versao.id)
                            .collect();
                        criacao.versao = Some(manifesto.latest.release);
                    }
                    Err(erro) => criacao.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn consultar_loader(&mut self, cx: &mut Context<Self>) {
        let Some(criacao) = &mut self.criacao else {
            return;
        };
        criacao.versao_loader = None;
        criacao.versoes_loader.clear();
        criacao.erro = None;
        let loader = criacao.loader;
        let versao = criacao.versao.clone();
        criacao.consultando_loader = loader != "vanilla" && versao.is_some();
        cx.notify();
        if !self
            .criacao
            .as_ref()
            .is_some_and(|criacao| criacao.consultando_loader)
        {
            return;
        }

        let tarefa = self.runtime.spawn(instancias_criacao::get_loader_versions(
            loader.into(),
            versao.clone(),
        ));
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                let Some(criacao) = tela
                    .criacao
                    .as_mut()
                    .filter(|criacao| criacao.loader == loader && criacao.versao == versao)
                else {
                    return;
                };
                criacao.consultando_loader = false;
                match resultado {
                    Ok(resposta) => {
                        criacao.versao_loader = resposta
                            .versions
                            .iter()
                            .find(|v| v.stable == Some(true))
                            .or(resposta.versions.first())
                            .map(|v| v.version.clone());
                        criacao.versoes_loader =
                            resposta.versions.into_iter().map(|v| v.version).collect();
                    }
                    Err(erro) => criacao.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn criar_instancia(&mut self, cx: &mut Context<Self>) {
        let (Some(estado), Some(criacao)) = (self.estado.clone(), &mut self.criacao) else {
            return;
        };
        if self.operacao.is_some() {
            return;
        }
        let Some(versao) = criacao.versao.clone() else {
            return;
        };
        let nome = criacao.nome.read(cx).value().trim().to_owned();
        if nome.is_empty() {
            criacao.erro = Some("Informe o nome da instância.".into());
            cx.notify();
            return;
        }
        if self.conta.is_none() {
            criacao.erro = Some("Você precisa estar logado para criar instâncias.".into());
            cx.notify();
            return;
        }
        let tipo = criacao.loader.to_owned();
        let loader = (tipo != "vanilla").then(|| tipo.clone());
        let versao_loader = criacao.versao_loader.clone();
        if loader.is_some() && versao_loader.is_none() {
            return;
        }

        self.operacao = Some("criar".into());
        criacao.erro = None;
        let (enviar, mut progresso) = tokio::sync::mpsc::unbounded_channel();
        let tarefa = self.runtime.spawn(async move {
            instancias_criacao::create_instance(
                &estado,
                nome,
                versao,
                tipo,
                loader,
                versao_loader,
                None,
                None,
                Some(enviar),
            )
            .await
        });
        cx.spawn(async move |tela, cx| {
            while let Some(progresso) = progresso.recv().await {
                let _ = tela.update(cx, |tela, cx| {
                    if let Some(criacao) = &mut tela.criacao {
                        criacao.progresso = Some(progresso);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                match resultado {
                    Ok(id) => {
                        tela.criacao = None;
                        tela.selecionada = Some(id);
                        tela.recarregar_instancias(cx);
                    }
                    Err(erro) => match &mut tela.criacao {
                        Some(criacao) => {
                            criacao.progresso = None;
                            criacao.erro = Some(erro);
                        }
                        None => tela.erro = Some(erro),
                    },
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn modal_criar_instancia(
        &self,
        criacao: &Criacao,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ocupada = self.operacao.as_deref() == Some("criar");
        let carregando = criacao.versoes.is_empty() && criacao.erro.is_none();
        div()
            .absolute()
            .inset_0()
            .bg(rgba(0x000000b3))
            .flex()
            .items_center()
            .justify_center()
            .p_5()
            .child(
                painel()
                    .w_full()
                    .max_w(px(540.))
                    .bg(rgb(0x171717))
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(texto_minecraft("Nova Instância", 20.))
                            .child(
                                acao("fechar-criar", "Fechar", "fechar").on_click(cx.listener(
                                    |tela, _, janela, cx| {
                                        tela.criacao = None;
                                        tela.foco.focus(janela);
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(Input::new(&criacao.nome).disabled(ocupada))
                    .child(
                        div().flex().gap_2().children(
                            [
                                ("vanilla", "Vanilla"),
                                ("fabric", "Fabric"),
                                ("forge", "Forge"),
                                ("neoforge", "NeoForge"),
                            ]
                            .into_iter()
                            .map(|(loader, nome)| {
                                painel()
                                    .id(loader)
                                    .px_3()
                                    .py_2()
                                    .text_xs()
                                    .cursor_pointer()
                                    .child(nome)
                                    .when(criacao.loader == loader, |item| {
                                        item.text_color(rgb(0x6ee7b7))
                                            .border_color(rgba(0x34d39973))
                                    })
                                    .on_click(cx.listener(move |tela, _, _, cx| {
                                        if tela.operacao.is_some() {
                                            return;
                                        }
                                        if let Some(criacao) = &mut tela.criacao {
                                            criacao.loader = loader;
                                        }
                                        tela.consultar_loader(cx);
                                    }))
                            }),
                        ),
                    )
                    .when(carregando, |modal| {
                        modal.child("Carregando versões do Minecraft…")
                    })
                    .when(!criacao.versoes.is_empty(), |modal| {
                        modal.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child("Versão do Minecraft")
                                .child(self.lista_versoes(
                                    "minecraft",
                                    &criacao.versoes,
                                    criacao.versao.as_deref(),
                                    cx,
                                )),
                        )
                    })
                    .when(criacao.consultando_loader, |modal| {
                        modal.child("Carregando versões do loader…")
                    })
                    .when(!criacao.versoes_loader.is_empty(), |modal| {
                        modal.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child("Versão do loader")
                                .child(self.lista_versoes(
                                    "loader",
                                    &criacao.versoes_loader,
                                    criacao.versao_loader.as_deref(),
                                    cx,
                                )),
                        )
                    })
                    .children(criacao.erro.as_ref().map(|erro| {
                        div()
                            .text_color(rgba(0xfca5a5ed))
                            .text_sm()
                            .child(erro.clone())
                    }))
                    .children(criacao.progresso.as_ref().map(|progresso| {
                        div()
                            .text_sm()
                            .child(format!("{} · {}%", progresso.etapa, progresso.porcentagem))
                    }))
                    .child(
                        div().flex().justify_end().child(
                            acao(
                                "criar-instancia",
                                if ocupada {
                                    "Criando…"
                                } else {
                                    "Criar Instância"
                                },
                                "mais",
                            )
                            .on_click(cx.listener(|tela, _, _, cx| tela.criar_instancia(cx))),
                        ),
                    ),
            )
    }

    fn lista_versoes(
        &self,
        tipo: &'static str,
        versoes: &[String],
        ativa: Option<&str>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        rolagem::suave(
            tipo,
            painel()
                .max_h(px(92.))
                .p_2()
                .flex()
                .flex_wrap()
                .gap_1()
                .children(versoes.iter().map(|versao| {
                    let versao = versao.clone();
                    div()
                        .id(SharedString::from(format!("{tipo}-{versao}")))
                        .px_2()
                        .py_1()
                        .text_xs()
                        .cursor_pointer()
                        .child(versao.clone())
                        .when(ativa == Some(versao.as_str()), |opcao| {
                            opcao.bg(rgb(0x10241d)).text_color(rgb(0x6ee7b7))
                        })
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            if tela.operacao.is_some() {
                                return;
                            }
                            let Some(criacao) = &mut tela.criacao else {
                                return;
                            };
                            if tipo == "minecraft" {
                                criacao.versao = Some(versao.clone());
                                tela.consultar_loader(cx);
                            } else {
                                criacao.versao_loader = Some(versao.clone());
                            }
                            cx.notify();
                        }))
                })),
        )
    }
}
