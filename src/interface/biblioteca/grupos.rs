use super::*;
use gpui_component::input::Input;

#[derive(Clone)]
struct ArrastoGrupo(u64, String);
impl gpui::Render for ArrastoGrupo {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p_2().bg(rgb(0x272727)).child(self.1.clone())
    }
}

impl Launcher {
    pub(super) fn criar_grupo(&mut self, w: &mut gpui::Window, cx: &mut Context<Self>) {
        self.preferencias_biblioteca.criacao += 1;
        let nome = String::from("Novo Grupo");
        let id = self.preferencias_biblioteca.grupos.criar(nome.clone());
        self.editar_grupo(id, nome, w, cx);
        self.salvar_biblioteca(cx);
    }
    pub(super) fn mover_para_grupo(
        &mut self,
        ids: indexmap::IndexSet<String>,
        grupo: u64,
        cx: &mut Context<Self>,
    ) {
        let mut todas: Vec<_> = self.instancias.iter().collect();
        self.preferencias_biblioteca.ordenar(&mut todas);
        let ordem = todas.into_iter().map(|i| i.id.clone()).collect();
        self.preferencias_biblioteca.transferir(ordem, ids, grupo);
        self.salvar_biblioteca(cx);
    }

    pub(in crate::interface) fn salvar_nome_grupo(&mut self, cx: &mut Context<Self>) {
        let nome = self
            .nome_grupo_biblioteca
            .read(cx)
            .value()
            .trim()
            .to_owned();
        if nome.is_empty() {
            return;
        }
        if let Some(id) = self.preferencias_biblioteca.editando.take() {
            if let Some(g) = self.preferencias_biblioteca.grupos.obter(id) {
                g.nome = nome
            }
            self.salvar_biblioteca(cx);
        }
    }
    pub(super) fn editar_grupo(
        &mut self,
        id: u64,
        nome: String,
        janela: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.preferencias_biblioteca.excluindo = None;
        self.preferencias_biblioteca.editando = Some(id);
        self.nome_grupo_biblioteca.update(cx, |campo, cx| {
            campo.set_value(nome, janela, cx);
            campo.focus(janela, cx);
            janela.on_next_frame(|w, cx| {
                w.dispatch_action(Box::new(gpui_component::input::SelectAll), cx)
            });
        });
        cx.notify();
    }

