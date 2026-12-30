use super::*;
use crate::interface::{componentes::Dica, editor_icone::Destino};
use gpui::{Div, Entity, MouseButton, Window};
use gpui_component::input::{Input, InputEvent, InputState, SelectAll};

pub(in crate::interface) struct EdicaoInstancia {
    id: String,
    nome: Entity<InputState>,
    salvando: bool,
    erro: Option<String>,
}

fn ultimo_acesso(valor: Option<&str>) -> String {
    valor
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%d/%m/%Y, %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "Nunca jogado".into())
}

fn item(id: &'static str, texto: &'static str) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .px_3()
        .py_2()
        .text_sm()
        .cursor_pointer()
        .child(texto)
}

impl Launcher {
    pub(super) fn opcoes_barra(&self, i: &Instance, cx: &mut Context<Self>) -> impl IntoElement {
        let aberto = self.menu_instancia;
        let gerenciando = matches!(self.pagina, Pagina::Instancia(_));
        let id = i.id.clone();
        let pasta = id.clone();
        let excluir = (id.clone(), i.name.clone());
        div()
            .relative()
            .child(
                div()
                    .id("opcoes-instancia")
                    .size(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .text_color(rgba(0xffffff99))
                    .hover(|s| s.border_color(rgba(0xffffff33)).text_color(rgb(0xffffff)))
                    .child(icone("maisVertical", 20.))
                    .when(!self.menu_instancia, |d| {
                        d.tooltip(|_, app| app.new(|_| Dica("Opções da instância")).into())
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |t, _, _, cx| {
                            cx.stop_propagation();
                            t.lista_execucoes = false;
                            t.menu_instancia = !aberto;
                            cx.notify()
                        }),
                    ),
            )
            .when(self.menu_instancia, |d| {
                d.child(gpui::deferred(
                    painel()
                        .id("menu-barra")
                        .absolute()
                        .bottom(px(52.))
                        .right_0()
                        .occlude()
                        .w(px(224.))
                        .p_2()
                        .bg(rgb(0x181818))
                        .border_color(rgba(0xffffff26))
                        .shadow_xl()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                            t.menu_instancia = false;
                            cx.notify()
                        }))
                        .child(
                            item(
                                "gerenciar",
                                if gerenciando {
                                    "Editar instância"
                                } else {
                                    "Gerenciar instância"
                                },
                            )
                            .hover(|s| s.bg(rgba(0xffffff0d)))
                            .on_click(cx.listener(
                                move |t, _, w, cx| {
                                    t.menu_instancia = false;
                                    if gerenciando {
                                        t.editar_nome(&id, w, cx)
                                    } else {
                                        t.navegar(Pagina::Instancia(id.clone()), cx)
                                    }
                                },
                            )),
                        )
                        .child(
                            item("abrir-pasta", "Abrir pasta")
                                .hover(|s| s.bg(rgba(0xffffff0d)))
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    t.menu_instancia = false;
                                    t.abrir_pasta(&pasta, cx);
                                    cx.notify()
                                })),
                        )
                        .when(gerenciando, |d| {
                            d.child(
                                item("excluir-instancia", "Excluir instância")
                                    .text_color(rgb(0xf87171))
                                    .hover(|s| s.bg(rgba(0xf871711a)))
                                    .on_click(cx.listener(move |t, _, _, cx| {
                                        t.menu_instancia = false;
                                        t.preferencias_biblioteca.confirmar_exclusao =
                                            Some(vec![excluir.clone()]);
                                        cx.notify()
                                    })),
                            )
                        }),
                ))
            })
    }

    fn editar_nome(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.instancias.iter().find(|i| i.id == id) else {
            return;
        };
        let nome = cx.new(|cx| InputState::new(w, cx).default_value(i.name.clone()));
        cx.subscribe_in(&nome, w, |t, _, e, _, cx| {
            if matches!(e, InputEvent::PressEnter { secondary: false }) && t.editor_icone.is_none()
            {
                t.salvar_nome(cx)
            }
        })
        .detach();
        let campo = nome.downgrade();
        w.on_next_frame(move |w, cx| {
            if let Some(campo) = campo.upgrade() {
                campo.update(cx, |entrada, cx| entrada.focus(w, cx));
                w.on_next_frame(move |w, cx| {
                    if gpui::Focusable::focus_handle(campo.read(cx), cx).is_focused(w) {
                        w.dispatch_action(Box::new(SelectAll), cx);
                    }
                });
            }
        });
        self.edicao_instancia = Some(EdicaoInstancia {
            id: id.to_owned(),
            nome,
            salvando: false,
            erro: None,
        });
        cx.notify();
    }

    pub(in crate::interface) fn cancelar_edicao_instancia(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(e) = &self.edicao_instancia else {
            return false;
        };
        if !e.salvando {
            self.edicao_instancia = None;
            cx.notify()
        }
        true
    }

    fn salvar_nome(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.edicao_instancia.as_mut() else {
            return;
        };
        if e.salvando {
            return;
        }
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let id = e.id.clone();
        let nome = e.nome.read(cx).value().trim().to_owned();
        if nome.is_empty() {
            e.erro = Some("O nome da instância não pode ficar vazio.".into());
            cx.notify();
            return;
        }
        e.salvando = true;
        let tarefa = self.runtime.spawn(async move {
            instancias_basicas::update_instance_name(&estado, id, nome).await
        });
        cx.spawn(async move |t, cx| {
            let resultado = tarefa.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = t.update(cx, |t, cx| {
                match resultado {
                    Ok(()) => {
                        t.edicao_instancia = None;
                        t.recarregar_instancias(cx);
                    }
                    Err(erro) => {
                        if let Some(e) = &mut t.edicao_instancia {
                            e.erro = Some(erro);
                            e.salvando = false;
                        }
                    }
                }
                cx.notify()
            });
        })
        .detach();
        cx.notify()
    }

    pub(in crate::interface) fn modal_edicao_instancia(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let e = self.edicao_instancia.as_ref()?;
        let i = self.instancias.iter().find(|i| i.id == e.id)?;
        let id = i.id.clone();
        let info = |figura, texto: String| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(icone(figura, 14.))
                .child(texto)
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .child(
                    div()
                        .id("fundo-editar")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(rgba(0x000000b3)),
                )
                .child(
                    painel()
                        .relative()
                        .occlude()
                        .w_full()
                        .max_w(px(576.))
                        .p_5()
                        .bg(rgb(0x121214))
                        .border_color(rgba(0xffffff26))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .id("icone-edicao")
                                        .relative()
                                        .size(px(44.))
                                        .flex_shrink_0()
                                        .rounded_xl()
                                        .overflow_hidden()
                                        .cursor_pointer()
                                        .child(self.imagem_instancia(i, 44.))
                                        .child(
                                            div()
                                                .absolute()
                                                .inset_0()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .opacity(0.)
                                                .bg(rgba(0x00000099))
                                                .hover(|s| s.opacity(1.))
                                                .child(icone("lapis", 16.)),
                                        )
                                        .when(!e.salvando, |d| {
                                            d.on_click(cx.listener(move |t, _, w, cx| {
                                                let fonte = t
                                                    .instancias
                                                    .iter()
                                                    .find(|i| i.id == id)
                                                    .and_then(|i| i.icon.clone());
                                                let previa = fonte
                                                    .as_ref()
                                                    .and_then(|f| t.icones.get(f))
                                                    .cloned();
                                                t.abrir_editor_icone(
                                                    Destino::Instancia(id.clone()),
                                                    previa,
                                                    fonte,
                                                    w,
                                                    cx,
                                                );
                                            }))
                                        }),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex_1()
                                        .child(
                                            div()
                                                .max_w(px(384.))
                                                .font_weight(FontWeight::BOLD)
                                                .child(Input::new(&e.nome)),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap_3()
                                                .text_xs()
                                                .text_color(rgba(0xffffff80))
                                                .child(info(
                                                    "globo",
                                                    format!(
                                                        "{} {}",
                                                        i.loader_type
                                                            .as_deref()
                                                            .unwrap_or("Vanilla"),
                                                        i.version
                                                    ),
                                                ))
                                                .child(info("relogio", tempo_jogado(i, false)))
                                                .child(info(
                                                    "calendario",
                                                    ultimo_acesso(i.last_played.as_deref()),
                                                )),
                                        ),
                                ),
                        )
                        .when_some(e.erro.clone(), |d, erro| {
                            d.child(div().mt_2().text_sm().text_color(rgb(0xfca5a5)).child(erro))
                        })
                        .child(
                            div()
                                .mt_5()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    base_acao("cancelar-nome", "Cancelar", None)
                                        .rounded_xl()
                                        .border_0()
                                        .text_sm()
                                        .px_4()
                                        .bg(rgba(0xffffff0d))
                                        .hover(|s| s.bg(rgba(0xffffff1a)))
                                        .on_click(cx.listener(|t, _, _, cx| {
                                            t.cancelar_edicao_instancia(cx);
                                        })),
                                )
                                .child(
                                    base_acao(
                                        "salvar-nome",
                                        "Salvar",
                                        if e.salvando { "carregando" } else { "salvar" },
                                    )
                                    .rounded_xl()
                                    .border_0()
                                    .text_sm()
                                    .px_4()
                                    .bg(rgb(0x10b981))
                                    .text_color(rgb(0))
                                    .hover(|s| s.bg(rgb(0x34d399)))
                                    .when(e.salvando, |d| d.opacity(0.5))
                                    .on_click(cx.listener(|t, _, _, cx| t.salvar_nome(cx))),
                                ),
                        ),
                ),
        )
    }
}
