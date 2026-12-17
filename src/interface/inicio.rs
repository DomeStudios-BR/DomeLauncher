use gpui::prelude::FluentBuilder;
use std::sync::Arc;

use gpui::{
    canvas, div, img, linear_color_stop, linear_gradient, px, rgb, rgba, Context,
    InteractiveElement, IntoElement, MouseButton, ObjectFit, ParentElement, RenderImage,
    StatefulInteractiveElement, Styled, StyledImage, Window,
};

use crate::comandos::{noticias_minecraft, novidades_launcher};

use super::{
    assets,
    componentes::{icone, painel, texto_minecraft},
    rolagem, Launcher, ALTURA_TOPO, ESPACO_BARRA_JOGO, FOLGA_CONTEUDO,
};

mod recentes;
pub(super) use recentes::Recentes;

pub(super) enum EstadoNoticias {
    Carregando,
    Pronto(Vec<Noticia>),
    Erro,
}

#[derive(Clone)]
pub(super) struct Noticia {
    titulo: String,
    descricao: String,
    data: String,
    imagem_url: Option<String>,
    imagem: Option<Arc<RenderImage>>,
    origem: Origem,
}

#[derive(Clone)]
enum Origem {
    Minecraft(String),
    Dome { conteudo: String, categoria: String },
}

pub(super) struct Artigo {
    noticia: Noticia,
    blocos_dome: Vec<BlocoDome>,
    corpo: Option<Result<noticias_minecraft::ConteudoNoticiaMinecraft, String>>,
}

enum BlocoDome {
    Titulo(String, f32),
    Html(gpui::SharedString),
}

fn blocos_dome(conteudo: &str, resumo: &str) -> Vec<BlocoDome> {
    let texto = if conteudo.trim().is_empty() {
        resumo
    } else {
        conteudo
    };
    let html = super::projeto::dados::html_projeto("markdown", texto);
    let documento = scraper::Html::parse_fragment(&html);
    documento
        .root_element()
        .child_elements()
        .map(|elemento| {
            let tamanho = match elemento.value().name() {
                "h1" => 24.,
                "h2" => 20.,
                "h3" => 18.,
                _ => return BlocoDome::Html(elemento.html().into()),
            };
            BlocoDome::Titulo(elemento.text().collect(), tamanho)
        })
        .collect()
}

