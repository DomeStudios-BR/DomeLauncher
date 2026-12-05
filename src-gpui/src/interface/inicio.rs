use gpui::prelude::FluentBuilder;
use std::sync::Arc;

use gpui::{
    canvas, div, img, linear_color_stop, linear_gradient, px, relative, rgb, rgba, Context,
    FontWeight, Image, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    StatefulInteractiveElement, Styled, StyledImage,
};

use crate::comandos::{noticias_minecraft, novidades_launcher};

use super::{
    assets,
    componentes::{acao, icone, painel, texto_minecraft},
    rolagem, Launcher, ALTURA_TOPO, ESPACO_BARRA_JOGO, FOLGA_CONTEUDO,
};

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
    imagem: Option<Arc<Image>>,
    origem: Origem,
}

#[derive(Clone)]
enum Origem {
    Minecraft(String),
    Dome { conteudo: String, categoria: String },
}

pub(super) struct Artigo {
    noticia: Noticia,
    corpo: Option<Result<Vec<noticias_minecraft::BlocoNoticiaMinecraft>, String>>,
}

impl Launcher {
    pub(super) fn carregar_noticias(&mut self, cx: &mut Context<Self>) {
        self.noticias = EstadoNoticias::Carregando;
        let tarefa = self.runtime.spawn(consultar_noticias());
        cx.spawn(async move |tela, cx| {
            let Ok(noticias) = tarefa.await else { return };
            let imagens: Vec<_> = noticias
                .iter()
                .enumerate()
                .filter_map(|(indice, noticia)| Some((indice, noticia.imagem_url.clone()?)))
                .collect();
            let runtime = tela.update(cx, |tela, cx| {
                tela.noticias = if noticias.is_empty() {
                    EstadoNoticias::Erro
                } else {
                    EstadoNoticias::Pronto(noticias)
                };
                cx.notify();
                tela.runtime.clone()
            });
            if let Ok(runtime) = runtime {
                let mut imagens = imagens
                    .into_iter()
                    .map(|(indice, url)| {
                        runtime.spawn(async move { (indice, assets::baixar_imagem(&url).await) })
                    })
                    .collect::<futures::stream::FuturesUnordered<_>>();
                use futures::StreamExt;
                while let Some(Ok((indice, Some(imagem)))) = imagens.next().await {
                    let _ = tela.update(cx, |tela, cx| {
                        if let EstadoNoticias::Pronto(noticias) = &mut tela.noticias {
                            if let Some(noticia) = noticias.get_mut(indice) {
                                noticia.imagem = Some(imagem);
                                cx.notify();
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
        self.artigo = Some(Artigo {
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
                    .and_then(|resultado| resultado).map(|artigo| artigo.blocos);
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
        let mut recentes: Vec<_> = self
            .instancias
            .iter()
            .filter(|i| i.last_played.is_some())
            .collect();
        recentes.sort_by_key(|instancia| std::cmp::Reverse(instancia.last_played.as_deref()));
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
            .when(!recentes.is_empty(), |inicio| {
                inicio.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(titulo_secao("VOLTE A JOGAR"))
                        .children(
                            recentes
                                .into_iter()
                                .take(6)
                                .map(|instancia| self.cartao_recente(instancia, cx)),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .flex_shrink_0()
                    .min_h((altura - limite_titulo - ESPACO_BARRA_JOGO).max(px(0.)))
                    .relative()
                    .child(ancora)
                    .child(titulo_secao("BIBLIOTECA"))
                    .child(self.biblioteca(largura, cx)),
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
        painel()
            .id(("noticia", indice))
            .flex_1()
            .min_w_0()
            .h(px(144.))
            .relative()
            .overflow_hidden()
            .bg(rgb(0x171717))
            .cursor_pointer()
            .hover(|estilo| estilo.border_color(rgba(0x6ee7b773)))
            .children(noticia.imagem.clone().map(|imagem| {
                img(imagem)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
            }))
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.,
                linear_color_stop(rgba(0x00000062), 0.),
                linear_color_stop(rgb(0x0b0b0b), 1.),
            )))
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .p_4()
                    .child(
                        div()
                            .mb_2()
                            .text_size(px(11.))
                            .text_color(rgba(0xffffff8c))
                            .child(format!("{}{categoria}", data_exibida(&noticia.data))),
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
                            .child("Ler notícia")
                            .child(icone("chevronDireita", 12.)),
                    ),
            )
            .on_click(cx.listener(move |tela, _, _, cx| tela.abrir_artigo(noticia.clone(), cx)))
    }

    pub(super) fn modal_artigo(&self, artigo: &Artigo, cx: &mut Context<Self>) -> impl IntoElement {
        let noticia = &artigo.noticia;
        let blocos = match (&noticia.origem, &artigo.corpo) {
            (Origem::Dome { conteudo, .. }, _) => div().child(conteudo.clone()),
            (_, Some(Ok(blocos))) => {
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .children(blocos.iter().filter_map(|bloco| {
                        let texto = bloco.texto.as_ref().or(bloco.descricao.as_ref())?;
                        Some(
                            div()
                                .child(texto.clone())
                                .when(bloco.tipo == "titulo", |texto| {
                                    texto.font_weight(FontWeight::BOLD)
                                }),
                        )
                    }))
            }
            (_, Some(Err(erro))) => div().child(erro.clone()),
            _ => div()
                .text_color(rgba(0xffffff8c))
                .child("Carregando notícia…"),
        };
        div()
            .absolute()
            .inset_0()
            .bg(rgba(0x000000cc))
            .flex()
            .items_center()
            .justify_center()
            .p_5()
            .child(
                painel()
                    .w_full()
                    .max_w(px(896.))
                    .h(relative(0.9))
                    .max_h(px(780.))
                    .bg(rgb(0x111111))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .p_6()
                            .border_b_1()
                            .border_color(rgba(0xffffff1a))
                            .relative()
                            .flex_shrink_0()
                            .child(
                                div()
                                    .pr(px(78.))
                                    .child(titulo_secao("NOVIDADES"))
                                    .child(texto_minecraft(noticia.titulo.clone(), 25.))
                                    .child(
                                        div()
                                            .mt_2()
                                            .text_xs()
                                            .text_color(rgba(0xffffff8c))
                                            .child(noticia.descricao.clone()),
                                    ),
                            )
                            .child(
                                acao("fechar-noticia", "Fechar", "fechar")
                                    .absolute()
                                    .right_5()
                                    .top_5()
                                    .on_click(cx.listener(|tela, _, _, cx| {
                                        tela.artigo = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(rolagem::suave(
                        "corpo-noticia",
                        div()
                            .flex_1()
                            .min_h_0()
                            .p_7()
                            .text_color(rgba(0xffffffbf))
                            .line_height(px(28.))
                            .child(blocos),
                    )),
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
    const MESES: [&str; 12] = [
        "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.",
        "dez.",
    ];
    use chrono::Datelike;
    format!(
        "{:02} DE {} DE {}",
        data.day(),
        MESES[data.month0() as usize].to_uppercase(),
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
