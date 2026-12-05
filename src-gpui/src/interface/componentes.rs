use gpui::prelude::FluentBuilder;
use gpui::{
    canvas, div, px, rgb, rgba, AppContext, Div, ElementId, FontWeight, InteractiveElement,
    IntoElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled,
};

pub(super) fn icone(nome: &'static str, lado: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), janela, app| {
            let cor = janela.text_style().color;
            if let Err(erro) = janela.paint_svg(bounds, nome.into(), Default::default(), cor, app) {
                eprintln!("Dome Launcher: erro ao desenhar o ícone {nome}: {erro}");
            }
        },
    )
    .size(px(lado))
    .flex_shrink_0()
}

pub(super) fn texto_minecraft(texto: impl Into<SharedString>, tamanho: f32) -> Div {
    div()
        .font_family("Minecraft Ten")
        .text_size(px(tamanho))
        .child(texto.into())
}

pub(super) fn painel() -> Div {
    div()
        .border_1()
        .border_color(rgba(0xffffff1a))
        .bg(rgb(0x1e1e1e))
}

pub(super) fn botao(rotulo: &'static str, imagem: &'static str, ativo: bool) -> Stateful<Div> {
    div()
        .id(rotulo)
        .size(px(44.))
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .bg(if ativo { rgb(0x10241d) } else { rgb(0x171717) })
        .border_color(if ativo {
            rgba(0x34d39973)
        } else {
            rgba(0xffffff1a)
        })
        .text_color(if ativo {
            rgb(0x6ee7b7)
        } else {
            rgba(0xffffffa6)
        })
        .cursor_pointer()
        .hover(|estilo| {
            estilo
                .border_color(rgba(0xffffff40))
                .text_color(rgb(0xffffff))
        })
        .child(icone(imagem, 19.))
        .when(ativo, |botao| {
            botao.child(
                div()
                    .absolute()
                    .left(px(-2.))
                    .top_0()
                    .bottom_0()
                    .w(px(3.))
                    .bg(rgb(0x34d399)),
            )
        })
        .tooltip(move |_, app| app.new(|_| Dica(rotulo)).into())
}

pub(super) struct Dica(pub &'static str);

impl gpui::Render for Dica {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        painel().px_2().py_1().text_xs().child(self.0)
    }
}

pub(super) fn acao(
    id: impl Into<ElementId>,
    rotulo: &'static str,
    imagem: &'static str,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_2()
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .flex_shrink_0()
        .border_1()
        .border_color(rgba(0xffffff26))
        .bg(rgb(0x232323))
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(0xffffffb3))
        .cursor_pointer()
        .hover(|estilo| estilo.bg(rgb(0x2b2b2b)).text_color(rgb(0xffffff)))
        .child(icone(imagem, 14.))
        .child(rotulo)
}