impl Launcher {
    pub(super) fn carregar_noticias(&mut self, cx: &mut Context<Self>) {
        if let EstadoNoticias::Pronto(anteriores) = &self.noticias {
            for imagem in anteriores.iter().filter_map(|n| n.imagem.clone()) {
                cx.drop_image(imagem, None);
            }
        }
        self.noticias = EstadoNoticias::Carregando;
        let tarefa = self.runtime.spawn(consultar_noticias());
        cx.spawn(async move |tela, cx| {
            let Ok(noticias) = tarefa.await else { return };
            let imagens: Vec<_> = noticias
                .iter()
                .enumerate()
                .filter_map(|(indice, noticia)| Some((indice, noticia.imagem_url.clone()?)))
                .collect();
            let carregador = tela.update(cx, |tela, cx| {
                tela.noticias = if noticias.is_empty() {
                    EstadoNoticias::Erro
                } else {
                    EstadoNoticias::Pronto(noticias)
                };
                cx.notify();
                assets::carregador_miniaturas(tela.runtime.clone(), 448)
            });
            if let Ok(carregar) = carregador {
                use futures::StreamExt;
                let mut imagens = futures::stream::iter(imagens)
                    .map(carregar)
                    .buffer_unordered(2);
                while let Some(resultado) = imagens.next().await {
                    let Ok((indice, Some(imagem))) = resultado else {
                        continue;
                    };
                    let _ = tela.update(cx, |tela, cx| {
                        if let EstadoNoticias::Pronto(noticias) = &mut tela.noticias {
                            if let Some(noticia) = noticias.get_mut(indice) {
                                if let Some(artigo) = &mut tela.artigo {
                                    if artigo.noticia.imagem_url == noticia.imagem_url {
                                        artigo.noticia.imagem = Some(imagem.clone());
                                    }
                                }
                                noticia.imagem = Some(imagem);
                                if tela.pagina == super::Pagina::Inicio || tela.artigo.is_some() {
                                    cx.notify();
                                }
                            }
                        }
                    });
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn abrir_artigo(&mut self, noticia: Noticia, cx: &mut Context<Self>) {
        self.dialogo.abrir();
        self.artigo = Some(Artigo {
            blocos_dome: match &noticia.origem {
                Origem::Dome { conteudo, .. } => blocos_dome(conteudo, &noticia.descricao),
                Origem::Minecraft(_) => Vec::new(),
            },
            noticia: noticia.clone(),
            corpo: None,
        });
        if let Origem::Minecraft(url) = noticia.origem {
            let url_consultada = url.clone();
            let tarefa = self
                .runtime
                .spawn(noticias_minecraft::get_minecraft_article(url));
            cx.spawn(async move |tela, cx| {
                let resultado = tarefa.await.map_err(|erro| erro.to_string())
                    .and_then(|resultado| resultado);
                let _ = tela.update(cx, |tela, cx| {
                    if let Some(artigo) = &mut tela.artigo {
                        if matches!(&artigo.noticia.origem, Origem::Minecraft(url) if *url == url_consultada) {
                            artigo.corpo = Some(resultado);
                            cx.notify();
                        }
                    }
                });
            }).detach();
        }
        cx.notify();
    }

    pub(super) fn espaco_inferior_inicio(&self) -> gpui::Pixels {
        let base = px(24.) + (ESPACO_BARRA_JOGO - px(24.)) * self.barra_jogo.nivel;
        if self.preferencias_biblioteca.selecao.is_some() {
            base + px(56.)
        } else {
            base
        }
    }

    pub(super) fn inicio(
        &self,
        largura: gpui::Pixels,
        altura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let saudacao = self.conta.as_ref().map_or_else(
            || "Bem vindo ao Dome Launcher!".to_owned(),
            |nome| format!("Bem vindo de volta, {nome}!"),
        );
        let noticias = match &self.noticias {
            EstadoNoticias::Carregando => painel()
                .h(px(128.))
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(0x6ee7b7))
                .child(icone("carregando", 18.))
                .into_any_element(),
            EstadoNoticias::Erro => painel()
                .id("recarregar-noticias")
                .p_4()
                .text_xs()
                .cursor_pointer()
                .child("As notícias não puderam ser carregadas agora. ")
                .child(div().text_color(rgb(0x6ee7b7)).child("Tentar novamente"))
                .on_click(cx.listener(|tela, _, _, cx| tela.carregar_noticias(cx)))
                .into_any_element(),
            EstadoNoticias::Pronto(noticias) => {
                let colunas = if largura >= px(1536.) {
                    4
                } else if largura >= px(1024.) {
                    2
                } else {
                    1
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(
                        noticias
                            .chunks(colunas)
                            .enumerate()
                            .map(|(linha, noticias)| {
                                div()
                                    .flex()
                                    .gap_3()
                                    .children(noticias.iter().enumerate().map(
                                        |(coluna, noticia)| {
                                            self.cartao_noticia(
                                                linha * colunas + coluna,
                                                noticia,
                                                cx,
                                            )
                                        },
                                    ))
                            }),
                    )
                    .into_any_element()
            }
        };
        let fixa = self.biblioteca_fixa.clone();
        let limite_titulo = ALTURA_TOPO + FOLGA_CONTEUDO;
        let ancora = canvas(
            move |bounds, janela, _| {
                let cabecalho_fixo = bounds.top() < limite_titulo - px(0.5);
                if fixa.replace(cabecalho_fixo) != cabecalho_fixo {
                    janela.request_animation_frame();
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size(px(1.));

        div()
            .flex()
            .flex_col()
            .gap_8()
            .child(texto_minecraft(saudacao, 30.).line_height(px(36.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .pb_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(titulo_secao("NOVIDADES"))
                            .child(
                                div()
                                    .text_color(rgba(0x6ee7b7b3))
                                    .child(icone("jornal", 18.)),
                            ),
                    )
                    .child(noticias),
            )
            .children(self.secao_recentes(largura, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .flex_shrink_0()
                    .min_h((altura - limite_titulo - self.espaco_inferior_inicio()).max(px(0.)))
                    .relative()
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|t, _, _, cx| {
                            if t.preferencias_biblioteca.selecao.is_none()
                                && t.selecionada.take().is_some()
                            {
                                cx.notify();
                            }
                        }),
                    )
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(|t, e: &gpui::MouseDownEvent, w, cx| {
                            t.abrir_menu_biblioteca(super::biblioteca::Alvo::Fundo, e, w, cx);
                        }),
                    )
                    .child(ancora)
                    .child(titulo_secao("BIBLIOTECA"))
                    .child(self.biblioteca(cx)),
            )
    }

    pub(super) fn cabecalho_biblioteca_fixo(&self) -> impl IntoElement {
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .px_6()
            .pt(FOLGA_CONTEUDO)
            .pb_2()
            .bg(rgb(0x171717))
            .rounded_tl(px(41.))
            .child(titulo_secao("BIBLIOTECA"))
    }

    fn cartao_noticia(
        &self,
        indice: usize,
        noticia: &Noticia,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let noticia = noticia.clone();
        let categoria = match &noticia.origem {
            Origem::Dome { categoria, .. } if categoria == "atualizacao" => " · Atualização",
            Origem::Dome { .. } => " · Dome Launcher",
            Origem::Minecraft(_) => "",
        };
        let imagem = noticia.imagem.clone();
        let cartao = painel()
            .id(("noticia", indice))
            .flex_1()
            .min_w_0()
            .h(px(144.))
            .relative()
            .overflow_hidden()
            .bg(rgb(0x171717))
            .cursor_pointer()
            .hover(|estilo| estilo.border_color(rgba(0x6ee7b773)));
        let texto = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .justify_end()
            .p_4()
            .child(
                div()
                    .mb_2()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_size(px(10.))
                    .text_color(rgba(0xffffff8c))
                    .child(icone("calendario", 10.))
                    .child(data_exibida(&noticia.data).to_uppercase())
                    .when(!categoria.is_empty(), |d| {
                        d.child(
                            div()
                                .text_color(self.acento().texto())
                                .child(categoria.to_uppercase()),
                        )
                    }),
            )
            .child(
                texto_minecraft(noticia.titulo.clone(), 15.)
                    .line_height(px(20.))
                    .line_clamp(2),
            )
            .child(
                div()
                    .mt_2()
                    .text_size(px(11.))
                    .text_color(rgba(0x6ee7b7e6))
                    .flex()
                    .gap_1()
                    .items_center()
                    .child("Ler no launcher")
                    .child(icone("chevronDireita", 11.)),
            );
        super::animacoes::Destaque {
            indice,
            imagem,
            texto,
            cartao: cartao.on_click(
                cx.listener(move |tela, _, _, cx| tela.abrir_artigo(noticia.clone(), cx)),
            ),
        }
    }

    pub(super) fn modal_artigo(
        &self,
        artigo: &Artigo,
        nivel: f32,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let noticia = &artigo.noticia;
        let tamanho = janela.viewport_size();
        let largura = (tamanho.width - px(42.)).clamp(px(56.), px(768.)) - px(56.);
        let (origem, autor) = match &noticia.origem {
            Origem::Dome { categoria, .. } => (
                if categoria == "atualizacao" {
                    "ATUALIZAÇÃO DO DOME LAUNCHER"
                } else {
                    "DOME LAUNCHER"
                },
                Some("Dome Studios"),
            ),
            Origem::Minecraft(_) => (
                "MINECRAFT NEWS",
                artigo
                    .corpo
                    .as_ref()
                    .and_then(|c| c.as_ref().ok())
                    .and_then(|c| c.autor.as_deref()),
            ),
        };
        let data = data_exibida(&noticia.data);
        let credito = autor
            .filter(|a| !a.is_empty())
            .map_or_else(|| data.clone(), |a| format!("Por {a} · {data}"));
        let blocos =
            match (&noticia.origem, &artigo.corpo) {
                (Origem::Dome { .. }, _) => div().flex().flex_col().gap_4().children(
                    artigo
                        .blocos_dome
                        .iter()
                        .enumerate()
                        .map(|(indice, bloco)| match bloco {
                            BlocoDome::Titulo(texto, tamanho) => {
                                texto_minecraft(texto.clone(), *tamanho)
                                    .pt(px(if *tamanho < 20. { 4. } else { 8. }))
                                    .text_color(rgb(0xffffff))
                            }
                            BlocoDome::Html(html) => div().child(
                                gpui_component::text::TextView::html(
                                    ("noticia-dome", indice),
                                    html.clone(),
                                    janela,
                                    cx,
                                )
                                .selectable(true)
                                .w_full(),
                            ),
                        }),
                ),
                (_, Some(Ok(conteudo))) => {
                    div()
                        .flex()
                        .flex_col()
                        .gap_5()
                        .children(conteudo.blocos.iter().filter_map(|bloco| {
                            match bloco.tipo.as_str() {
                                "imagem" => {
                                    let url = bloco.url.as_ref()?.clone();
                                    Some(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .py_2()
                                            .child(
                                                img(url)
                                                    .w(largura)
                                                    .border_1()
                                                    .border_color(rgba(0xffffff1a))
                                                    .bg(rgba(0x0000004d)),
                                            )
                                            .children(bloco.descricao.as_ref().map(|legenda| {
                                                div()
                                                    .text_center()
                                                    .text_size(px(11.))
                                                    .text_color(rgba(0xffffff66))
                                                    .child(legenda.clone())
                                            })),
                                    )
                                }
                                "titulo" => Some(
                                    texto_minecraft(bloco.texto.clone()?, 20.)
                                        .pt_3()
                                        .line_height(px(28.))
                                        .text_color(rgb(0xffffff)),
                                ),
                                _ => Some(div().child(bloco.texto.clone()?)),
                            }
                        }))
                }
                (_, Some(Err(_))) => div()
                    .py_16()
                    .text_center()
                    .text_color(rgba(0xfecacacc))
                    .child("Não foi possível abrir o conteúdo completo desta notícia."),
                _ => div()
                    .min_h(px(224.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .text_color(rgba(0xffffff8c))
                    .child(icone("carregando", 16.))
                    .child("Carregando notícia..."),
            };
        let cabecalho = div()
            .relative()
            .overflow_hidden()
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgb(0x171717))
            .children(noticia.imagem.clone().map(|imagem| {
                img(imagem)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .opacity(0.3)
            }))
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.,
                linear_color_stop(rgb(0x111111), 0.),
                linear_color_stop(rgba(0x1111118c), 1.),
            )))
            .child(
                div()
                    .relative()
                    .p_6()
                    .pr_16()
                    .child(
                        div()
                            .mb_2()
                            .text_size(px(10.))
                            .text_color(self.acento().texto())
                            .child(origem),
                    )
                    .child(texto_minecraft(noticia.titulo.clone(), 25.).line_height(px(32.)))
                    .child(
                        div()
                            .mt_2()
                            .text_xs()
                            .text_color(rgba(0xffffff8c))
                            .child(credito),
                    ),
            )
            .child(
                div()
                    .id("fechar-noticia")
                    .absolute()
                    .right_5()
                    .top_5()
                    .size_9()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(rgba(0xffffff26))
                    .bg(rgba(0x00000059))
                    .text_color(rgba(0xffffffb3))
                    .cursor_pointer()
                    .hover(|d| d.border_color(rgba(0xffffff4d)).text_color(rgb(0xffffff)))
                    .child(icone("fechar", 16.))
                    .on_click(cx.listener(|tela, _, _, cx| {
                        tela.fechar_dialogo();
                        cx.notify();
                    })),
            );
        let corpo = rolagem::suave(
            "corpo-noticia",
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .w_full()
                        .max_w(px(768.))
                        .flex_shrink_0()
                        .p_7()
                        .text_sm()
                        .text_color(rgba(0xffffffbf))
                        .line_height(px(28.))
                        .child(blocos),
                ),
        )
        .com_indicador(self.acento().normal());
        div()
            .absolute()
            .inset_0()
            .occlude()
            .opacity(nivel)
            .bg(rgba(0x000000cc))
            .flex()
            .items_center()
            .justify_center()
            .p_5()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|tela, _, _, cx| {
                    tela.fechar_dialogo();
                    cx.notify();
                }),
            )
            .child(
                painel()
                    .w_full()
                    .relative()
                    .top(px((1. - nivel)
                        * if self.dialogo.saida.is_some() {
                            12.
                        } else {
                            20.
                        }))
                    .max_w(px(896. * (0.985 + 0.015 * nivel)))
                    .h((tamanho.height * 0.9).min(px(780.)))
                    .border_color(rgba(0xffffff26))
                    .bg(rgb(0x111111))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .child(cabecalho)
                    .child(corpo),
            )
    }
}

fn titulo_secao(titulo: &'static str) -> gpui::Div {
    texto_minecraft(titulo, 14.).text_color(rgba(0xffffffcc))
}

fn data_exibida(data: &str) -> String {
    let Ok(data) = chrono::DateTime::parse_from_rfc3339(data) else {
        return "Dome Studios".into();
    };
    let data = data.with_timezone(&chrono::Local);
    const MESES: [&str; 12] = [
        "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.",
        "dez.",
    ];
    use chrono::Datelike;
    format!(
        "{:02} de {} de {}",
        data.day(),
        MESES[data.month0() as usize],
        data.year()
    )
}

async fn consultar_noticias() -> Vec<Noticia> {
    let base = crate::dome_social::api_publica();
    let (minecraft, dome) = tokio::join!(
        noticias_minecraft::get_minecraft_news(Some(4)),
        novidades_launcher::get_launcher_news(base, Some(8))
    );
    let mut noticias: Vec<_> = minecraft
        .unwrap_or_default()
        .into_iter()
        .map(|noticia| Noticia {
            titulo: noticia.titulo,
            descricao: noticia.descricao,
            data: noticia.publicado_em,
            imagem_url: noticia.imagem_url,
            imagem: None,
            origem: Origem::Minecraft(noticia.url),
        })
        .chain(dome.unwrap_or_default().into_iter().map(|noticia| Noticia {
            titulo: noticia.titulo,
            descricao: noticia.resumo,
            data: noticia.publicado_em,
            imagem_url: Some(noticia.imagem_url),
            imagem: None,
            origem: Origem::Dome {
                conteudo: noticia.conteudo,
                categoria: noticia.categoria,
            },
        }))
        .collect();
    noticias.sort_by_key(|noticia| {
        std::cmp::Reverse(chrono::DateTime::parse_from_rfc3339(&noticia.data).ok())
    });
    noticias.truncate(4);
    noticias
}

#[cfg(test)]
mod testes_noticias {
    use super::*;

    #[test]
    fn preserva_titulos_listas_e_links_seguros() {
        let blocos = blocos_dome(
            "## Nova **versão**\n\n- [Site](https://example.org)\n- [Local](file:///tmp/teste)",
            "",
        );
        assert!(matches!(&blocos[0], BlocoDome::Titulo(titulo, 20.) if titulo == "Nova versão"));
        let BlocoDome::Html(lista) = &blocos[1] else {
            panic!("Lista ausente")
        };
        assert!(lista.contains("<ul>") && lista.contains("https://example.org"));
        assert!(!lista.contains("file:"));
    }

    #[test]
    fn usa_resumo_quando_a_novidade_nao_tem_corpo() {
        let blocos = blocos_dome("  ", "Resumo do anúncio");
        assert!(
            matches!(blocos.as_slice(), [BlocoDome::Html(html)] if html.contains("Resumo do anúncio"))
        );
    }
}
