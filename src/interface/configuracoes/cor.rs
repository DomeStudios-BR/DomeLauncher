use std::{cell::Cell, rc::Rc};

use gpui::prelude::FluentBuilder;
use gpui::{
    canvas, div, fill, hsla, linear_color_stop, linear_gradient, point, px, rgb, rgba, size,
    AppContext, Bounds, Context, CursorStyle, Div, DragMoveEvent, Empty, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Point, Render, Rgba, Stateful, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::input::Input;

use super::{codigo_hex_valido, Campos, GlobalSettings, Launcher};
use crate::interface::cores::Acento;

const PRESETS: [(&str, &str, u32); 4] = [
    ("Azul", "#3B82F6", 0x3b82f6),
    ("Vermelho", "#EF4444", 0xef4444),
    ("Verde", "#10B981", 0x10b981),
    ("Amarelo", "#EAB308", 0xeab308),
];

#[derive(Clone, Copy)]
pub(super) struct Hsv {
    matiz: f32,
    saturacao: f32,
    valor: f32,
}

impl Hsv {
    pub(super) fn de_hex(codigo: &str) -> Self {
        let Rgba { r, g, b, .. } = Acento::de_hex(codigo).normal();
        let max = r.max(g).max(b);
        let delta = max - r.min(g).min(b);
        let setor = if delta == 0. {
            0.
        } else if max == r {
            (g - b) / delta
        } else if max == g {
            (b - r) / delta + 2.
        } else {
            (r - g) / delta + 4.
        };
        Self {
            matiz: (setor / 6.).rem_euclid(1.),
            saturacao: if max == 0. { 0. } else { delta / max },
            valor: max,
        }
    }

    fn hex(self) -> String {
        let croma = self.valor * self.saturacao;
        let setor = self.matiz * 6.;
        let intermediario = croma * (1. - (setor % 2. - 1.).abs());
        let canais = match setor as u8 {
            0 => [croma, intermediario, 0.],
            1 => [intermediario, croma, 0.],
            2 => [0., croma, intermediario],
            3 => [0., intermediario, croma],
            4 => [intermediario, 0., croma],
            _ => [croma, 0., intermediario],
        };
        let [r, g, b] = canais.map(|c| ((c + self.valor - croma) * 255.).round() as u8);
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EixoCor {
    SaturacaoValor,
    Matiz,
}

impl Render for EixoCor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

impl Launcher {
    pub(super) fn seletor_de_cor(
        &self,
        config: &GlobalSettings,
        campos: &Campos,
        cx: &mut Context<Self>,
    ) -> Div {
        let aberto = self.tela_configuracoes.mostrar_cor;
        let predefinida = PRESETS
            .iter()
            .any(|(_, hex, _)| *hex == config.cor_destaque);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .pt_4()
            .border_t_1()
            .border_color(rgba(0xffffff0d))
            .child(
                div()
                    .child(
                        div()
                            .text_sm()
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Cor de destaque"),
                    )
                    .child(
                        div()
                            .mt_1()
                            .text_xs()
                            .line_height(px(16.))
                            .text_color(rgba(0xffffff4d))
                            .child("Escolha uma cor pronta ou abra o seletor personalizado."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children(PRESETS.into_iter().map(|(nome, hex, cor)| {
                        amostra(
                            nome,
                            config.cor_destaque == hex,
                            div().size(px(16.)).bg(rgb(cor)),
                        )
                        .on_click(cx.listener(
                            move |tela, _, janela, cx| {
                                tela.tela_configuracoes.mostrar_cor = false;
                                tela.definir_cor(hex, janela, cx);
                                cx.notify();
                            },
                        ))
                    }))
                    .child(
                        amostra(
                            "Personalizado",
                            aberto || !predefinida,
                            div().size(px(16.)).child(faixa_matiz()),
                        )
                        .on_click(cx.listener(|tela, _, _, cx| {
                            tela.tela_configuracoes.mostrar_cor =
                                !tela.tela_configuracoes.mostrar_cor;
                            cx.notify();
                        })),
                    ),
            )
            .when(aberto, |p| p.child(self.painel_cor(campos, cx)))
    }

    fn painel_cor(&self, campos: &Campos, cx: &mut Context<Self>) -> Div {
        let hsv = self.tela_configuracoes.hsv;
        let valido = codigo_hex_valido(campos.hex.read(cx).value().trim());
        div()
            .flex()
            .gap_3()
            .p_3()
            .border_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgba(0x00000040))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .flex_1()
                    .min_w_0()
                    .child(
                        self.entrada_cor(EixoCor::SaturacaoValor, cx)
                            .h(px(144.))
                            .bg(linear_gradient(
                                90.,
                                linear_color_stop(rgb(0xffffff), 0.),
                                linear_color_stop(hsla(hsv.matiz, 1., 0.5, 1.), 1.),
                            ))
                            .child(div().absolute().inset_0().bg(linear_gradient(
                                180.,
                                linear_color_stop(rgba(0x00000000), 0.),
                                linear_color_stop(rgb(0x000000), 1.),
                            )))
                            .child(
                                div()
                                    .absolute()
                                    .left(gpui::relative(hsv.saturacao))
                                    .top(gpui::relative(1. - hsv.valor))
                                    .mt(px(-6.))
                                    .ml(px(-6.))
                                    .size(px(12.))
                                    .border_2()
                                    .border_color(rgb(0xffffff)),
                            ),
                    )
                    .child(
                        self.entrada_cor(EixoCor::Matiz, cx)
                            .h(px(12.))
                            .child(faixa_matiz())
                            .child(
                                div()
                                    .absolute()
                                    .left(gpui::relative(hsv.matiz))
                                    .top(px(-5.))
                                    .ml(px(-3.))
                                    .h(px(20.))
                                    .w(px(6.))
                                    .border_1()
                                    .border_color(rgb(0x000000))
                                    .bg(rgb(0xffffff)),
                            ),
                    ),
            )
            .child(
                div()
                    .w(px(150.))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(80.))
                            .bg(self.acento().normal())
                            .border_1()
                            .border_color(rgba(0xffffff26)),
                    )
                    .child(
                        div()
                            .border_1()
                            .border_color(rgba(0xffffff1a))
                            .bg(rgba(0x0000004d))
                            .px_3()
                            .py_2()
                            .child(
                                div()
                                    .text_size(px(8.))
                                    .text_color(rgba(0xffffff40))
                                    .font_weight(FontWeight::BLACK)
                                    .child("HEXADECIMAL"),
                            )
                            .child(
                                Input::new(&campos.hex)
                                    .appearance(false)
                                    .font_family("monospace")
                                    .text_color(if valido { rgb(0xffffff) } else { rgb(0xf87171) }),
                            ),
                    ),
            )
    }

    fn entrada_cor(&self, eixo: EixoCor, cx: &mut Context<Self>) -> Stateful<Div> {
        let area = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let area_clique = area.clone();
        let matiz = eixo == EixoCor::Matiz;
        div()
            .id(if matiz { "matiz" } else { "saturacao-valor" })
            .relative()
            .w_full()
            .border_1()
            .border_color(rgba(0xffffff26))
            .focusable()
            .tab_stop(true)
            .focus(|s| s.border_color(rgba(0xffffff99)))
            .cursor(if matiz {
                CursorStyle::ResizeLeftRight
            } else {
                CursorStyle::Crosshair
            })
            .child(
                canvas(move |limites, _, _| area.set(limites), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |tela, evento: &MouseDownEvent, janela, cx| {
                    tela.apontar_cor(eixo, evento.position, area_clique.get(), janela, cx);
                }),
            )
            .on_drag(eixo, |eixo, _, _, cx| cx.new(|_| *eixo))
            .on_drag_move(
                cx.listener(move |tela, evento: &DragMoveEvent<EixoCor>, janela, cx| {
                    if *evento.drag(cx) == eixo {
                        tela.apontar_cor(eixo, evento.event.position, evento.bounds, janela, cx);
                    }
                }),
            )
            .on_key_down(cx.listener(move |tela, evento: &KeyDownEvent, janela, cx| {
                let mut hsv = tela.tela_configuracoes.hsv;
                let maior = evento.keystroke.modifiers.shift;
                let passo = if maior { 0.1 } else { 0.02 };
                let matiz_passo = if maior { 15. / 360. } else { 3. / 360. };
                match (eixo, evento.keystroke.key.as_str()) {
                    (EixoCor::Matiz, "left") => {
                        hsv.matiz = (hsv.matiz - matiz_passo).rem_euclid(1.)
                    }
                    (EixoCor::Matiz, "right") => {
                        hsv.matiz = (hsv.matiz + matiz_passo).rem_euclid(1.)
                    }
                    (EixoCor::SaturacaoValor, "left") => {
                        hsv.saturacao = (hsv.saturacao - passo).max(0.)
                    }
                    (EixoCor::SaturacaoValor, "right") => {
                        hsv.saturacao = (hsv.saturacao + passo).min(1.)
                    }
                    (EixoCor::SaturacaoValor, "down") => hsv.valor = (hsv.valor - passo).max(0.),
                    (EixoCor::SaturacaoValor, "up") => hsv.valor = (hsv.valor + passo).min(1.),
                    _ => return,
                }
                cx.stop_propagation();
                tela.aplicar_hsv(hsv, janela, cx);
            }))
    }

    fn apontar_cor(
        &mut self,
        eixo: EixoCor,
        posicao: Point<Pixels>,
        limites: Bounds<Pixels>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if limites.size.width <= px(0.) || limites.size.height <= px(0.) {
            return;
        }
        let x = ((posicao.x - limites.left()) / limites.size.width).clamp(0., 1.);
        let mut hsv = self.tela_configuracoes.hsv;
        match eixo {
            EixoCor::SaturacaoValor => {
                hsv.saturacao = x;
                hsv.valor = (1. - (posicao.y - limites.top()) / limites.size.height).clamp(0., 1.);
            }
            EixoCor::Matiz => hsv.matiz = x * (359.99 / 360.),
        }
        self.aplicar_hsv(hsv, janela, cx);
    }

    fn aplicar_hsv(&mut self, hsv: Hsv, janela: &mut Window, cx: &mut Context<Self>) {
        self.definir_cor(&hsv.hex(), janela, cx);
        self.tela_configuracoes.hsv = hsv;
        cx.notify();
    }
}

fn amostra(nome: &'static str, selecionada: bool, cor: Div) -> Stateful<Div> {
    div()
        .id(nome)
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap_2()
        .px_2p5()
        .py_2()
        .border_1()
        .border_color(rgba(0xffffff14))
        .bg(rgba(0xffffff08))
        .text_size(px(10.))
        .line_height(px(16.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(0xffffff73))
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .hover(|s| {
            s.border_color(rgba(0xffffff33))
                .text_color(rgba(0xffffffbf))
        })
        .when(selecionada, |s| {
            s.border_color(rgba(0xffffff4d))
                .bg(rgba(0xffffff1a))
                .text_color(rgb(0xffffff))
        })
        .child(
            cor.flex_shrink_0()
                .border_1()
                .border_color(rgba(0xffffff33)),
        )
        .child(div().truncate().child(nome))
}

fn faixa_matiz() -> impl IntoElement {
    const CORES: [u32; 7] = [
        0xef4444, 0xeab308, 0x10b981, 0x06b6d4, 0x3b82f6, 0xa855f7, 0xef4444,
    ];
    canvas(
        |_, _, _| {},
        |area, _, janela, _| {
            let largura = area.size.width / 6.;
            for (indice, cores) in CORES.windows(2).enumerate() {
                let faixa = Bounds::new(
                    point(area.left() + largura * indice as f32, area.top()),
                    size(largura, area.size.height),
                );
                janela.paint_quad(fill(
                    faixa,
                    linear_gradient(
                        90.,
                        linear_color_stop(rgb(cores[0]), 0.),
                        linear_color_stop(rgb(cores[1]), 1.),
                    ),
                ));
            }
        },
    )
    .size_full()
}
