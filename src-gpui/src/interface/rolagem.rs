use std::time::{Duration, Instant};

use gpui::{
    px, App, Div, ElementId, Entity, InteractiveElement, IntoElement, Pixels, RenderOnce,
    ScrollHandle, StatefulInteractiveElement, Styled, WeakEntity, Window,
};

const DURACAO: Duration = Duration::from_millis(180);

#[derive(Default)]
struct Estado {
    posicao: ScrollHandle,
    animacao: Option<Animacao>,
    quadro_agendado: bool,
}

struct Animacao {
    inicio: Instant,
    origem: Pixels,
    destino: Pixels,
}

#[derive(IntoElement)]
pub(super) struct Area {
    id: ElementId,
    conteudo: Div,
}

pub(super) fn suave(id: impl Into<ElementId>, conteudo: Div) -> Area {
    Area {
        id: id.into(),
        conteudo,
    }
}

impl RenderOnce for Area {
    fn render(self, janela: &mut Window, app: &mut App) -> impl IntoElement {
        let estado = janela.with_element_namespace("rolagem-suave", |janela| {
            janela.use_keyed_state(self.id.clone(), app, |_, _| Estado::default())
        });
        let posicao = estado.read(app).posicao.clone();
        self.conteudo
            .id(self.id)
            .overflow_hidden()
            .track_scroll(&posicao)
            .on_scroll_wheel(move |evento, janela, app| {
                let delta = evento.delta.pixel_delta(janela.line_height());
                let deslocamento = if delta.y == px(0.) { delta.x } else { delta.y };
                if deslocamento == px(0.) {
                    return;
                }

                let mudou = estado.update(app, |estado, cx| {
                    let mut posicao = estado.posicao.offset();
                    let limite = -estado.posicao.max_offset().height;
                    if evento.delta.precise() {
                        let novo = (posicao.y + deslocamento).clamp(limite, px(0.));
                        estado.animacao = None;
                        if novo == posicao.y {
                            return false;
                        }
                        posicao.y = novo;
                        estado.posicao.set_offset(posicao);
                        cx.notify();
                        return true;
                    }

                    let base = estado.animacao.as_ref().map_or(posicao.y, |animacao| {
                        let pendente = animacao.destino - posicao.y;
                        if (pendente > px(0.)) == (deslocamento > px(0.)) {
                            animacao.destino
                        } else {
                            posicao.y
                        }
                    });
                    let destino = (base + deslocamento).clamp(limite, px(0.));
                    if destino == posicao.y {
                        return estado.animacao.take().is_some();
                    }
                    let agendar = !estado.quadro_agendado;
                    estado.animacao = Some(Animacao {
                        inicio: Instant::now(),
                        origem: posicao.y,
                        destino,
                    });
                    if agendar {
                        estado.quadro_agendado = true;
                        proximo_quadro(cx.entity(), janela);
                    }
                    cx.notify();
                    true
                });
                if mudou {
                    app.stop_propagation();
                }
            })
    }
}

fn proximo_quadro(estado: Entity<Estado>, janela: &Window) {
    let estado = estado.downgrade();
    janela.on_next_frame(move |janela, app| animar(estado, janela, app));
}

fn animar(estado: WeakEntity<Estado>, janela: &Window, app: &mut App) {
    let _ = estado.update(app, |estado, cx| {
        estado.quadro_agendado = false;
        let Some(animacao) = &estado.animacao else {
            return;
        };
        let limite = -estado.posicao.max_offset().height;
        let destino = animacao.destino.clamp(limite, px(0.));
        let tempo = (animacao.inicio.elapsed().as_secs_f32() / DURACAO.as_secs_f32()).min(1.);
        let fracao = 1. - (1. - tempo).powi(3);
        let mut posicao = estado.posicao.offset();
        posicao.y = (animacao.origem + (destino - animacao.origem) * fracao).clamp(limite, px(0.));
        estado.posicao.set_offset(posicao);
        if tempo < 1. {
            estado.quadro_agendado = true;
            proximo_quadro(cx.entity(), janela);
        } else {
            estado.animacao = None;
        }
        cx.notify();
    });
}
