use std::time::{Duration, Instant};

use gpui::{
    div, px, relative, rgba, Animation, AnimationExt, Div, IntoElement, ParentElement, Stateful,
    Styled, Window,
};

use super::{painel, ALTURA_CARTAO};

pub(super) fn esqueletos(colunas: usize, paginando: bool) -> impl IntoElement {
    let linhas = if paginando { 1 } else { 3 };
    let grade = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_4()
        .children((0..linhas).map(|i| {
            div()
                .h(ALTURA_CARTAO)
                .flex_shrink_0()
                .flex()
                .gap_6()
                .children((0..colunas).map(move |j| esqueleto(i * colunas + j)))
        }));
    pulsar(grade)
}

pub(super) fn pulsar(grade: Div) -> impl IntoElement {
    grade.with_animation(
        "explorar-carregando",
        Animation::new(Duration::from_millis(1500)).repeat(),
        |grade, t| grade.opacity(0.82 + 0.18 * (t * std::f32::consts::TAU).cos()),
    )
}

fn esqueleto(indice: usize) -> Div {
    let bloco = || div().bg(rgba(0xffffff12)).rounded_sm();
    let titulo = [0.65, 0.48, 0.76][indice % 3];
    painel()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2()
        .px_4()
        .py_3()
        .child(
            div()
                .flex()
                .gap_4()
                .child(bloco().size(px(56.)).rounded_2xl().flex_shrink_0())
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .py_1()
                        .child(bloco().w(relative(titulo)).h_4())
                        .child(bloco().w(relative(0.38)).h_3())
                        .child(bloco().w(px(72.)).h_4().rounded_full()),
                ),
        )
        .child(
            div()
                .h(px(40.))
                .flex()
                .flex_col()
                .justify_center()
                .gap_2()
                .child(bloco().w_full().h_3())
                .child(bloco().w(relative(1.12 - titulo * 0.7)).h_3()),
        )
        .child(
            div()
                .mt_auto()
                .pt_2()
                .border_t_1()
                .border_color(rgba(0xffffff0d))
                .flex()
                .items_center()
                .justify_between()
                .child(bloco().w(relative(0.36)).h_3())
                .child(bloco().w(px(76.)).h_7()),
        )
}

// Um relógio por lote. A primeira medição de textos e ícones pode bloquear
// o quadro inicial, mas não deve consumir a transição inteira.
#[derive(Default)]
pub(super) struct Entrada(std::cell::Cell<Option<(Instant, Duration)>>);

impl Entrada {
    pub(super) fn quadro(&self) -> Duration {
        self.avancar(Instant::now())
    }

    fn avancar(&self, agora: Instant) -> Duration {
        let tempo = self.0.get().map_or(Duration::ZERO, |(ultimo, tempo)| {
            tempo + agora.duration_since(ultimo).min(Duration::from_millis(32))
        });
        self.0.set(Some((agora, tempo)));
        tempo
    }
}

#[test]
fn primeiro_quadro_lento_nao_pula_a_entrada() {
    let entrada = Entrada::default();
    let agora = Instant::now();
    assert_eq!(entrada.avancar(agora), Duration::ZERO);
    assert_eq!(
        entrada.avancar(agora + Duration::from_secs(1)),
        Duration::from_millis(32)
    );
}

pub(super) fn subir(
    cartao: Stateful<Div>,
    tempo: Duration,
    indice: usize,
    janela: &Window,
) -> Stateful<Div> {
    let t = progresso(tempo, indice);
    if t >= 1. {
        return cartao;
    }
    janela.request_animation_frame();
    cartao.relative().top(px(18. * (1. - t))).opacity(t)
}

fn progresso(tempo: Duration, indice: usize) -> f32 {
    let atraso = Duration::from_millis(24 * indice.min(5) as u64);
    let t = (tempo.saturating_sub(atraso).as_secs_f32() / 0.24).min(1.);
    1. - (1. - t).powi(3)
}

#[test]
fn entrada_escalonada_termina_mesmo_em_listas_longas() {
    let t = Duration::from_millis(80);
    assert!(progresso(t, 0) > progresso(t, 1));
    assert_eq!(progresso(t, 5), 0.);
    assert_eq!(progresso(Duration::from_millis(360), usize::MAX), 1.);
}
