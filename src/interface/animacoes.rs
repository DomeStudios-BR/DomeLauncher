use std::time::{Duration, Instant};

use gpui::{
    div, point, px, Animation, AnimationExt, AnyElement, App, Bounds, Element, ElementId,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, Point,
    Styled, Window,
};

use super::{criar_instancia::Criacao, Artigo, Launcher, Pagina};

fn desacelerar(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

// O GPUI inicia o relógio no layout. Separe o primeiro quadro para que
// carregar fontes e montar a tela não consuma toda a transição.
fn entrada(ms: u64) -> Vec<Animation> {
    let primeiro = 16.min(ms / 2);
    let corte = primeiro as f32 / ms.max(1) as f32;
    vec![
        Animation::new(Duration::from_millis(primeiro))
            .with_easing(move |t| desacelerar(t * corte)),
        Animation::new(Duration::from_millis(ms - primeiro))
            .with_easing(move |t| desacelerar(corte + t * (1. - corte))),
    ]
}

pub(super) fn camada(
    id: impl Into<ElementId>,
    conteudo: impl IntoElement,
    x: f32,
    y: f32,
) -> impl IntoElement {
    camada_com_duracao(id, conteudo, x, y, 200)
}

pub(super) fn camada_com_duracao(
    id: impl Into<ElementId>,
    conteudo: impl IntoElement,
    x: f32,
    y: f32,
    ms: u64,
) -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .child(conteudo)
        .with_animations(id, entrada(ms), move |d, _, t| {
            let dx = px(x * (1. - t));
            let dy = px(y * (1. - t));
            d.opacity(t).left(dx).right(-dx).top(dy).bottom(-dy)
        })
}

pub(super) fn pagina(pagina: &Pagina, corpo: AnyElement) -> AnyElement {
    let id = match pagina {
        Pagina::BuscaInstancia(_) => "busca-instancia",
        Pagina::VersaoModpack(_) => "versao-modpack",
        _ => pagina.titulo(),
    };
    let (x, y) = if matches!(pagina, Pagina::Perfil(_)) {
        (0., 10.)
    } else {
        (10., 0.)
    };
    camada(id, corpo, x, y).into_any_element()
}

pub(super) fn aba(id: impl Into<ElementId>, painel: gpui::Div) -> impl IntoElement {
    painel.with_animations(id, entrada(170), |d, _, t| {
        d.relative().left(px(10. * (1. - t))).opacity(t)
    })
}

pub(super) fn abertura_social(aberto: bool, janela: &mut Window, cx: &mut App) -> f32 {
    let alvo = if aberto { 1. } else { 0. };
    let estado = janela.use_keyed_state("abertura-social", cx, |_, _| Valor::novo(alvo));
    estado.update(cx, |v, _| v.atualizar(alvo, 0.2, janela))
}

pub(super) enum Fechando {
    Noticia(Box<Artigo>),
    Criar(Box<Criacao>),
}

#[derive(Default)]
pub(super) struct Dialogo {
    inicio: Option<Instant>,
    pub(super) saida: Option<Fechando>,
    nivel: f32,
    primeiro_quadro: bool,
}

impl Dialogo {
    pub(super) fn abrir(&mut self) {
        *self = Self::default();
    }

    fn fechar(&mut self, saida: Fechando) {
        self.saida = Some(saida);
        self.inicio = None;
    }

    fn tempo(&mut self, agora: Instant) -> f32 {
        let Some(inicio) = self.inicio else {
            self.inicio = Some(agora);
            self.primeiro_quadro = self.saida.is_none();
            return 0.;
        };
        let mut decorrido = agora.duration_since(inicio);
        if self.primeiro_quadro {
            self.primeiro_quadro = false;
            decorrido = decorrido.min(Duration::from_millis(16));
            self.inicio = Some(agora - decorrido);
        }
        decorrido.as_secs_f32()
    }

    pub(super) fn quadro(&mut self, janela: &Window) -> f32 {
        let segundos = self.tempo(Instant::now());
        if self.saida.is_some() {
            let t = (segundos / 0.15).min(1.);
            if t >= 1. {
                *self = Self::default();
                return 0.;
            }
            janela.request_animation_frame();
            self.nivel * (1. - t * t)
        } else {
            let t = (segundos / 0.22).min(1.);
            if t < 1. {
                janela.request_animation_frame();
            }
            self.nivel = desacelerar(t);
            self.nivel
        }
    }
}

impl Launcher {
    pub(super) fn fechar_dialogo(&mut self) {
        if let Some(artigo) = self.artigo.take() {
            self.dialogo.fechar(Fechando::Noticia(Box::new(artigo)));
        } else if let Some(criacao) = self.criacao.take() {
            self.dialogo.fechar(Fechando::Criar(Box::new(criacao)));
        }
    }
}

