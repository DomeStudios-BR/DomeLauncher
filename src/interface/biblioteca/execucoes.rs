use super::*;
use crate::interface::rolagem;
use gpui::{Div, Pixels, SharedString, Window};

fn mostrar_lista(total: usize, selecionada_ativa: bool) -> bool {
    total > 2 || (total == 2 && !selecionada_ativa)
}

impl Launcher {
    fn ativas(&self) -> impl Iterator<Item = &Instance> {
        self.instancias
            .iter()
            .filter(|i| self.execucoes.get(&i.id) == Some(&true))
    }

    pub(super) fn jogar_barra(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        if self.operacao.is_some() {
            return;
        }
        self.lista_execucoes = false;
        if self.conta.is_some() && self.execucoes.get(&id) != Some(&true) {
            let outra = self.ativas().next().map(|i| i.id.clone());
            if let Some(atual) = outra {
                self.troca = Some((atual, id));
                w.focus(&self.foco);
                cx.notify();
                return;
            }
        }
        self.jogar(id, cx);
    }

    pub(in crate::interface) fn iniciar_se_parada(&mut self, id: String, cx: &mut Context<Self>) {
        if self.execucoes.get(&id) != Some(&true) && self.instancias.iter().any(|i| i.id == id) {
            self.jogar(id, cx)
        }
    }

    pub(in crate::interface) fn confirmar_troca(&mut self, encerrar: bool, cx: &mut Context<Self>) {
        let Some((atual, proxima)) = self.troca.take() else {
            return;
        };
        cx.notify();
        if self.operacao.is_some()
            || self.execucoes.get(&proxima) == Some(&true)
            || !self.instancias.iter().any(|i| i.id == proxima)
        {
            return;
        }
        if self.conta.is_none() {
            self.abrir_login(cx);
            return;
        }
        if encerrar && self.execucoes.get(&atual) == Some(&true) {
            self.operar_jogo(atual, None, Some(proxima), cx);
        } else {
            self.iniciar_se_parada(proxima, cx)
        }
    }

