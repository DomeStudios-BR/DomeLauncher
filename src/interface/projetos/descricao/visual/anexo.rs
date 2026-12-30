use super::super::midia::{self, Midia, OBJETO};
use super::Visual;
use crate::interface::{
    componentes::{icone, Dica},
    video,
};
use gpui::{prelude::*, *};
use gpui_component::input::{Input, InputEvent, InputState};

#[derive(Clone, Copy)]
pub(super) struct Arrasto {
    pos: usize,
    x: Pixels,
    inicio: f32,
    maximo: f32,
    atual: u16,
}

impl Arrasto {
    pub(super) fn mover(&mut self, x: Pixels) {
        self.atual = (self.inicio + f32::from(x - self.x))
            .round()
            .clamp(32., self.maximo) as u16;
    }
}

pub(super) struct Edicao {
    pos: usize,
    largura: Entity<InputState>,
    site: Entity<InputState>,
    erro: Option<&'static str>,
}

impl Visual {
    fn anexo(&self, pos: usize) -> Option<Midia> {
        self.doc.midias.iter().find(|m| m.posicao == pos).cloned()
    }

    fn selecionar_anexo(&mut self, pos: usize, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.anexo(pos) else { return };
        self.foco.focus(janela);
        self.estado.ancora = pos;
        self.estado.cursor = pos + OBJETO.len_utf8();
        let mut campo = |valor: String, dica: &'static str| {
            let campo = cx.new(|cx| {
                let mut entrada = InputState::new(janela, cx).placeholder(dica);
                entrada.set_value(valor, janela, cx);
                entrada
            });
            cx.subscribe(&campo, move |editor, entrada, evento, cx| {
                if matches!(evento, InputEvent::Blur | InputEvent::PressEnter { .. })
                    && editor
                        .edicao
                        .as_ref()
                        .is_some_and(|e| e.largura == entrada || e.site == entrada)
                {
                    editor.confirmar_anexo(cx);
                }
            })
            .detach();
            campo
        };
        self.edicao = Some(Edicao {
            pos,
            largura: campo(m.largura.map(|n| n.to_string()).unwrap_or_default(), "Auto"),
            site: campo(
                m.site.map(|u| u.to_string()).unwrap_or_default(),
                "https://...",
            ),
            erro: None,
        });
        cx.notify();
    }

    fn confirmar_anexo(&mut self, cx: &mut Context<Self>) {
        let Some(e) = &self.edicao else { return };
        let Some(mut m) = self.anexo(e.pos) else {
            return;
        };
        let url = e.site.read(cx).value();
        let largura = e.largura.read(cx).value();
        m.largura = midia::largura(&largura);
        m.site = midia::site(&url);
        let erro = if !url.trim().is_empty() && m.site.is_none() {
            Some("Informe um endereço HTTPS válido.")
        } else if !largura.trim().is_empty() && m.largura.is_none() {
            Some("A largura mínima é 32 px.")
        } else {
            None
        };
        if let Some(e) = self.edicao.as_mut() {
            e.erro = erro;
        }
        if erro.is_none() {
            self.gravar_anexo(m, cx);
        }
        cx.notify();
    }

    fn gravar_anexo(&mut self, m: Midia, cx: &mut Context<Self>) {
        if !self.habilitado
            || self
                .anexo(m.posicao)
                .is_none_or(|atual| atual.html() == m.html())
        {
            return;
        }
        let edicao = self.edicao.take();
        self.aplicar(m.fonte.clone(), &m.html(), None, cx);
        if self.anexo(m.posicao).is_some() {
            self.edicao = edicao;
            self.estado.ancora = m.posicao;
            self.estado.cursor = m.posicao + OBJETO.len_utf8();
        }
    }

    fn controles_anexo(&self, e: &Edicao, cx: &mut Context<Self>) -> Div {
        let pos = e.pos;
        let site = e.site.clone();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .p_2()
            .max_w(px(580.))
            .bg(rgb(0x181818))
            .border_1()
            .border_color(rgb(0x57cbb0))
            .child(div().w(px(75.)).child(Input::new(&e.largura)))
            .child("px")
            .children(
                [
                    ("left", "editor-AlignLeft", "Alinhar imagem à esquerda"),
                    ("center", "editor-AlignCenter", "Centralizar imagem"),
                    ("right", "editor-AlignRight", "Alinhar imagem à direita"),
                ]
                .map(|(lado, figura, titulo)| {
                    div()
                        .id(figura)
                        .size_8()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .when(self.anexo(pos).is_some_and(|m| m.lado == Some(lado)), |d| {
                            d.bg(rgb(0x20342e)).text_color(rgb(0x57cbb0))
                        })
                        .tooltip(move |_, app| app.new(|_| Dica(titulo)).into())
                        .child(icone(figura, 16.))
                        .on_click(cx.listener(move |editor, _, _, cx| {
                            if let Some(mut m) = editor.anexo(pos) {
                                m.lado = Some(lado);
                                editor.gravar_anexo(m, cx);
                            }
                        }))
                }),
            )
            .child(icone("editor-Link", 16.))
            .child(div().w(px(155.)).child(Input::new(&site)))
            .when(self.anexo(pos).is_some_and(|m| m.site.is_some()), |d| {
                d.child(
                    div()
                        .id("remover-link")
                        .cursor_pointer()
                        .child("Remover link")
                        .on_click(cx.listener(move |editor, _, janela, cx| {
                            site.update(cx, |campo, cx| campo.set_value("", janela, cx));
                            editor.confirmar_anexo(cx);
                        })),
                )
            })
            .children(
                e.erro
                    .map(|erro| div().text_color(rgb(0xfca5a5)).child(erro)),
            )
    }

    pub(super) fn render_anexo(&self, m: &Midia, cx: &mut Context<Self>) -> Div {
        let pos = m.posicao;
        let selecionado = self
            .edicao
            .as_ref()
            .filter(|e| e.pos == pos && self.habilitado);
        let largura = self
            .arrasto
            .filter(|a| a.pos == pos)
            .map(|a| a.atual)
            .or(m.largura);
        let imagem = std::rc::Rc::new(std::cell::Cell::new(256.0_f32));
        let area = std::rc::Rc::new(std::cell::Cell::new(1600.0_f32));
        let medir_imagem = imagem.clone();
        let medir_area = area.clone();
        let conteudo = if m.video() {
            if let Some((_, player)) = self.player.as_ref().filter(|(url, _)| url == &m.url) {
                video::controles_video(player, cx).into_any_element()
            } else {
                let url = m.url.clone();
                div()
                    .id(("tocar-anexo", pos))
                    .p_3()
                    .bg(rgb(0x101010))
                    .cursor_pointer()
                    .child("Reproduzir vídeo")
                    .on_click(cx.listener(move |editor, _, _, cx| {
                        let player =
                            video::iniciar_video(alhazen_gpui::Source::Http(url.clone()), cx);
                        editor.player = Some((url.clone(), player));
                        cx.notify();
                    }))
                    .into_any_element()
            }
        } else {
            let alt = m.alt.clone();
            img(m.url.to_string())
                .with_fallback(move || {
                    div()
                        .p_4()
                        .bg(rgb(0x202020))
                        .child(format!("Imagem indisponível · {alt}"))
                        .into_any_element()
                })
                .max_w_full()
                .max_h(px(480.))
                .object_fit(ObjectFit::Contain)
                .when(largura.is_some(), |i| i.w_full())
                .into_any_element()
        };
        div().child(
            div()
                .id(("midia-descricao", pos))
                .relative()
                .child(
                    canvas(
                        move |b, _, _| medir_area.set(f32::from(b.size.width)),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .flex()
                .flex_col()
                .w_full()
                .py_1()
                .gap_1()
                .text_xs()
                .when(m.lado == Some("center"), |d| d.items_center())
                .when(m.lado == Some("right"), |d| d.items_end())
                .when(m.lado.is_none() || m.lado == Some("left"), |d| {
                    d.items_start()
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("imagem")
                        .relative()
                        .max_w_full()
                        .cursor_pointer()
                        .when_some(largura, |d, n| d.w(px(n as f32)))
                        .when(m.video() && largura.is_none(), |d| d.w_full())
                        .when(selecionado.is_some(), |d| {
                            d.border_2().border_color(rgb(0x57cbb0))
                        })
                        .child(conteudo)
                        .child(
                            canvas(
                                move |b, _, _| medir_imagem.set(f32::from(b.size.width)),
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .when(self.habilitado, |d| {
                            d.on_click(cx.listener(move |editor, _, janela, cx| {
                                editor.selecionar_anexo(pos, janela, cx)
                            }))
                            .child(
                                div()
                                    .id("remover")
                                    .absolute()
                                    .right_1()
                                    .top_1()
                                    .size_7()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(rgb(0x181818))
                                    .text_color(rgb(0xffffff))
                                    .child("×")
                                    .tooltip(|_, app| app.new(|_| Dica("Remover anexo")).into())
                                    .on_click(cx.listener(move |editor, _, janela, cx| {
                                        cx.stop_propagation();
                                        if let Some(m) = editor.anexo(pos) {
                                            editor.inserir(m.fonte, "", janela, cx);
                                        }
                                    })),
                            )
                            .child(
                                div()
                                    .id("largura-anexo")
                                    .absolute()
                                    .right_0()
                                    .bottom_0()
                                    .size_6()
                                    .bg(rgb(0x20342e))
                                    .text_color(rgb(0x57cbb0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child("⤡")
                                    .tooltip(|_, app| {
                                        app.new(|_| Dica("Redimensionar imagem")).into()
                                    })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |editor, e: &MouseDownEvent, _, cx| {
                                            let maximo = area.get().clamp(32., 1600.);
                                            let inicio = imagem.get().clamp(32., maximo);
                                            editor.arrasto = Some(Arrasto {
                                                pos,
                                                x: e.position.x,
                                                inicio,
                                                maximo,
                                                atual: inicio.round() as u16,
                                            });
                                            cx.stop_propagation();
                                        }),
                                    ),
                            )
                        }),
                )
                .children(selecionado.map(|e| self.controles_anexo(e, cx))),
        )
    }

    pub(super) fn soltar_anexo(
        &mut self,
        _: &MouseUpEvent,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(Arrasto {
            pos,
            atual: largura,
            ..
        }) = self.arrasto.take()
        {
            if let Some(mut m) = self.anexo(pos) {
                m.largura = Some(largura);
                self.gravar_anexo(m, cx);
                self.selecionar_anexo(pos, janela, cx);
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::Arrasto;
    use gpui::px;
    #[test]
    fn arrasto_considera_a_largura_medida_e_o_espaco_do_editor() {
        let mut arrasto = Arrasto {
            pos: 0,
            x: px(100.),
            inicio: 380.,
            maximo: 500.,
            atual: 380,
        };
        arrasto.mover(px(145.));
        assert_eq!(arrasto.atual, 425);
        arrasto.mover(px(999.));
        assert_eq!(arrasto.atual, 500);
        arrasto.mover(px(-500.));
        assert_eq!(arrasto.atual, 32);
    }
}
