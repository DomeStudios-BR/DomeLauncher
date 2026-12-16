use super::*;
use gpui::prelude::FluentBuilder;
use gpui::{canvas, div, rgba, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement, Rgba};

#[derive(Clone, Copy, PartialEq, Debug)]
struct Indicador {
    topo: Pixels,
    altura: Pixels,
    percurso: Pixels,
    limite: Pixels,
}

impl Indicador {
    fn medir(visivel: Pixels, limite: Pixels, offset: Pixels) -> Option<Self> {
        let trilho = visivel - px(16.);
        if limite <= px(0.) || trilho <= px(0.) {
            return None;
        }
        let altura = (trilho * (visivel / (visivel + limite))).clamp(px(36.).min(trilho), trilho);
        let percurso = trilho - altura;
        let topo = percurso * ((-offset / limite).clamp(0., 1.));
        Some(Self {
            topo,
            altura,
            percurso,
            limite,
        })
    }

    fn atual(posicao: &ScrollHandle) -> Option<Self> {
        Self::medir(
            posicao.bounds().size.height,
            posicao.max_offset().height,
            posicao.offset().y,
        )
    }

    fn arrastar(self, delta: Pixels, inicial: Pixels) -> Pixels {
        if self.percurso <= px(0.) {
            return inicial;
        }
        (inicial - self.limite * (delta / self.percurso)).clamp(-self.limite, px(0.))
    }
}

fn tecla(tecla: &str, altura: Pixels, limite: Pixels) -> Option<Pixels> {
    Some(match tecla {
        "up" => px(48.),
        "down" => px(-48.),
        "pageup" => altura * 0.85,
        "pagedown" => altura * (-0.85),
        "home" => limite,
        "end" => -limite,
        _ => return None,
    })
}

pub(super) fn envolver(
    lista: impl IntoElement,
    estado: Entity<Estado>,
    mover: Movimento,
    cor: Rgba,
    app: &App,
) -> Div {
    let posicao = estado.read(app).posicao.clone();
    let indicador = Indicador::atual(&posicao);
    let arrastando = estado.read(app).arraste.is_some();
    let observar = estado.clone();
    let movimento = mover.clone();
    let area = div()
        .flex_1()
        .min_h_0()
        .relative()
        .flex()
        .flex_col()
        .child(lista)
        .child(
            canvas(
                |_, _, _| (),
                move |_, _, janela, app| {
                    // A altura disponível e o conteúdo só estão atualizados depois do layout.
                    if Indicador::atual(&observar.read(app).posicao) != indicador {
                        janela.on_next_frame(|janela, _| janela.refresh());
                    }

                    let arraste = observar.clone();
                    let mover = movimento.clone();
                    janela.on_mouse_event(move |e: &MouseMoveEvent, fase, janela, app| {
                        if !fase.capture() {
                            return;
                        }
                        let estado = arraste.read(app);
                        let Some((y, inicial)) = estado.arraste else {
                            return;
                        };
                        if e.pressed_button != Some(MouseButton::Left) {
                            arraste.update(app, |s, cx| {
                                s.arraste = None;
                                cx.notify();
                            });
                            return;
                        }
                        if let Some(barra) = Indicador::atual(&estado.posicao) {
                            let destino = barra.arrastar(e.position.y - y, inicial);
                            mover(destino - estado.posicao.offset().y, true, janela, app);
                        }
                    });
                    let soltar = observar.clone();
                    janela.on_mouse_event(move |e: &MouseUpEvent, fase, _, app| {
                        if fase.capture()
                            && e.button == MouseButton::Left
                            && soltar.read(app).arraste.is_some()
                        {
                            soltar.update(app, |s, cx| {
                                s.arraste = None;
                                cx.notify();
                            });
                        }
                    });
                },
            )
            .absolute()
            .inset_0(),
        );
    let Some(barra) = indicador else { return area };
    let Some(foco) = estado.read(app).foco.clone() else {
        return area;
    };
    let clique = mover.clone();
    let roda = mover.clone();
    area.child(
        div()
            .id("trilho-conteudo")
            .absolute()
            .top(px(8.))
            .bottom(px(8.))
            .right(px(2.))
            .w(px(8.))
            .rounded_full()
            .bg(rgba(0xffffff0a))
            .track_focus(&foco)
            .tab_stop(true)
            .focus(|d| d.bg(rgba(0xffffff14)))
            .cursor_pointer()
            .occlude()
            .on_key_down({
                let posicao = posicao.clone();
                move |e, janela, app| {
                    if let Some(delta) = tecla(
                        &e.keystroke.key,
                        posicao.bounds().size.height,
                        posicao.max_offset().height,
                    ) {
                        mover(delta, false, janela, app);
                        app.stop_propagation();
                    }
                }
            })
            .on_scroll_wheel(move |e, janela, app| {
                roda(
                    e.delta.pixel_delta(janela.line_height()).y,
                    e.delta.precise(),
                    janela,
                    app,
                )
            })
            .on_mouse_down(MouseButton::Left, move |e, janela, app| {
                foco.focus(janela);
                let y = e.position.y - posicao.bounds().origin.y - px(8.);
                if y >= barra.topo && y <= barra.topo + barra.altura {
                    estado.update(app, |s, cx| {
                        s.animacao = None;
                        s.arraste = Some((e.position.y, s.posicao.offset().y));
                        cx.notify();
                    });
                } else {
                    let pagina = posicao.bounds().size.height * 0.85;
                    clique(
                        if y < barra.topo { pagina } else { -pagina },
                        false,
                        janela,
                        app,
                    );
                }
                app.stop_propagation();
            })
            .child(
                div()
                    .absolute()
                    .top(barra.topo)
                    .h(barra.altura)
                    .w_full()
                    .rounded_full()
                    .bg(rgba(0xffffff33))
                    .when(arrastando, |d| d.cursor_grabbing().bg(cor))
                    .when(!arrastando, |d| {
                        d.cursor_grab().hover(|d| d.bg(rgba(0xffffff59)))
                    }),
            ),
    )
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn acompanha_limites_e_redimensionamento() {
        assert!(Indicador::medir(px(300.), px(0.), px(0.)).is_none());
        let barra = Indicador::medir(px(216.), px(216.), px(-108.)).unwrap();
        assert_eq!(barra.altura, px(100.));
        assert_eq!(barra.topo, px(50.));
        assert_eq!(barra.arrastar(px(70.), px(-108.)), px(-216.));
        assert_eq!(barra.arrastar(px(-80.), px(-108.)), px(0.));
        let longa = Indicador::medir(px(216.), px(9000.), px(-9000.)).unwrap();
        assert_eq!(longa.altura, px(36.));
        assert_eq!(longa.topo, px(164.));
    }

    #[test]
    fn teclado_usa_pagina_e_passo_do_gerenciador() {
        let mover = |k| tecla(k, px(200.), px(800.));
        assert_eq!(mover("pagedown"), Some(px(-170.)));
        assert_eq!(mover("up"), Some(px(48.)));
        assert_eq!(mover("end"), Some(px(-800.)));
        assert_eq!(mover("a"), None);
    }
}
