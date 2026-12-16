use std::{cell::Cell, rc::Rc, time::Duration};

use alhazen_gpui::{video_view, PlayerConfig, PlayerState, Source, VideoPlayer};
use gpui::prelude::FluentBuilder;
use gpui::{
    canvas, div, px, relative, rgb, rgba, AppContext, Bounds, Context, Div, Entity,
    InteractiveElement, IntoElement, ObjectFit, ParentElement, Pixels, SharedString,
    StatefulInteractiveElement, Styled,
};

use super::{componentes::acao, Launcher};

pub(super) fn iniciar_video<T: 'static>(fonte: Source, cx: &mut Context<T>) -> Entity<VideoPlayer> {
    let config = PlayerConfig {
        autoplay: true,
        ..PlayerConfig::default()
    };
    let video = cx.new(|cx| VideoPlayer::new(fonte, config, cx));
    cx.observe(&video, |_, _, cx| cx.notify()).detach();
    video
}

pub(super) fn controles_video<T: 'static>(
    video: &Entity<VideoPlayer>,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let leitor = video.read(cx);
    let estado = leitor.state();
    let posicao = leitor.position();
    let duracao = leitor.duration();
    let progresso = duracao.filter(|d| !d.is_zero()).map_or(0., |d| {
        (posicao.as_secs_f32() / d.as_secs_f32()).clamp(0., 1.)
    });
    let tocando = leitor.is_playing();
    let mudo = leitor.is_muted();
    let permite_busca = leitor.is_seekable();
    let tocar = video.clone();
    let som = video.clone();
    let faixa = video.clone();
    let limites = Rc::new(Cell::new(None::<Bounds<Pixels>>));
    let medir = limites.clone();
    div()
        .id(SharedString::from(format!("video-{:?}", video.entity_id())))
        .bg(rgb(0x101010))
        .flex()
        .flex_col()
        .child(
            video_view(video.clone())
                .h(px(220.))
                .w_full()
                .object_fit(ObjectFit::Contain),
        )
        .when(matches!(estado, PlayerState::Error(_)), |area| {
            area.child(
                div()
                    .p_2()
                    .text_xs()
                    .text_color(rgb(0xfca5a5))
                    .child("Não foi possível reproduzir o vídeo."),
            )
        })
        .child(
            div()
                .id("posicao-video")
                .h(px(8.))
                .w_full()
                .bg(rgba(0xffffff25))
                .relative()
                .child(div().h_full().w(relative(progresso)).bg(rgb(0x10b981)))
                .child(
                    canvas(
                        move |bounds, _, _| medir.set(Some(bounds)),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .when(permite_busca, |area| {
                    area.cursor_pointer().on_click(cx.listener(
                        move |_, evento: &gpui::ClickEvent, _, cx| {
                            let Some(duracao) = duracao else { return };
                            let Some(bounds) = limites.get() else { return };
                            let largura = bounds.size.width;
                            if largura > px(0.) {
                                let fracao = ((evento.position().x - bounds.origin.x) / largura)
                                    .clamp(0., 1.);
                                faixa.update(cx, |video, cx| {
                                    video.seek(duracao.mul_f32(fracao), cx)
                                });
                            }
                        },
                    ))
                }),
        )
        .child(
            div()
                .p_2()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    acao(
                        "alternar-video",
                        if tocando { "Pausar" } else { "Reproduzir" },
                        (!tocando).then_some("tocar"),
                    )
                    .on_click(cx.listener(move |_, _, _, cx| {
                        tocar.update(cx, |video, cx| video.toggle(cx))
                    })),
                )
                .child(
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(rgba(0xffffff99))
                        .child(format!(
                            "{} / {}",
                            tempo(posicao),
                            duracao.map_or_else(|| "–:––".to_owned(), tempo)
                        )),
                )
                .child(
                    acao(
                        "som-video",
                        if mudo { "Ativar som" } else { "Silenciar" },
                        "configuracoes",
                    )
                    .on_click(cx.listener(move |_, _, _, cx| {
                        som.update(cx, |video, cx| video.set_muted(!mudo, cx))
                    })),
                ),
        )
}

fn tempo(duracao: Duration) -> String {
    let segundos = duracao.as_secs();
    format!("{}:{:02}", segundos / 60, segundos % 60)
}

enum Bloco {
    Html(String, gpui::TextAlign),
    Video(url::Url),
}

