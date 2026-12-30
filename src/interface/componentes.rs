use gpui::prelude::FluentBuilder;
use gpui::Negate;
use gpui::{
    canvas, div, px, rgb, rgba, AppContext, Div, ElementId, FontWeight, InteractiveElement,
    IntoElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled,
};

pub(super) fn icone(nome: &'static str, lado: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), janela, app| {
            let cor = janela.text_style().color;
            let mut matriz = gpui::TransformationMatrix::unit();
            if nome == "carregando" && janela.content_mask().bounds.intersects(&bounds) {
                static INICIO: std::sync::LazyLock<std::time::Instant> =
                    std::sync::LazyLock::new(std::time::Instant::now);
                let angulo = INICIO.elapsed().subsec_nanos() as f32 * std::f32::consts::TAU / 1e9;
                let centro = bounds.center().scale(janela.scale_factor());
                matriz = matriz
                    .translate(centro)
                    .rotate(gpui::radians(angulo))
                    .translate(centro.negate());
                janela.request_animation_frame();
            }
            if let Err(erro) = janela.paint_svg(bounds, nome.into(), matriz, cor, app) {
                eprintln!("Dome Launcher: erro ao desenhar o ícone {nome}: {erro}");
            }
        },
    )
    .size(px(lado))
    .flex_shrink_0()
}

// O fallback do cosmic-text pode manter centenas de fontes em cache ao
// procurar um ponto de código sem caractere atribuído. Só mude a exibição.
pub(super) fn texto_externo(texto: &str) -> std::borrow::Cow<'_, str> {
    use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};
    let sem_caractere =
        |c: char| c > '\u{ff}' && c.general_category() == GeneralCategory::Unassigned;
    if texto.contains(sem_caractere) {
        texto.replace(sem_caractere, "?").into()
    } else {
        texto.into()
    }
}

#[test]
fn mantem_texto_valido_e_evita_busca_por_codigo_nao_atribuido() {
    let valido = "Ação • 世界 🎮 👩‍💻 \u{e000}";
    assert!(matches!(
        texto_externo(valido),
        std::borrow::Cow::Borrowed(_)
    ));
    assert_eq!(texto_externo("A\u{378}B"), "A?B");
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

pub(super) fn botao(
    rotulo: &'static str,
    imagem: &'static str,
    ativo: bool,
    acento: super::cores::Acento,
) -> Stateful<Div> {
    div()
        .id(rotulo)
        .size(px(44.))
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .bg(if ativo {
            acento.selecionado()
        } else {
            rgb(0x171717)
        })
        .border_color(if ativo {
            acento.fundo(115)
        } else {
            rgba(0xffffff1a)
        })
        .text_color(if ativo {
            acento.texto()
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
        .when(
            ativo && matches!(imagem, "configuracoes" | "pessoa"),
            |botao| {
                botao.child(
                    div()
                        .absolute()
                        .left(px(-2.))
                        .top_0()
                        .bottom_0()
                        .w(px(3.))
                        .bg(acento.claro()),
                )
            },
        )
        .tooltip(move |_, app| app.new(|_| Dica(rotulo)).into())
}

pub(super) struct Dica(pub &'static str);

impl gpui::Render for Dica {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        painel()
            .px_2()
            .py_1()
            .font_family("Sora")
            .text_color(rgb(0xeeeeee))
            .text_xs()
            .child(self.0)
    }
}

pub(super) fn acao(
    id: impl Into<ElementId>,
    rotulo: impl Into<gpui::SharedString>,
    imagem: impl Into<Option<&'static str>>,
) -> Stateful<Div> {
    base_acao(id, rotulo, imagem).hover(|estilo| estilo.bg(rgb(0x2b2b2b)).text_color(rgb(0xffffff)))
}

pub(super) fn base_acao(
    id: impl Into<ElementId>,
    rotulo: impl Into<gpui::SharedString>,
    imagem: impl Into<Option<&'static str>>,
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
        .children(imagem.into().map(|imagem| icone(imagem, 14.)))
        .child(rotulo.into())
}