    pub(super) fn grupo_biblioteca(
        &self,
        g: &estado::Grupo,
        itens: Vec<&Instance>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let prefs = &self.preferencias_biblioteca;
        let id = g.id;
        let nome = g.nome.clone();
        let lista = prefs.lista;

        let cabecalho = div()
            .id(("grupo", id))
            .flex()
            .items_center()
            .gap_2()
            .py_1()
            .text_xs()
            .text_color(rgba(0xffffff88))
            .drag_over::<ArrastoInstancia>(|d, _, _, _| d.bg(rgba(0x34d39922)))
            .on_drop(cx.listener(move |tela, a: &ArrastoInstancia, _, cx| {
                tela.mover_para_grupo([a.id.clone()].into(), id, cx);
            }))
            .drag_over::<ArrastoGrupo>(|d, _, _, _| d.bg(rgba(0x34d39922)))
            .on_drop(cx.listener(move |tela, a: &ArrastoGrupo, _, cx| {
                tela.preferencias_biblioteca.grupos.reposicionar(a.0, id);
                tela.salvar_biblioteca(cx);
            }));
        let cabecalho =
            if prefs.editando == Some(id) {
                cabecalho
                    .child(
                        div()
                            .w(px(235.))
                            .child(Input::new(&self.nome_grupo_biblioteca).small()),
                    )
                    .child(
                        acao(("salvar-grupo", id), "Salvar", "confirmar")
                            .on_click(cx.listener(|t, _, _, cx| t.salvar_nome_grupo(cx))),
                    )
                    .child(acao(("cancelar-grupo", id), "Cancelar", "fechar").on_click(
                        cx.listener(|t, _, _, cx| {
                            t.preferencias_biblioteca.editando = None;
                            cx.notify()
                        }),
                    ))
            } else if prefs.excluindo == Some(id) {
                cabecalho
                    .child(format!("Excluir “{}” e manter as instâncias?", g.nome))
                    .child(
                        acao(("excluir-grupo", id), "Excluir", "lixeira").on_click(cx.listener(
                            move |t, _, _, cx| {
                                t.preferencias_biblioteca.excluir(id);
                                t.preferencias_biblioteca.excluindo = None;
                                t.salvar_biblioteca(cx);
                            },
                        )),
                    )
                    .child(
                        acao(("cancelar-exclusao", id), "Cancelar", "fechar").on_click(
                            cx.listener(|t, _, _, cx| {
                                t.preferencias_biblioteca.excluindo = None;
                                cx.notify()
                            }),
                        ),
                    )
            } else {
                cabecalho
                    .child(
                        div()
                            .id(("alternar", id))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icone(
                                if g.recolhido {
                                    "setaDireita"
                                } else {
                                    "chevronBaixo"
                                },
                                12.,
                            ))
                            .child(nome.clone())
                            .child(itens.len().to_string())
                            .on_drag(ArrastoGrupo(id, nome.clone()), |a, _, _, cx| {
                                cx.new(|_| a.clone())
                            })
                            .on_click(cx.listener(move |t, _, _, cx| {
                                if let Some(g) = t.preferencias_biblioteca.grupos.obter(id) {
                                    g.recolhido = !g.recolhido
                                }
                                t.salvar_biblioteca(cx);
                            })),
                    )
                    .child(
                        div()
                            .id(("editar", id))
                            .cursor_pointer()
                            .p_1()
                            .child(icone("lapis", 12.))
                            .on_click(cx.listener(move |t, _, w, cx| {
                                t.editar_grupo(id, nome.clone(), w, cx)
                            })),
                    )
                    .when(prefs.grupos.todos().len() > 1, |d| {
                        d.child(
                            div()
                                .id(("remover", id))
                                .p_1()
                                .cursor_pointer()
                                .child(icone("lixeira", 12.))
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    t.preferencias_biblioteca.excluindo = Some(id);
                                    cx.notify()
                                })),
                        )
                    })
            };
        div()
            .flex()
            .flex_col()
            .px_1()
            .pb_2()
            .child(
                cabecalho
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |t, e: &gpui::MouseDownEvent, w, cx| {
                            t.abrir_menu_biblioteca(Alvo::Grupo(id), e, w, cx);
                        }),
                    ),
            )
            .child(crate::interface::animacoes::Grupo {
                id: ("expansao-biblioteca", id).into(),
                aberto: !g.recolhido,
                conteudo: div()
                    .pt_2()
                    .flex()
                    .gap_2()
                    .when(lista, |d| d.flex_col())
                    .when(!lista, |d| d.flex_wrap())
                    .children(itens.into_iter().map(|i| {
                        crate::interface::animacoes::reposicionar(
                            gpui::SharedString::from(format!("posicao-{}", i.id)),
                            self.cartao_instancia(i, cx),
                        )
                    })),
            })
    }

    pub(in crate::interface) fn barra_selecao(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let ids = self.preferencias_biblioteca.selecao.as_ref()?;
        let vazio = ids.is_empty();
        let exportando = !self.preferencias_biblioteca.exportando.is_empty();
        let aberto = self.preferencias_biblioteca.mover_aberto && !vazio;
        let botao = |id: &'static str| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_1p5()
                .px(px(10.))
                .py_1p5()
                .text_size(px(10.))
                .font_weight(FontWeight::BOLD)
                .cursor_pointer()
        };
        let acao_lote = |id| {
            botao(id)
                .border_1()
                .border_color(rgba(0xffffff1a))
                .bg(rgba(0xffffff0a))
                .text_color(rgba(0xffffffa6))
                .hover(|s| s.bg(rgba(0xffffff1a)).text_color(rgb(0xffffff)))
        };
        let mover = div()
            .relative()
            .child(
                acao_lote("mover-grupo")
                    .child(icone("pasta", 12.))
                    .child("Mover para")
                    .child(icone("chevronBaixo", 11.))
                    .when(vazio, |d| d.opacity(0.35))
                    .when(!vazio, |d| {
                        d.on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |t, _, _, cx| {
                                t.preferencias_biblioteca.mover_aberto = !aberto;
                                cx.notify();
                            }),
                        )
                    }),
            )
            .when(aberto, |d| {
                let grupos = div().flex().flex_col().max_h(px(280.)).children(
                    self.preferencias_biblioteca
                        .grupos
                        .todos()
                        .iter()
                        .map(|grupo| {
                            let id = grupo.id;
                            div()
                                .id(("mover-selecao", id))
                                .flex()
                                .items_center()
                                .gap_2()
                                .px(px(10.))
                                .py_2()
                                .flex_shrink_0()
                                .text_size(px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgba(0xffffff99))
                                .hover(|s| s.bg(rgba(0xffffff12)).text_color(rgb(0xffffff)))
                                .cursor_pointer()
                                .child(icone("pasta", 11.))
                                .child(div().min_w_0().text_ellipsis().child(grupo.nome.clone()))
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    t.preferencias_biblioteca.mover_aberto = false;
                                    if let Some(ids) = t.preferencias_biblioteca.selecao.take() {
                                        t.mover_para_grupo(ids, id, cx)
                                    }
                                }))
                        }),
                );
                d.child(gpui::deferred(
                    painel()
                        .id("destinos-selecao")
                        .absolute()
                        .bottom(px(34.))
                        .left_0()
                        .w(px(176.))
                        .p_1()
                        .bg(rgb(0x171719))
                        .border_color(rgba(0xffffff1f))
                        .shadow_xl()
                        .occlude()
                        .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                            t.preferencias_biblioteca.mover_aberto = false;
                            cx.notify()
                        }))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(crate::interface::rolagem::suave("grupos-destino", grupos)),
                ))
            });
        let barra = div()
            .occlude()
            .flex()
            .items_center()
            .gap_2()
            .p_2()
            .shadow_xl()
            .bg(rgb(0x151516))
            .border_1()
            .border_color(rgba(0x34d39933))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .border_r_1()
                    .border_color(rgba(0xffffff1a))
                    .px_2()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgba(0xffffffb3))
                    .child(format!(
                        "{} selecionada{}",
                        ids.len(),
                        if ids.len() == 1 { "" } else { "s" }
                    )),
            )
            .child(
                botao("todas")
                    .px_2()
                    .text_color(rgba(0xffffff73))
                    .hover(|d| d.text_color(rgb(0xffffff)))
                    .child("Selecionar todas")
                    .on_click(cx.listener(|t, _, _, cx| {
                        t.preferencias_biblioteca.selecao =
                            Some(t.instancias.iter().map(|i| i.id.clone()).collect());
                        cx.notify();
                    })),
            )
            .child(mover)
            .child(
                acao_lote("exportar-varias")
                    .child(icone("download", 12.))
                    .child("Exportar")
                    .when(vazio || exportando, |d| d.opacity(0.35))
                    .when(!vazio && !exportando, |d| {
                        d.on_click(cx.listener(|t, _, _, cx| {
                            if let Some(ids) = &t.preferencias_biblioteca.selecao {
                                t.exportar(ids.iter().cloned().collect(), true, cx)
                            }
                        }))
                    }),
            )
            .child(
                botao("excluir-varias")
                    .text_color(rgba(0xfca5a5b3))
                    .hover(|s| s.bg(rgba(0xef44441a)).text_color(rgb(0xfecaca)))
                    .child(icone("lixeira", 12.))
                    .child("Excluir")
                    .when(vazio, |d| d.opacity(0.35))
                    .when(!vazio, |d| {
                        d.on_click(cx.listener(|t, _, _, cx| {
                            t.preferencias_biblioteca.confirmar_exclusao =
                                Some(t.itens_selecionados());
                            cx.notify();
                        }))
                    }),
            )
            .child(
                botao("cancelar-selecao")
                    .p_1p5()
                    .text_color(rgba(0xffffff59))
                    .hover(|s| s.text_color(rgb(0xffffff)))
                    .child(icone("fechar", 13.))
                    .tooltip(|_, app| {
                        app.new(|_| {
                            crate::interface::componentes::Dica("Cancelar seleção múltipla")
                        })
                        .into()
                    })
                    .on_click(cx.listener(|t, _, _, cx| {
                        t.preferencias_biblioteca.selecao = None;
                        t.preferencias_biblioteca.mover_aberto = false;
                        cx.notify()
                    })),
            );
        Some(
            div()
                .absolute()
                .bottom(if self.selecionada.is_some() {
                    px(108.)
                } else {
                    px(20.)
                })
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(barra),
        )
    }
}
