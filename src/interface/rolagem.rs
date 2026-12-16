use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    px, Along, App, Axis, Div, ElementId, Entity, InteractiveElement, IntoElement, Pixels,
    RenderOnce, ScrollHandle, StatefulInteractiveElement, Styled, WeakEntity, Window,
};

mod indicador;
type AoAproximarDoFim = Rc<dyn Fn(&mut App)>;

const DURACAO: Duration = Duration::from_millis(180);
// O touchpad já envia deslocamentos contínuos. Interpole só entre amostras próximas.
const DURACAO_PRECISA: Duration = Duration::from_millis(48);

#[derive(Default)]
struct Estado {
    posicao: ScrollHandle,
    arraste: Option<(Pixels, Pixels)>,
    foco: Option<gpui::FocusHandle>,
    animacao: Option<Animacao>,
    quadro_agendado: bool,
    marca_fim: Option<usize>,
}

struct Animacao {
    inicio: Instant,
    duracao: Duration,
    origem: Pixels,
    destino: Pixels,
    eixo: Axis,
}

impl Animacao {
    fn valor(&self, agora: Instant, limite: Pixels) -> Pixels {
        let tempo =
            (agora.duration_since(self.inicio).as_secs_f32() / self.duracao.as_secs_f32()).min(1.);
        let destino = self.destino.clamp(limite, px(0.));
        let fracao = 1. - (1. - tempo).powi(3);
        (self.origem + (destino - self.origem) * fracao).clamp(limite, px(0.))
    }

    fn destino_seguinte(&self, origem: Pixels, deslocamento: Pixels, limite: Pixels) -> Pixels {
        let pendente = self.destino.clamp(limite, px(0.)) - origem;
        let base = if (pendente > px(0.)) == (deslocamento > px(0.)) {
            origem + pendente
        } else {
            origem
        };
        (base + deslocamento).clamp(limite, px(0.))
    }
}

#[derive(IntoElement)]
pub(super) struct Area {
    id: ElementId,
    conteudo: Div,
    eixo: Axis,
    marca_fim: Option<usize>,
    posicao: Option<ScrollHandle>,
    destino: Option<Pixels>,
    ao_aproximar_do_fim: Option<AoAproximarDoFim>,
    indicador: Option<gpui::Rgba>,
}

pub(super) fn suave(id: impl Into<ElementId>, conteudo: Div) -> Area {
    Area {
        id: id.into(),
        conteudo,
        eixo: Axis::Vertical,
        marca_fim: None,
        posicao: None,
        destino: None,
        ao_aproximar_do_fim: None,
        indicador: None,
    }
}

pub(super) fn suave_horizontal(id: impl Into<ElementId>, conteudo: Div) -> Area {
    Area {
        eixo: Axis::Horizontal,
        ..suave(id, conteudo)
    }
}

impl Area {
    pub(super) fn com_indicador(mut self, cor: gpui::Rgba) -> Self {
        self.indicador = Some(cor);
        self
    }

    pub(super) fn rolar_ate(mut self, destino: Option<Pixels>) -> Self {
        self.destino = destino;
        self
    }

    pub(super) fn preservar_posicao(mut self, posicao: ScrollHandle) -> Self {
        self.posicao = Some(posicao);
        self
    }

    pub(super) fn ao_aproximar_do_fim(mut self, executar: impl Fn(&mut App) + 'static) -> Self {
        self.ao_aproximar_do_fim = Some(Rc::new(executar));
        self
    }

    pub(super) fn acompanhar_fim(mut self, marca: usize) -> Self {
        self.marca_fim = Some(marca);
        self
    }
}

