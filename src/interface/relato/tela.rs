use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, Context, Div, ExternalPaths, FontWeight, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, Pixels, SharedString, Size, StatefulInteractiveElement,
    Styled, StyledImage,
};
use gpui_component::{
    button::Button,
    input::Input,
    menu::{DropdownMenu, PopupMenuItem},
};

use super::{Launcher, Relato, LIMITE_ANEXOS, REPOSITORIO_ISSUES};
use crate::{
    aplicacao::instancias_basicas::open_browser,
    interface::{
        componentes::{acao, icone, painel},
        rolagem, video,
    },
};

impl Launcher {
    pub(in crate::interface) fn modal_relato(
        &self,
        tamanho: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let relato = self.relato.as_ref()?;
        let tela = cx.entity().downgrade();
        let fechar = move |_: &gpui::ClickEvent, janela: &mut gpui::Window, app: &mut gpui::App| {
            let _ = tela.update(app, |tela, cx| tela.fechar_relato(janela, cx));
        };
        let corpo = if relato.issue.is_some() {
            div()
                .p_5()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_color(self.acento().claro())
                        .child("Relato enviado."),
                )
                .child(acao("fechar-relato-enviado", "Fechar", "fechar").on_click(fechar.clone()))
        } else {
            let rotulo = if relato.enviando {
                "Enviando…"
            } else if relato.envio_iniciado {
                "Tentar confirmar envio"
            } else {
                "Enviar"
            };
            div()
                .flex()
                .flex_col()
                .min_h_0()
                .child(rolagem::suave(
                    "dados-relato",
                    self.campos_relato(relato, cx),
                ))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .items_center()
                        .gap_2()
                        .p_4()
                        .border_t_1()
                        .border_color(rgba(0xffffff1a))
                        .child(
                            acao("cancelar-relato", "Cancelar", "fechar")
                                .when(relato.bloqueado(), |b| b.opacity(0.4))
                                .when(!relato.bloqueado(), |b| b.on_click(fechar.clone())),
                        )
                        .child(
                            acao("enviar-relato", rotulo, "setaDireita")
                                .when(!relato.pode_enviar(cx), |b| b.opacity(0.4))
                                .when(relato.pode_enviar(cx), |b| {
                                    b.bg(self.acento().fundo(38))
                                        .text_color(self.acento().claro())
                                        .on_click(
                                            cx.listener(|tela, _, _, cx| tela.enviar_relato(cx)),
                                        )
                                }),
                        ),
                )
        };
        Some(
            div()
                .id("modal-relatar")
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x000000a8))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    painel()
                        .bg(rgb(0x141414))
                        .w((tamanho.width - px(32.)).min(px(576.)))
                        .max_h(tamanho.height * 0.88)
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(
                            div()
                                .p_4()
                                .flex()
                                .items_center()
                                .gap_2()
                                .border_b_1()
                                .border_color(rgba(0xffffff1a))
                                .child(
                                    div()
                                        .text_color(self.acento().claro())
                                        .child(icone("alerta", 20.)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .child("Reportar problema"),
                                )
                                .child(
                                    acao("fechar-relato", "Fechar", "fechar")
                                        .when(relato.bloqueado(), |b| b.opacity(0.4))
                                        .when(!relato.bloqueado(), |b| b.on_click(fechar.clone())),
                                ),
                        )
                        .child(corpo),
                ),
        )
    }

    fn campos_relato(&self, relato: &Relato, cx: &mut Context<Self>) -> Div {
        let editavel = !relato.envio_iniciado;
        let aceita_anexos = editavel
            && !relato.anexando
            && relato
                .descricao
                .midias()
                .filter(|midia| midia.visivel)
                .count()
                < LIMITE_ANEXOS
            && relato.previa.is_some();
        let tamanho_descricao = relato.descricao.serializar(true, cx).chars().count();
        div()
            .min_h_0()
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div().text_sm().child("Título").child(
                    painel().bg(rgb(0x191919)).mt_1().child(
                        Input::new(&relato.titulo)
                            .appearance(false)
                            .disabled(!editavel),
                    ),
                ),
            )
            .child(
                div().text_sm().child("Descrição").child(
                    painel()
                        .id("descricao-relato")
                        .bg(rgb(0x191919))
                        .mt_1()
                        .min_h(px(118.))
                        .flex()
                        .flex_col()
                        .when(aceita_anexos, |area| {
                            area.on_drop(cx.listener(
                                |tela, arquivos: &ExternalPaths, janela, cx| {
                                    tela.anexar_arquivos_relato(
                                        Some(arquivos.paths().to_vec()),
                                        janela,
                                        cx,
                                    );
                                },
                            ))
                        })
                        .children(relato.descricao.trechos.iter().enumerate().map(
                            |(indice, trecho)| {
                                let minimo = if relato.descricao.trechos.len() == 1 {
                                    92.
                                } else {
                                    29.
                                };
                                div()
                                    .id(SharedString::from(format!("trecho-relato-{indice}")))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div().min_h(px(minimo)).child(
                                            Input::new(&trecho.texto)
                                                .appearance(false)
                                                .disabled(!editavel || relato.anexando),
                                        ),
                                    )
                                    .children(trecho.midia.as_ref().map(|midia| {
                                        self.midia_relato(midia, editavel && !relato.anexando, cx)
                                    }))
                            },
                        ))
                        .when(editavel, |area| {
                            area.child(
                                div()
                                    .p_2()
                                    .border_t_1()
                                    .border_color(rgba(0xffffff1a))
                                    .child(
                                        acao(
                                            "anexos-relato",
                                            if relato.anexando {
                                                "Enviando anexos…"
                                            } else {
                                                "Anexar imagem ou vídeo"
                                            },
                                            "mais",
                                        )
                                        .when(!aceita_anexos, |b| b.opacity(0.4))
                                        .when(
                                            aceita_anexos,
                                            |b| {
                                                b.on_click(cx.listener(|tela, _, janela, cx| {
                                                    tela.anexar_arquivos_relato(None, janela, cx);
                                                }))
                                            },
                                        ),
                                    ),
                            )
                        }),
                ),
            )
            .when(tamanho_descricao > 10_000, |area| {
                area.child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xfca5a5))
                        .child("A descrição ultrapassou o limite de 10000 caracteres."),
                )
            })
            .when(relato.carregando_previa, |area| {
                area.child("Preparando diagnóstico…")
            })
            .children(relato.previa.as_ref().map(|previa| {
                div().flex().flex_col().gap_1().children(
                    [
                        ("Usuário", format!("{} ({})", previa.nome, previa.handle)),
                        ("Minecraft", previa.minecraft.clone()),
                        ("Launcher", previa.ambiente.versao_launcher.clone()),
                        ("Sistema", previa.ambiente.sistema_operacional.clone()),
                        ("Arquitetura", previa.ambiente.arquitetura.clone()),
                    ]
                    .map(|(rotulo, valor)| {
                        div()
                            .flex()
                            .items_start()
                            .gap_3()
                            .text_xs()
                            .child(div().w(px(85.)).text_color(rgba(0xffffff80)).child(rotulo))
                            .child(div().min_w_0().child(valor))
                    }),
                )
            }))
            .child(
                acao(
                    "incluir-logs-relato",
                    "Incluir logs",
                    if relato.incluir_logs {
                        "checagem"
                    } else {
                        "caixa"
                    },
                )
                .when(relato.incluir_logs, |b| b.text_color(self.acento().claro()))
                .when(editavel, |b| {
                    b.on_click(cx.listener(|tela, _, _, cx| {
                        if let Some(relato) = tela.relato.as_mut() {
                            relato.incluir_logs = !relato.incluir_logs;
                            cx.notify();
                        }
                    }))
                }),
            )
            .when(relato.incluir_logs, |area| {
                area.child(self.seletor_logs_relato(relato, cx))
            })
            .when(relato.incluir_logs && relato.mostrar_logs, |area| {
                let logs = relato.logs();
                area.child(rolagem::suave(
                    "detalhes-logs-relato",
                    painel()
                        .p_2()
                        .max_h(px(150.))
                        .text_xs()
                        .text_color(rgba(0xffffffb3))
                        .child(if logs.is_empty() {
                            "Nenhum log nesta sessão.".into()
                        } else {
                            logs
                        }),
                ))
            })
            .children(relato.erro.as_ref().map(|erro| {
                div()
                    .text_sm()
                    .text_color(rgb(0xfca5a5))
                    .child(erro.clone())
                    .when(relato.envio_iniciado, |area| {
                        area.child(
                            acao(
                                "conferir-issues-relato",
                                "Conferir issues no GitHub",
                                "globo",
                            )
                            .on_click(cx.listener(|tela, _, _, cx| {
                                tela.abrir_link_relato(REPOSITORIO_ISSUES.into(), cx)
                            })),
                        )
                    })
            }))
    }

    fn midia_relato(
        &self,
        midia: &super::editor::Midia,
        editavel: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = midia.anexo.id.clone();
        let video = midia.anexo.tipo.starts_with("video/");
        let id_video = midia.anexo.id.clone();
        let controle = acao(
            SharedString::from(format!("midia-relato-{id}")),
            if midia.visivel {
                "Remover"
            } else {
                "Desfazer remoção"
            },
            if midia.visivel {
                "fechar"
            } else {
                "recarregar"
            },
        )
        .on_click(cx.listener(move |tela, _, _, cx| tela.alternar_anexo_relato(&id, cx)));
        if !midia.visivel {
            return div().when(editavel, |area| area.px_3().py_1().child(controle));
        }
        div().px_3().py_1().child(
            painel()
                .p_2()
                .relative()
                .flex()
                .flex_col()
                .gap_2()
                .children(midia.imagem.as_ref().map(|imagem| {
                    img(imagem.clone())
                        .w_full()
                        .h(px(144.))
                        .object_fit(ObjectFit::Contain)
                }))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .child(midia.nome.clone()),
                        )
                        .when(video && midia.video.is_none(), |area| {
                            area.child(
                                acao(
                                    SharedString::from(format!("abrir-video-relato-{id_video}")),
                                    "Reproduzir",
                                    "setaDireita",
                                )
                                .on_click(cx.listener(
                                    move |tela, _, _, cx| {
                                        tela.reproduzir_anexo_relato(&id_video, cx)
                                    },
                                )),
                            )
                        })
                        .when(editavel, |area| area.child(controle)),
                )
                .children(
                    midia
                        .video
                        .as_ref()
                        .map(|player| video::controles_video(player, cx)),
                ),
        )
    }

    fn seletor_logs_relato(&self, relato: &Relato, cx: &mut Context<Self>) -> Div {
        let nome = relato
            .instancia
            .as_ref()
            .and_then(|id| self.instancias.iter().find(|i| &i.id == id))
            .map_or("Somente registros do launcher", |i| i.name.as_str())
            .to_owned();
        let instancias: Vec<_> = std::iter::once(("Somente registros do launcher".into(), None))
            .chain(
                self.instancias
                    .iter()
                    .map(|i| (i.name.clone(), Some(i.id.clone()))),
            )
            .collect();
        let tela = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_sm().child("Logs do Minecraft"))
            .child(if relato.envio_iniciado {
                Button::new("instancia-logs-relato")
                    .label(nome)
                    .into_any_element()
            } else {
                Button::new("instancia-logs-relato")
                    .label(nome)
                    .dropdown_menu(move |menu, _, _| {
                        instancias.iter().fold(menu, |menu, (nome, id)| {
                            let tela = tela.clone();
                            let id = id.clone();
                            menu.item(PopupMenuItem::new(nome.clone()).on_click(move |_, _, cx| {
                                let _ = tela.update(cx, |tela, cx| {
                                    tela.selecionar_logs_relato(id.clone(), cx)
                                });
                            }))
                        })
                    })
                    .into_any_element()
            })
            .child(
                acao(
                    "mostrar-logs-relato",
                    if relato.carregando_logs {
                        "Lendo logs…"
                    } else {
                        "Conferir logs que serão enviados"
                    },
                    "chevronBaixo",
                )
                .on_click(cx.listener(|tela, _, _, cx| {
                    if let Some(relato) = tela.relato.as_mut() {
                        relato.mostrar_logs = !relato.mostrar_logs;
                        cx.notify();
                    }
                })),
            )
    }

    fn abrir_link_relato(&mut self, url: String, cx: &mut Context<Self>) {
        if let Err(erro) = open_browser(url) {
            if let Some(relato) = self.relato.as_mut() {
                relato.erro = Some(erro);
                cx.notify();
            }
        }
    }
}
