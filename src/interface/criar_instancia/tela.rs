use super::*;
use gpui::{img, Div, FontWeight, MouseButton, ObjectFit, StyledImage};

const LOADERS: [(&str, &str); 4] = [
    ("forge", "Forge"),
    ("fabric", "Fabric"),
    ("neoforge", "NeoForge"),
    ("vanilla", "Vanilla"),
];

fn campo() -> Div {
    div()
        .flex()
        .items_center()
        .h(px(42.))
        .rounded(px(8.))
        .px_3()
        .border_1()
        .border_color(rgba(0xffffff1a))
        .bg(rgba(0xffffff0d))
}
fn rotulo(texto: &'static str) -> Div {
    div().text_sm().font_weight(FontWeight::BOLD).child(texto)
}

impl Launcher {
    pub(in crate::interface) fn modal_criar_instancia(
        &self,
        c: &Criacao,
        nivel: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cabecalho = div()
            .flex()
            .items_center()
            .justify_between()
            .p_5()
            .border_b_1()
            .border_color(rgba(0xffffff0d))
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .child("Criar Instância"),
            )
            .child(
                div()
                    .id("fechar-criar")
                    .p_1p5()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .text_color(rgba(0xffffff99))
                    .hover(|s| s.bg(rgba(0xffffff1a)))
                    .child(icone("fechar", 18.))
                    .on_click(cx.listener(|t, _, w, cx| t.cancelar_criacao(w, cx))),
            );
        let imagem = div()
            .relative()
            .size(px(64.))
            .flex_shrink_0()
            .child(
                img(c
                    .previa_icone
                    .clone()
                    .map_or_else(assets::icone_dome, gpui::ImageSource::from))
                .size_full()
                .rounded(px(12.))
                .object_fit(ObjectFit::Cover),
            )
            .child(
                div()
                    .id("icone-nova-instancia")
                    .absolute()
                    .bottom(px(-4.))
                    .right(px(-4.))
                    .size(px(24.))
                    .rounded_full()
                    .bg(rgb(0x393939))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .hover(|s| s.bg(rgb(0x535353)))
                    .tooltip(|_, app| app.new(|_| Dica("Criar ícone")).into())
                    .child(icone("lapis", 12.))
                    .on_click(cx.listener(|t, _, w, cx| {
                        if let Some(c) = &t.criacao {
                            t.abrir_editor_icone(
                                Destino::Criacao(c.nome.entity_id()),
                                c.previa_icone.clone(),
                                None,
                                w,
                                cx,
                            )
                        }
                    })),
            );
        let nome = div().flex().gap_4().child(imagem).child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(div().text_sm().text_color(rgba(0xffffff99)).child("Nome"))
                .child(
                    Input::new(&c.nome)
                        .h(px(42.))
                        .rounded(px(8.))
                        .bg(rgba(0xffffff0d))
                        .border_color(rgba(0xffffff1a)),
                ),
        );
        let corpo = div()
            .flex()
            .flex_col()
            .p_5()
            .gap_5()
            .child(nome)
            .child(self.campo_minecraft(c, cx))
            .child(self.opcoes_loader(c, cx))
            .when(c.loader != "vanilla", |d| d.child(self.campo_loader(c, cx)))
            .when_some(c.erro.clone(), |d, e| {
                d.child(rolagem::suave(
                    "erro-criacao",
                    div()
                        .max_h(px(48.))
                        .text_xs()
                        .text_color(rgb(0xfca5a5))
                        .child(e),
                ))
            });
        let pode = c.pode_criar(cx);
        let rodape = div()
            .flex()
            .justify_end()
            .gap_3()
            .p_5()
            .border_t_1()
            .border_color(rgba(0xffffff0d))
            .child(
                div()
                    .id("cancelar-criacao")
                    .px_5()
                    .py_2()
                    .rounded(px(8.))
                    .hover(|s| s.bg(rgba(0xffffff1a)))
                    .cursor_pointer()
                    .child("Cancel")
                    .on_click(cx.listener(|t, _, w, cx| t.cancelar_criacao(w, cx))),
            )
            .child(
                div()
                    .id("criar-instancia")
                    .px_5()
                    .py_2()
                    .rounded(px(8.))
                    .font_weight(FontWeight::BOLD)
                    .bg(self.acento().normal())
                    .text_color(rgb(0))
                    .child("Create")
                    .when(!pode, |d| d.opacity(0.5))
                    .when(pode, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.bg(rgb(0x34d399)))
                            .on_click(cx.listener(|t, _, w, cx| t.criar_instancia(w, cx)))
                    }),
            );
        div()
            .absolute()
            .inset_0()
            .occlude()
            .opacity(nivel)
            .bg(rgba(0x000000b3))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|t, _, w, cx| {
                    t.cancelar_criacao(w, cx);
                    cx.stop_propagation()
                }),
            )
            .child(
                div()
                    .relative()
                    .top(px(20. * (1. - nivel)))
                    .w(px(448. * (0.95 + 0.05 * nivel)))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgb(0x1a1a1c))
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(cabecalho)
                    .child(corpo)
                    .child(rodape),
            )
    }

    fn opcoes_loader(&self, c: &Criacao, cx: &mut Context<Self>) -> Div {
        let ajuda = div()
            .size_4()
            .rounded_full()
            .border_1()
            .border_color(rgba(0xffffff33))
            .text_size(px(10.))
            .text_color(rgba(0xffffff66))
            .flex()
            .items_center()
            .justify_center()
            .child("?");
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(rotulo("Modloader"))
                    .child(ajuda),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(LOADERS.map(|(tipo, nome)| {
                        let ativo = c.loader == tipo;
                        div()
                            .id(tipo)
                            .flex()
                            .items_center()
                            .gap_2()
                            .rounded_full()
                            .px_3()
                            .py_1p5()
                            .cursor_pointer()
                            .text_sm()
                            .when(ativo, |d| {
                                d.bg(rgb(0x4ade80))
                                    .text_color(rgb(0))
                                    .font_weight(FontWeight::MEDIUM)
                            })
                            .when(!ativo, |d| {
                                d.bg(rgba(0xffffff0d))
                                    .text_color(rgba(0xffffff99))
                                    .hover(|s| s.bg(rgba(0xffffff1a)))
                            })
                            .child(
                                div()
                                    .size_3()
                                    .rounded_full()
                                    .border_2()
                                    .border_color(rgba(0xffffff4d))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(ativo, |d| {
                                        d.bg(rgb(0)).border_color(rgb(0)).child(
                                            div().size(px(6.)).rounded_full().bg(rgb(0x22c55e)),
                                        )
                                    }),
                            )
                            .child(nome)
                            .on_click(cx.listener(move |t, _, w, cx| {
                                t.fechar_lista_criacao(w, cx);
                                if let Some(c) = &mut t.criacao {
                                    if c.loader != tipo {
                                        c.loader = tipo;
                                        t.consultar_loader(cx);
                                    }
                                }
                            }))
                    })),
            )
    }

    fn campo_minecraft(&self, c: &Criacao, cx: &mut Context<Self>) -> Div {
        let aberto = c.lista == Some(Lista::Minecraft);
        let carregando = c.versoes.is_empty() && c.erro.is_none();
        let titulo = div()
            .flex()
            .items_center()
            .gap_2()
            .child(rotulo("Versão do Minecraft"))
            .when(c.snapshots, |d| {
                d.child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(0xfcd34d))
                        .child("SNAPSHOTS HABILITADOS"),
                )
            });
        let entrada = campo()
            .relative()
            .gap_2()
            .child(icone("pesquisar", 15.))
            .when(aberto, |d| d.border_color(self.acento().normal()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(aberto, |d| d.child(Input::new(&c.busca).appearance(false)))
                    .when(!aberto, |d| {
                        d.child(
                            div()
                                .id("pesquisar-minecraft")
                                .w_full()
                                .py_2()
                                .cursor_text()
                                .child(if carregando {
                                    "Carregando...".to_owned()
                                } else {
                                    c.versao.clone().unwrap_or_default()
                                })
                                .when(!carregando, |d| {
                                    d.on_click(
                                        cx.listener(|t, _, w, cx| t.abrir_busca_versao(w, cx)),
                                    )
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .id("alternar-minecraft")
                    .px_1()
                    .py_2()
                    .cursor_pointer()
                    .child(icone("chevronBaixo", 16.))
                    .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                    .when(!carregando, |d| {
                        d.on_click(cx.listener(move |t, _, w, cx| {
                            if aberto {
                                t.fechar_lista_criacao(w, cx);
                            } else {
                                t.abrir_busca_versao(w, cx)
                            }
                        }))
                    }),
            )
            .when(aberto, |d| {
                d.child(self.lista_versoes(c, Lista::Minecraft, cx))
            });
        div().flex().flex_col().gap_2().child(titulo).child(entrada)
    }
    fn abrir_busca_versao(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(c) = &mut self.criacao {
            c.lista = Some(Lista::Minecraft);
            c.busca.update(cx, |campo, cx| {
                campo.set_value("", w, cx);
                campo.focus(w, cx)
            });
            cx.notify();
        }
    }

    fn campo_loader(&self, c: &Criacao, cx: &mut Context<Self>) -> Div {
        let aberto = c.lista == Some(Lista::Loader);
        let valor = if c.consultando_loader {
            "Carregando...".to_owned()
        } else {
            c.versao_loader
                .clone()
                .unwrap_or_else(|| "Selecione...".into())
        };
        let entrada = campo()
            .id("abrir-loader")
            .relative()
            .justify_between()
            .cursor_pointer()
            .child(valor)
            .child(icone("chevronBaixo", 16.))
            .when(!c.versoes_loader.is_empty(), |d| {
                d.on_click(cx.listener(move |t, _, w, cx| {
                    t.foco.focus(w);
                    if let Some(c) = &mut t.criacao {
                        c.lista = (!aberto).then_some(Lista::Loader);
                        cx.notify()
                    }
                }))
            })
            .when(aberto, |d| {
                d.child(self.lista_versoes(c, Lista::Loader, cx))
            });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(rotulo("Versão do Loader"))
            .child(entrada)
    }

    fn lista_versoes(&self, c: &Criacao, tipo: Lista, cx: &mut Context<Self>) -> impl IntoElement {
        let mc = tipo == Lista::Minecraft;
        let (opcoes, atual): (Vec<_>, _) = if mc {
            (c.filtradas(cx).collect(), &c.versao)
        } else {
            (c.versoes_loader.iter().collect(), &c.versao_loader)
        };
        let lista = div()
            .flex()
            .flex_col()
            .max_h(px(192.))
            .bg(rgb(0x222224))
            .rounded(px(8.))
            .border_1()
            .border_color(rgba(0xffffff1a))
            .when(opcoes.is_empty(), |d| {
                d.child(
                    div()
                        .py_4()
                        .text_center()
                        .text_xs()
                        .text_color(rgba(0xffffff66))
                        .child(format!(
                            "Nenhuma versão encontrada para “{}”.",
                            c.busca.read(cx).value().trim()
                        )),
                )
            })
            .children(opcoes.into_iter().enumerate().map(|(indice, v)| {
                let ativo = atual.as_ref() == Some(v);
                let v = v.clone();
                div()
                    .id(("versao-criar", indice))
                    .px_3()
                    .py_2()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(0xffffff1a)))
                    .when(ativo, |d| {
                        d.text_color(self.acento().claro())
                            .bg(self.acento().fundo(30))
                    })
                    .child(v.clone())
                    .on_click(cx.listener(move |t, _, w, cx| {
                        cx.stop_propagation();
                        t.escolher_versao(tipo, v.clone(), w, cx)
                    }))
            }));
        gpui::deferred(
            div()
                .absolute()
                .left_0()
                .right_0()
                .occlude()
                .when(mc, |d| d.top(px(46.)))
                .when(!mc, |d| d.bottom(px(46.)))
                .on_mouse_down(MouseButton::Left, |_, w, cx| {
                    w.prevent_default();
                    cx.stop_propagation()
                })
                .on_mouse_down_out(cx.listener(move |t, _, _, cx| {
                    if !mc {
                        if let Some(c) = &mut t.criacao {
                            c.lista = None;
                            cx.notify()
                        }
                    }
                }))
                .child(rolagem::suave(
                    if mc {
                        "lista-minecraft"
                    } else {
                        "lista-loader"
                    },
                    lista,
                )),
        )
    }
}