// Guarde coordenadas de layout sem o deslocamento da rolagem, para que os
// cartões acompanhem a roda imediatamente e só animem mudanças de posição.
pub(super) struct Movimento {
    id: ElementId,
    elemento: AnyElement,
    mola: bool,
}

pub(super) fn reposicionar(id: impl Into<ElementId>, elemento: impl IntoElement) -> Movimento {
    Movimento {
        id: id.into(),
        elemento: elemento.into_any_element(),
        mola: false,
    }
}

impl Movimento {
    pub(super) fn com_mola(mut self) -> Self {
        self.mola = true;
        self
    }
}

struct Trajeto {
    origem: Point<Pixels>,
    alvo: Point<Pixels>,
    inicio: Instant,
}

impl Trajeto {
    fn posicao(&self, agora: Instant, mola: bool) -> Point<Pixels> {
        let t = agora.duration_since(self.inicio).as_secs_f32();
        let restante = if mola && t < 0.4 {
            // Resposta da mola original, rigidez 500, amortecimento 30 e massa 1.
            let w = 275_f32.sqrt();
            (-15. * t).exp() * ((w * t).cos() + 15. / w * (w * t).sin())
        } else if !mola && t < 0.18 {
            1. - desacelerar(t / 0.18)
        } else {
            0.
        };
        self.alvo + (self.origem - self.alvo) * restante
    }

    fn mover(&mut self, alvo: Point<Pixels>, agora: Instant, mola: bool) -> Point<Pixels> {
        let atual = self.posicao(agora, mola);
        if self.alvo != alvo {
            self.origem = atual;
            self.alvo = alvo;
            self.inicio = agora;
        }
        atual - alvo
    }
}