fn separar_videos(html: &str) -> Vec<Bloco> {
    fn endereco(elemento: scraper::ElementRef<'_>) -> Option<url::Url> {
        let valor = elemento.value();
        let fonte = match valor.name() {
            "video" | "img" => valor.attr("src"),
            "a" => valor.attr("href"),
            _ => None,
        };
        let fonte = fonte.or_else(|| {
            (valor.name() == "video")
                .then(|| {
                    elemento.child_elements().find_map(|filho| {
                        (filho.value().name() == "source")
                            .then(|| filho.value().attr("src"))
                            .flatten()
                    })
                })
                .flatten()
        })?;
        let url = url::Url::parse(fonte).ok()?;
        (url.scheme() == "https"
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && (valor.name() == "video"
                || [".mp4", ".webm"]
                    .iter()
                    .any(|sufixo| url.path().to_ascii_lowercase().ends_with(sufixo))))
        .then_some(url)
    }

    fn filhos(elemento: scraper::ElementRef<'_>, html: &mut String, blocos: &mut Vec<Bloco>) {
        for filho in elemento.children() {
            if let Some(elemento) = scraper::ElementRef::wrap(filho) {
                if let Some(url) = endereco(elemento) {
                    if !html.trim().is_empty() {
                        blocos.push(Bloco::Html(std::mem::take(html), gpui::TextAlign::Left));
                    }
                    blocos.push(Bloco::Video(url));
                } else if elemento
                    .descendent_elements()
                    .any(|e| e.id() != elemento.id() && endereco(e).is_some())
                {
                    filhos(elemento, html, blocos);
                } else {
                    let lado = match elemento.attr("align") {
                        Some("center") => gpui::TextAlign::Center,
                        Some("right") => gpui::TextAlign::Right,
                        _ => gpui::TextAlign::Left,
                    };
                    if lado != gpui::TextAlign::Left
                        && matches!(
                            elemento.value().name(),
                            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                        )
                    {
                        if !html.trim().is_empty() {
                            blocos.push(Bloco::Html(std::mem::take(html), gpui::TextAlign::Left));
                        }
                        blocos.push(Bloco::Html(elemento.html(), lado));
                    } else {
                        html.push_str(&elemento.html());
                    }
                }
            } else if let scraper::Node::Text(texto) = filho.value() {
                html.push_str(
                    &texto
                        .text
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;"),
                );
            }
        }
    }

    let documento = scraper::Html::parse_fragment(html);
    let mut blocos = Vec::new();
    let mut html = String::new();
    filhos(documento.root_element(), &mut html, &mut blocos);
    if !html.trim().is_empty() {
        blocos.push(Bloco::Html(html, gpui::TextAlign::Left));
    }
    blocos
}

impl Launcher {
    pub(super) fn descricao_com_videos(
        &self,
        id: &'static str,
        html: &str,
        janela: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> Div {
        use gpui_component::text::TextView;

        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(
                separar_videos(html)
                    .into_iter()
                    .enumerate()
                    .map(|(indice, bloco)| match bloco {
                        Bloco::Html(html, lado) => div()
                            .w_full()
                            .when(lado == gpui::TextAlign::Center, |d| d.text_center())
                            .when(lado == gpui::TextAlign::Right, |d| d.text_right())
                            .child(
                                TextView::html(
                                    SharedString::from(format!("{id}-{indice}")),
                                    html,
                                    janela,
                                    cx,
                                )
                                .selectable(true)
                                .w_full(),
                            )
                            .into_any_element(),
                        Bloco::Video(url) => {
                            if let Some(video) = self.videos_descricao.get(&url) {
                                return div()
                                    .id(SharedString::from(format!("{id}-video-{indice}")))
                                    .child(controles_video(video, cx))
                                    .into_any_element();
                            }
                            acao(
                                SharedString::from(format!("{id}-video-{indice}")),
                                "Reproduzir vídeo",
                                "setaDireita",
                            )
                            .on_click(cx.listener(move |tela, _, _, cx| {
                                if !tela.videos_descricao.contains_key(&url) {
                                    let jogador = iniciar_video(Source::Http(url.clone()), cx);
                                    tela.videos_descricao.insert(url.clone(), jogador);
                                    cx.notify();
                                }
                            }))
                            .into_any_element()
                        }
                    }),
            )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn separa_alinhamentos_sem_afetar_o_paragrafo_seguinte() {
        let blocos =
            separar_videos(r#"<h2 align="center">Dome</h2><p align="right">Teste</p><p>Fim</p>"#);
        assert!(matches!(
            blocos.as_slice(),
            [
                Bloco::Html(_, gpui::TextAlign::Center),
                Bloco::Html(_, gpui::TextAlign::Right),
                Bloco::Html(_, gpui::TextAlign::Left)
            ]
        ));
    }

    #[test]
    fn preserva_a_ordem_do_texto_e_dos_videos_e_ignora_arquivo_local() {
        let blocos = separar_videos(
            "<p><strong>Antes</strong><img src='https://example.org/clip.mp4?123'> depois</p>             <p><a href='file:///tmp/local.webm'>arquivo</a></p>             <video><source src='https://example.org/outro.webm'></video>",
        );
        assert_eq!(blocos.len(), 4);
        assert!(
            matches!(&blocos[0], Bloco::Html(html, _) if html.contains("<strong>Antes</strong>"))
        );
        assert!(matches!(&blocos[1], Bloco::Video(url) if url.path() == "/clip.mp4"));
        assert!(
            matches!(&blocos[2], Bloco::Html(html, _) if html.contains("depois") && html.contains("arquivo"))
        );
        assert!(matches!(&blocos[3], Bloco::Video(url) if url.path() == "/outro.webm"));
    }
}