    pub(in crate::interface) fn modal_troca(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (atual, proxima) = self.troca.as_ref()?;
        let nome = |id: &String| {
            self.instancias
                .iter()
                .find(|i| &i.id == id)
                .map(|i| i.name.as_str())
        };
        let (a, b) = (nome(atual)?, nome(proxima)?);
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
                        .id("fundo-troca")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(rgba(0x00000099))
                        .on_click(cx.listener(|t, _, _, cx| {
                            t.troca = None;
                            cx.notify()
                        })),
                )
                .child(
                    painel()
                        .relative()
                        .occlude()
                        .w_full()
                        .max_w(px(448.))
                        .bg(rgb(0x181818))
                        .border_color(rgba(0xffffff26))
                        .p_5()
                        .shadow_xl()
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .child(format!("{a} está em execução")),
                        )
                        .child(
                            div()
                                .mt_2()
                                .text_color(rgba(0xffffff99))
                                .child(format!("Encerrar {a} e iniciar {b}?")),
                        )
                        .child(
                            div()
                                .mt_5()
                                .flex()
                                .flex_wrap()
                                .justify_end()
                                .gap_2()
                                .child(
                                    acao("cancelar-troca", "Cancelar", None)
                                        .bg(gpui::transparent_black())
                                        .on_click(cx.listener(|t, _, _, cx| {
                                            t.troca = None;
                                            cx.notify()
                                        })),
                                )
                                .child(
                                    acao("juntos", "Iniciar junto", None)
                                        .bg(rgba(0xffffff0a))
                                        .text_color(rgba(0xffffffcc))
                                        .on_click(
                                            cx.listener(|t, _, _, cx| t.confirmar_troca(false, cx)),
                                        ),
                                )
                                .child(
                                    base_acao("trocar", "Encerrar e iniciar", None)
                                        .bg(rgb(0x10b981))
                                        .border_color(rgb(0x34d399))
                                        .text_color(rgb(0x07120a))
                                        .hover(|s| s.bg(rgb(0x34d399)).text_color(rgb(0x07120a)))
                                        .on_click(
                                            cx.listener(|t, _, _, cx| t.confirmar_troca(true, cx)),
                                        ),
                                ),
                        ),
                ),
        )
    }

    fn botao_encerrar(&self, id: String, lista: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let pendente = self.operacao.as_ref() == Some(&id);
        let texto = match (lista, pendente) {
            (true, true) => "Encerrando…",
            (true, false) => "Encerrar",
            (false, true) => "encerrando",
            _ => "encerrar",
        };
        div()
            .id(SharedString::from(format!("parar-{id}")))
            .flex_shrink_0()
            .text_color(rgba(0xfca5a5cc))
            .underline()
            .cursor_pointer()
            .hover(|s| s.text_color(rgb(0xfca5a5)))
            .when(self.operacao.is_some(), |d| d.opacity(0.5))
            .child(texto)
            .on_click(cx.listener(move |t, _, _, cx| {
                cx.stop_propagation();
                if t.execucoes.get(&id) == Some(&true) {
                    t.jogar(id.clone(), cx)
                }
            }))
    }

    pub(super) fn indicador_execucoes(
        &self,
        id: &str,
        altura: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let outra = self.ativas().find(|i| i.id != id)?;
        let total = self.ativas().count();
        let lista = mostrar_lista(total, self.execucoes.get(id) == Some(&true));
        let alvo = outra.id.clone();
        let mut linha = div()
            .relative()
            .mt(px(2.))
            .flex()
            .items_center()
            .gap_1p5()
            .text_size(px(11.))
            .text_color(rgb(0x6ee7b7))
            .child(
                div()
                    .size(px(6.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(rgb(0x34d399)),
            );
        if !lista {
            return Some(
                linha
                    .child(
                        div()
                            .id("outra-ativa")
                            .min_w_0()
                            .text_ellipsis()
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .child(format!("{} em execução", outra.name))
                            .on_click(cx.listener(move |t, _, _, cx| {
                                t.selecionada = Some(alvo.clone());
                                cx.notify()
                            })),
                    )
                    .child(div().text_color(rgba(0xffffff4d)).child("·"))
                    .child(self.botao_encerrar(outra.id.clone(), false, cx)),
            );
        }
        linha = linha.child(
            div()
                .id("abrir-execucoes")
                .flex()
                .items_center()
                .gap_1p5()
                .cursor_pointer()
                .hover(|s| s.underline())
                .child(format!("{total} instâncias em execução"))
                .child(icone("chevronBaixo", 12.))
                .on_click(cx.listener(|t, _, _, cx| {
                    cx.stop_propagation();
                    t.lista_execucoes = !t.lista_execucoes;
                    t.menu_instancia = false;
                    cx.notify()
                })),
        );
        if self.lista_execucoes {
            let itens = div().max_h(altura * 0.4).children(self.ativas().map(|i| {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px_2()
                    .py_1p5()
                    .text_xs()
                    .hover(|s| s.bg(rgba(0xffffff0d)))
                    .child(
                        div()
                            .min_w_0()
                            .text_ellipsis()
                            .font_weight(FontWeight::BOLD)
                            .child(i.name.clone()),
                    )
                    .child(self.botao_encerrar(i.id.clone(), true, cx))
            }));
            linha = linha.child(gpui::deferred(
                painel()
                    .id("lista-ativas")
                    .absolute()
                    .bottom(px(28.))
                    .left_0()
                    .occlude()
                    .w(px(256.))
                    .p_2()
                    .bg(rgb(0x181818))
                    .text_color(rgb(0xffffff))
                    .shadow_xl()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                        t.lista_execucoes = false;
                        cx.notify()
                    }))
                    .child(rolagem::suave("execucoes-rolagem", itens)),
            ));
        }
        Some(linha)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn mostra_lista_apenas_quando_ha_outras_duas() {
        assert!(!mostrar_lista(1, false));
        assert!(!mostrar_lista(2, true));
        assert!(mostrar_lista(2, false));
        assert!(mostrar_lista(3, true));
    }
}
