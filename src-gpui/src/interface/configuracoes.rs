use gpui::prelude::FluentBuilder;
use gpui::{
    div, rgb, rgba, Context, IntoElement, ParentElement, PathPromptOptions,
    StatefulInteractiveElement, Styled,
};

use crate::comandos::configuracoes_java::{self, GlobalSettings};

use super::{
    componentes::{acao, painel},
    Launcher,
};

impl Launcher {
    pub(super) fn configuracoes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(config) = &self.configuracoes else {
            return painel().p_4().child("Carregando configurações…");
        };
        painel()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div().child("Pasta de instâncias").child(
                    div()
                        .mt_2()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .px_3()
                                .py_2()
                                .bg(rgb(0x131313))
                                .text_ellipsis()
                                .text_xs()
                                .text_color(rgba(0xffffffdc))
                                .child(config.instances_path.clone()),
                        )
                        .child(
                            acao("pasta-config", "Escolher pasta", "pasta")
                                .on_click(cx.listener(|tela, _, _, cx| tela.escolher_pasta(cx))),
                        ),
                ),
            )
            .child(self.alternar(
                "Fechar ao Iniciar",
                config.close_on_launch,
                |config, valor| config.close_on_launch = valor,
                cx,
            ))
            .child(self.alternar(
                "Mostrar Snapshots",
                config.show_snapshots,
                |config, valor| config.show_snapshots = valor,
                cx,
            ))
            .child(self.alternar(
                "Java automático",
                config.auto_java,
                |config, valor| config.auto_java = valor,
                cx,
            ))
            .child(
                painel()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child("Conta e onboarding")
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                acao("reexibir-onboarding", "Reexibir onboarding", "recarregar")
                                    .on_click(
                                        cx.listener(|tela, _, _, cx| tela.reexibir_onboarding(cx)),
                                    ),
                            )
                            .when(self.social_dome.perfil.is_some(), |linha| {
                                linha.child(
                                    acao("vincular-discord", "Vincular Discord", "login").on_click(
                                        cx.listener(|tela, _, _, cx| tela.vincular_discord(cx)),
                                    ),
                                )
                            }),
                    ),
            )
    }

    fn alternar(
        &self,
        nome: &'static str,
        ativo: bool,
        alterar: fn(&mut GlobalSettings, bool),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        painel()
            .flex()
            .justify_between()
            .items_center()
            .px_3()
            .py_2()
            .child(nome)
            .child(
                acao(
                    nome,
                    if ativo { "Ativado" } else { "Desativado" },
                    if ativo { "checagem" } else { "fechar" },
                )
                .when(ativo, |botao| botao.text_color(rgb(0x6ee7b7)))
                .on_click(cx.listener(move |tela, _, _, cx| {
                    let Some(mut config) = tela.configuracoes.clone() else {
                        return;
                    };
                    alterar(&mut config, !ativo);
                    tela.salvar_configuracoes(config, cx);
                })),
            )
    }

    fn escolher_pasta(&mut self, cx: &mut Context<Self>) {
        let pastas = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Pasta de instâncias".into()),
        });
        cx.spawn(async move |tela, cx| {
            let pastas = match pastas.await {
                Ok(Ok(Some(pastas))) => pastas,
                Ok(Err(erro)) => {
                    let _ = tela.update(cx, |tela, cx| tela.mostrar_erro(erro.to_string(), cx));
                    return;
                }
                _ => return,
            };
            let _ = tela.update(cx, |tela, cx| {
                let Some(mut config) = tela.configuracoes.clone() else {
                    return;
                };
                if let Some(pasta) = pastas.first().and_then(|pasta| pasta.to_str()) {
                    config.instances_path = pasta.to_owned();
                    tela.salvar_configuracoes(config, cx);
                }
            });
        })
        .detach();
    }

    fn salvar_configuracoes(&mut self, config: GlobalSettings, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        if self.operacao.is_some() {
            return;
        }
        self.operacao = Some("configuracoes".into());
        let caminho_alterado = self
            .configuracoes
            .as_ref()
            .is_some_and(|atual| atual.instances_path != config.instances_path);
        let salvar = config.clone();
        let tarefa = self
            .runtime
            .spawn(async move { configuracoes_java::save_settings(salvar, &estado).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                match resultado {
                    Ok(()) => {
                        tela.configuracoes = Some(config);
                        if caminho_alterado {
                            tela.recarregar_instancias(cx);
                        }
                    }
                    Err(erro) => tela.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
