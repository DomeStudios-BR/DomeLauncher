use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    div, img, px, rgb, Context, InteractiveElement, IntoElement, MouseButton, ObjectFit,
    ParentElement, Pixels, Point, Render, RenderImage, Styled, StyledImage, Window,
};
use gpui_component::PixelsExt;
use image::RgbaImage;

use super::super::componentes::icone;
use crate::skin::{
    modelo::{self, Camera},
    textura, Variante,
};

#[derive(Clone)]
struct Texturas {
    skin: Arc<RgbaImage>,
    capa: Option<Arc<RgbaImage>>,
    variante: Variante,
}

pub(super) struct Previa {
    texturas: Option<Texturas>,
    enquadramento: (u32, u32),
    camera: Camera,
    arrasto: Option<(Point<Pixels>, bool)>,
    inicio: Instant,
    interacao: Option<Instant>,
    quadro: Option<Arc<RenderImage>>,
    geracao: u64,
    desenhando: bool,
    seguro: bool,
}

impl Previa {
    pub fn nova(enquadramento: (u32, u32), cx: &mut Context<Self>) -> Self {
        cx.on_release(|tela: &mut Self, cx| {
            if let Some(imagem) = tela.quadro.take() {
                cx.drop_image(imagem, None);
            }
        })
        .detach();
        Self {
            texturas: None,
            enquadramento,
            camera: Camera::default(),
            arrasto: None,
            inicio: Instant::now(),
            interacao: None,
            quadro: None,
            geracao: 0,
            desenhando: false,
            seguro: false,
        }
    }

    pub fn definir(
        &mut self,
        skin: Option<Arc<RgbaImage>>,
        capa: Option<Arc<RgbaImage>>,
        variante: Variante,
        cx: &mut Context<Self>,
    ) {
        self.geracao += 1;
        self.texturas = skin.map(|skin| Texturas {
            skin,
            capa,
            variante,
        });
        if let Some(imagem) = self.quadro.take() {
            cx.drop_image(imagem, None);
        }
        cx.notify();
    }

    fn agendar_quadro(&mut self, janela: &Window, cx: &mut Context<Self>) {
        let Some(texturas) = self.texturas.clone() else {
            return;
        };
        if self.desenhando || (self.seguro && self.quadro.is_some()) {
            return;
        }
        self.desenhando = true;
        let geracao = self.geracao;
        let camera = self.camera;
        let enquadramento = self.enquadramento;
        let interacao = self
            .interacao
            .map(|inicio| inicio.elapsed().as_secs_f32())
            .filter(|tempo| *tempo < modelo::duracao_interacao(texturas.variante));
        let tempo = interacao.unwrap_or_else(|| self.inicio.elapsed().as_secs_f32());
        let seguro = self.seguro;
        let executor = cx.background_executor().clone();
        let inicio = Instant::now();
        let tarefa = executor.spawn(async move {
            if !seguro {
                if let Ok(imagem) = modelo::renderizar(
                    texturas.variante,
                    &texturas.skin,
                    texturas.capa.as_deref(),
                    camera,
                    enquadramento,
                    tempo,
                    interacao.is_some(),
                ) {
                    return (textura::para_gpui(imagem), false);
                }
            }
            (
                textura::miniatura_skin(&texturas.skin, texturas.variante),
                true,
            )
        });
        cx.spawn_in(janela, async move |tela, cx| {
            let (imagem, seguro) = tarefa.await;
            executor
                .timer(Duration::from_millis(33).saturating_sub(inicio.elapsed()))
                .await;
            let _ = cx.update(|janela, cx| {
                tela.update(cx, |tela, cx| {
                    tela.desenhando = false;
                    if tela.geracao == geracao {
                        tela.seguro = seguro;
                        if let Some(anterior) = tela.quadro.replace(imagem) {
                            cx.drop_image(anterior, Some(janela));
                        }
                    }
                    cx.notify();
                })
            });
        })
        .detach();
    }
}

impl Render for Previa {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.agendar_quadro(janela, cx);
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_grab()
            .children(self.quadro.as_ref().map(|quadro| {
                img(quadro.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain)
            }))
            .children((self.quadro.is_none() && self.texturas.is_some()).then(|| {
                div()
                    .text_color(rgb(0x34d399))
                    .child(icone("carregando", 26.))
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|tela, evento: &gpui::MouseDownEvent, _, _| {
                    tela.arrasto = Some((evento.position, false));
                }),
            )
            .on_mouse_move(cx.listener(|tela, evento: &gpui::MouseMoveEvent, _, cx| {
                let Some((posicao, moveu)) = &mut tela.arrasto else {
                    return;
                };
                if evento.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let delta = evento.position - *posicao;
                *posicao = evento.position;
                *moveu |= delta.x.abs() >= px(1.) || delta.y.abs() >= px(1.);
                tela.camera.giro -= delta.x.as_f32() * 0.012;
                tela.camera.altura =
                    (tela.camera.altura + delta.y.as_f32() * 0.012).clamp(-1.50, 1.50);
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|tela, _, _, cx| {
                    if matches!(tela.arrasto.take(), Some((_, false))) {
                        tela.interacao = Some(Instant::now());
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|tela, _, _, _| {
                    tela.arrasto = None;
                }),
            )
            .on_scroll_wheel(cx.listener(|tela, evento: &gpui::ScrollWheelEvent, _, cx| {
                let delta = evento.delta.pixel_delta(px(24.)).y.as_f32();
                tela.camera.distancia =
                    (tela.camera.distancia * (-delta * 0.003).exp()).clamp(2., 8.);
                cx.stop_propagation();
                cx.notify();
            }))
    }
}