impl RenderOnce for Area {
    fn render(self, janela: &mut Window, app: &mut App) -> impl IntoElement {
        let estado = janela.with_element_namespace("rolagem-suave", |janela| {
            janela.use_keyed_state(self.id.clone(), app, |_, cx| Estado {
                foco: self.indicador.map(|_| cx.focus_handle()),
                posicao: self.posicao.unwrap_or_default(),
                ..Estado::default()
            })
        });
        if self.marca_fim.is_some() && estado.read(app).marca_fim != self.marca_fim {
            estado.update(app, |estado, _| {
                estado.marca_fim = self.marca_fim;
                estado.animacao = None;
                estado.posicao.scroll_to_bottom();
            });
        }
        let posicao = estado.read(app).posicao.clone();
        let eixo = self.eixo;
        if let Some(destino) = self.destino {
            estado.update(app, |estado, cx| {
                estado.animacao = Some(Animacao {
                    inicio: Instant::now(),
                    duracao: DURACAO,
                    origem: posicao.offset().along(eixo),
                    destino,
                    eixo,
                });
                if !estado.quadro_agendado {
                    estado.quadro_agendado = true;
                    proximo_quadro(cx.entity(), janela);
                }
            });
        }
        let limite_fim = if self.indicador.is_some() {
            px(240.)
        } else {
            px(400.)
        };
        let ao_fim = self.ao_aproximar_do_fim;
        let mover: Movimento = {
            let estado = estado.clone();
            Rc::new(move |deslocamento, preciso, janela, app| {
                if deslocamento == px(0.) {
                    return;
                }

                let mudou = estado.update(app, |estado, cx| {
                    let posicao = estado.posicao.offset();
                    let agora = Instant::now();
                    let limite = -estado.posicao.max_offset().along(eixo);
                    // Amostras que chegam antes do próximo quadro também avançam o movimento.
                    let atual = posicao.along(eixo);
                    let origem = estado
                        .animacao
                        .as_ref()
                        .map_or(atual, |a| a.valor(agora, limite));
                    if origem != atual {
                        estado
                            .posicao
                            .set_offset(posicao.apply_along(eixo, |_| origem));
                        cx.notify();
                    }
                    let destino = estado.animacao.as_ref().map_or_else(
                        || (origem + deslocamento).clamp(limite, px(0.)),
                        |a| a.destino_seguinte(origem, deslocamento, limite),
                    );
                    if destino == origem {
                        return estado.animacao.take().is_some();
                    }
                    if estado
                        .animacao
                        .as_ref()
                        .is_some_and(|a| a.destino == destino)
                    {
                        return true;
                    }
                    let agendar = !estado.quadro_agendado;
                    estado.animacao = Some(Animacao {
                        inicio: agora,
                        duracao: if preciso { DURACAO_PRECISA } else { DURACAO },
                        origem,
                        destino,
                        eixo,
                    });
                    if agendar {
                        estado.quadro_agendado = true;
                        proximo_quadro(cx.entity(), janela);
                    }
                    cx.notify();
                    true
                });
                if deslocamento < px(0.) {
                    if let Some(executar) = &ao_fim {
                        let estado = estado.read(app);
                        let destino = estado
                            .animacao
                            .as_ref()
                            .map_or_else(|| estado.posicao.offset().y, |a| a.destino);
                        if estado.posicao.max_offset().height + destino <= limite_fim {
                            executar(app);
                        }
                    }
                }
                if mudou {
                    app.stop_propagation();
                }
            })
        };
        let roda = mover.clone();
        let lista = self
            .conteudo
            .id(self.id)
            .overflow_hidden()
            .track_scroll(&posicao)
            .on_scroll_wheel(move |evento, janela, app| {
                let delta = evento.delta.pixel_delta(janela.line_height());
                let parcela = delta.along(eixo);
                let deslocamento = if parcela == px(0.) {
                    delta.along(eixo.invert())
                } else {
                    parcela
                };
                roda(deslocamento, evento.delta.precise(), janela, app);
            });
        if let Some(cor) = self.indicador {
            indicador::envolver(lista, estado, mover, cor, app).into_any_element()
        } else {
            lista.into_any_element()
        }
    }
}

type Movimento = Rc<dyn Fn(Pixels, bool, &mut Window, &mut App)>;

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
        let limite = -estado.posicao.max_offset().along(animacao.eixo);
        let agora = Instant::now();
        let valor = animacao.valor(agora, limite);
        estado.posicao.set_offset(
            estado
                .posicao
                .offset()
                .apply_along(animacao.eixo, |_| valor),
        );
        if agora.duration_since(animacao.inicio) < animacao.duracao {
            estado.quadro_agendado = true;
            proximo_quadro(cx.entity(), janela);
        } else {
            estado.animacao = None;
        }
        cx.notify();
    });
}

#[cfg(test)]
mod testes {
    use super::*;

    fn movimento(duracao: Duration) -> Animacao {
        Animacao {
            inicio: Instant::now(),
            duracao,
            origem: px(0.),
            destino: px(-120.),
            eixo: Axis::Vertical,
        }
    }

    #[test]
    fn roda_e_touchpad_interpolam_e_param_no_destino() {
        for duracao in [DURACAO, DURACAO_PRECISA] {
            let a = movimento(duracao);
            let limite = px(-500.);
            assert_eq!(a.valor(a.inicio, limite), px(0.));
            let meio = a.valor(a.inicio + duracao / 2, limite);
            assert!(meio < px(0.) && meio > a.destino);
            assert_eq!(a.valor(a.inicio + duracao, limite), a.destino);
            assert_eq!(a.valor(a.inicio + duracao, px(-60.)), px(-60.));
        }
    }

    #[test]
    fn acumula_amostras_e_inverte_sem_arrastar_o_destino_anterior() {
        let a = movimento(DURACAO_PRECISA);
        let origem = a.valor(a.inicio + Duration::from_millis(8), px(-500.));
        assert_eq!(a.destino_seguinte(origem, px(-10.), px(-500.)), px(-130.));
        assert_eq!(
            a.destino_seguinte(origem, px(10.), px(-500.)),
            origem + px(10.)
        );
        assert_eq!(a.destino_seguinte(origem, px(-500.), px(-200.)), px(-200.));
        assert_eq!(a.destino_seguinte(origem, px(500.), px(-200.)), px(0.));
    }
}