impl IntoElement for Movimento {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for Movimento {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        janela: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.elemento.request_layout(janela, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        limites: Bounds<Pixels>,
        _: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) {
        let alvo = limites.origin - janela.element_offset();
        let agora = Instant::now();
        let delta = janela.with_element_state(id.unwrap(), |anterior: Option<Trajeto>, _| {
            let mut trajeto = anterior.unwrap_or(Trajeto {
                origem: alvo,
                alvo,
                inicio: agora,
            });
            (trajeto.mover(alvo, agora, self.mola), trajeto)
        });
        if delta != point(px(0.), px(0.)) {
            janela.request_animation_frame();
        }
        janela.with_element_offset(delta, |janela| {
            self.elemento.prepaint(janela, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) {
        self.elemento.paint(janela, cx);
    }
}

// A seleção lógica muda imediatamente. Guarde apenas o id necessário para
// desenhar a barra enquanto ela desce, mesmo se a seleção mudar no meio.
pub(super) struct BarraInstancia {
    pub(super) id: Option<String>,
    pub(super) nivel: f32,
    movimento: Valor,
}

impl Default for BarraInstancia {
    fn default() -> Self {
        Self {
            id: None,
            nivel: 0.,
            movimento: Valor::novo(0.),
        }
    }
}

impl BarraInstancia {
    pub(super) fn saindo(&self) -> bool {
        self.movimento.alvo == 0.
    }

    pub(super) fn atualizar(&mut self, alvo: Option<&str>, janela: &Window) {
        if let Some(id) = alvo {
            if self.id.as_deref() != Some(id) {
                self.id = Some(id.to_owned());
            }
        } else if self.id.is_none() {
            return;
        }
        let destino = if alvo.is_some() { 1. } else { 0. };
        let duracao = if self.saindo() { 0.18 } else { 0.2 };
        self.nivel = self.movimento.atualizar(destino, duracao, janela);
        if alvo.is_none() && self.nivel == 0. {
            self.id = None;
        }
    }
}

struct Valor {
    origem: f32,
    alvo: f32,
    inicio: Instant,
}

impl Valor {
    fn novo(alvo: f32) -> Self {
        Self {
            origem: alvo,
            alvo,
            inicio: Instant::now(),
        }
    }

    fn atualizar(&mut self, alvo: f32, duracao: f32, janela: &Window) -> f32 {
        let t = (self.inicio.elapsed().as_secs_f32() / duracao).min(1.);
        let valor = if t >= 1. {
            self.alvo
        } else {
            self.origem + (self.alvo - self.origem) * desacelerar(t)
        };
        if self.alvo != alvo {
            self.origem = valor;
            self.alvo = alvo;
            self.inicio = Instant::now();
        }
        if valor != alvo {
            janela.request_animation_frame();
        }
        valor
    }
}

#[derive(IntoElement)]
pub(super) struct Progresso {
    pub(super) id: ElementId,
    pub(super) fracao: f32,
    pub(super) cor: gpui::Rgba,
    pub(super) duracao: f32,
}

impl gpui::RenderOnce for Progresso {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let estado = janela.use_keyed_state(self.id, cx, |_, _| Valor::novo(0.));
        let fracao = estado.update(cx, |v, _| {
            v.atualizar(self.fracao.clamp(0., 1.), self.duracao, janela)
        });
        div().h_full().w(gpui::relative(fracao)).bg(self.cor)
    }
}

#[derive(IntoElement)]
pub(super) struct Grupo {
    pub(super) id: ElementId,
    pub(super) aberto: bool,
    pub(super) conteudo: gpui::Div,
}

impl gpui::RenderOnce for Grupo {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let alvo = if self.aberto { 1. } else { 0. };
        let estado = janela.use_keyed_state(self.id, cx, |_, _| (Valor::novo(alvo), px(0.)));
        let (nivel, altura) = estado.update(cx, |(v, altura), _| {
            (v.atualizar(alvo, 0.15, janela), *altura)
        });
        if !self.aberto && nivel == 0. {
            return div().h_0();
        }
        let mut area = div().flex().flex_col().min_h_0().flex_shrink_0();
        if nivel < 1. {
            area = area.overflow_hidden().opacity(nivel).h(altura * nivel);
        }
        area.child(self.conteudo.flex_shrink_0())
            .on_children_prepainted(move |filhos, _, cx| {
                if let Some(filho) = filhos.first() {
                    if estado.read(cx).1 != filho.size.height {
                        estado.update(cx, |(_, altura), _| *altura = filho.size.height);
                    }
                }
            })
    }
}
pub(super) fn painel(
    id: &'static str,
    conteudo: gpui::Div,
    largura: Pixels,
    reducao: f32,
    y: f32,
) -> impl IntoElement {
    conteudo.with_animations(id, entrada(200), move |d, _, t| {
        d.relative()
            .top(px(y * (1. - t)))
            .max_w(largura * (1. - reducao * (1. - t)))
    })
}

#[derive(IntoElement)]
pub(super) struct Destaque {
    pub(super) indice: usize,
    pub(super) cartao: gpui::Stateful<gpui::Div>,
    pub(super) imagem: Option<std::sync::Arc<gpui::RenderImage>>,
    pub(super) texto: gpui::Div,
}

impl gpui::RenderOnce for Destaque {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui::{
            img, linear_color_stop, linear_gradient, relative, rgb, rgba, ObjectFit,
            StatefulInteractiveElement, StyledImage,
        };
        let estado = janela.use_keyed_state(("destaque-noticia", self.indice), cx, |_, _| {
            (false, Valor::novo(0.))
        });
        let t = estado.update(cx, |(ativo, valor), _| {
            valor.atualizar(if *ativo { 1. } else { 0. }, 0.3, janela)
        });
        self.cartao
            .on_hover(move |ativo, _, cx| {
                estado.update(cx, |(anterior, _), cx| {
                    *anterior = *ativo;
                    cx.notify();
                })
            })
            .children(self.imagem.map(|imagem| {
                img(imagem)
                    .opacity(0.45 + 0.1 * t)
                    .absolute()
                    .top(relative(-0.015 * t))
                    .left(relative(-0.015 * t))
                    .size(relative(1. + 0.03 * t))
                    .object_fit(ObjectFit::Cover)
            }))
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.,
                linear_color_stop(rgba(0x0000001a), 0.),
                linear_color_stop(rgb(0x0b0b0b), 1.),
            )))
            .child(self.texto)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn entrada_preserva_a_curva_apos_um_primeiro_quadro_lento() {
        let etapas = entrada(200);
        let limite = (etapas[0].easing)(1.);
        assert!(limite > 0. && limite < 0.5);
        assert_eq!(limite, (etapas[1].easing)(0.));
        assert_eq!((etapas[1].easing)(1.), 1.);
        let mut dialogo = Dialogo::default();
        let inicio = Instant::now();
        assert_eq!(dialogo.tempo(inicio), 0.);
        assert_eq!(dialogo.tempo(inicio + Duration::from_millis(300)), 0.016);
        assert!(dialogo.tempo(inicio + Duration::from_millis(510)) >= 0.22);
    }

    #[test]
    fn mudanca_de_alvo_preserva_a_posicao_visivel() {
        for mola in [false, true] {
            let inicio = Instant::now();
            let origem = point(px(0.), px(20.));
            let alvo = point(px(100.), px(75.));
            let mut trajeto = Trajeto {
                origem,
                alvo,
                inicio,
            };
            assert_eq!(trajeto.posicao(inicio, mola), origem);
            let meio = inicio + Duration::from_millis(70);
            let visivel = trajeto.posicao(meio, mola);
            assert!(visivel.x > origem.x && visivel.x < alvo.x);
            let delta = trajeto.mover(origem, meio, mola);
            assert_eq!(origem + delta, visivel);
            assert_eq!(
                trajeto.posicao(inicio + Duration::from_secs(1), mola),
                origem
            );
        }
    }
}
