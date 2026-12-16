use std::{collections::HashMap, sync::Arc};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, Context, Div, FontWeight, Image, ObjectFit, ParentElement,
    StatefulInteractiveElement, Styled, StyledImage,
};

use super::super::componentes::acao;
use super::{
    edicao::Edicao, imagem_publica, midia, painel, tela_edicao::opcao, Launcher, Pagina,
    PerfilSocialLauncherApi,
};

#[derive(Default)]
pub(super) struct Galeria {
    pub(super) capturas: Vec<midia::Captura>,
    miniaturas: HashMap<String, Arc<Image>>,
    pagina: usize,
    carregando: bool,
    todas: bool,
    consulta: u64,
}

impl Galeria {
    fn pagina_capturas(&self) -> &[midia::Captura] {
        let inicio = (self.pagina * midia::TAMANHO_PAGINA).min(self.capturas.len());
        let fim = (inicio + midia::TAMANHO_PAGINA).min(self.capturas.len());
        &self.capturas[inicio..fim]
    }
}

struct CapturaVisivel {
    id: String,
    nome: String,
    instancia: String,
    data: Option<String>,
    imagem: Option<gpui::Img>,
}

impl CapturaVisivel {
    fn card(self) -> Div {
        let instante = self
            .data
            .as_deref()
            .and_then(|data| chrono::DateTime::parse_from_rfc3339(data).ok())
            .map(|data| format!(" · {}", data.format("%d/%m/%Y")))
            .unwrap_or_default();
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(0x171717))
            .border_1()
            .border_color(rgba(0xffffff12))
            .children(
                self.imagem
                    .map(|imagem| imagem.size_full().object_fit(ObjectFit::Cover)),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .p_3()
                    .flex()
                    .flex_col()
                    .bg(rgba(0x000000b5))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(self.nome),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgba(0xffffff99))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(format!("{}{instante}", self.instancia)),
                    ),
            )
    }
}

impl Launcher {
    pub(super) fn carregar_catalogo_capturas(&mut self, cx: &mut Context<Self>) {
        let painel = &mut self.perfil_tela;
        painel.galeria.consulta += 1;
        painel.galeria.carregando = true;
        painel.galeria.pagina = 0;
        let consulta = painel.galeria.consulta;
        let geracao = painel.geracao;
        let instancias = self.instancias.clone();
        let tarefa = self
            .runtime
            .spawn_blocking(move || midia::capturas(&instancias));
        cx.spawn(async move |tela, cx| {
            let catalogo = tarefa.await;
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.perfil_tela;
                if painel.geracao != geracao || painel.galeria.consulta != consulta {
                    return;
                }
                painel.galeria.capturas = catalogo.unwrap_or_default();
                tela.pagina_capturas_perfil(0, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn pagina_capturas_perfil(&mut self, pagina: usize, cx: &mut Context<Self>) {
        let painel = &mut self.perfil_tela;
        let galeria = &mut painel.galeria;
        if pagina > 0 && pagina.saturating_mul(midia::TAMANHO_PAGINA) >= galeria.capturas.len() {
            return;
        }
        galeria.pagina = pagina;
        galeria.consulta += 1;
        galeria.carregando = true;
        let consulta = galeria.consulta;
        let geracao = painel.geracao;
        let escolhidas = painel
            .edicao
            .as_ref()
            .map(|e| e.escolhidas.as_slice())
            .unwrap_or_default();
        galeria.miniaturas.retain(|id, _| escolhidas.contains(id));
        let capturas = galeria.pagina_capturas().to_vec();
        let tarefa = self.runtime.spawn_blocking(move || {
            capturas
                .into_iter()
                .filter_map(|c| Some((c.id.clone(), c.previa().ok()?)))
                .collect::<HashMap<_, _>>()
        });
        cx.spawn(async move |tela, cx| {
            let miniaturas = tarefa.await.unwrap_or_default();
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.perfil_tela;
                if painel.geracao == geracao && painel.galeria.consulta == consulta {
                    painel.galeria.miniaturas.extend(miniaturas);
                    painel.galeria.carregando = false;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn alternar_galeria_perfil(&mut self, cx: &mut Context<Self>) {
        if self.pagina != Pagina::Perfil(None) {
            return;
        }
        self.perfil_tela.galeria.todas = !self.perfil_tela.galeria.todas;
        if self.perfil_tela.galeria.todas || self.perfil_tela.edicao.is_some() {
            self.carregar_catalogo_capturas(cx);
        } else {
            let galeria = &mut self.perfil_tela.galeria;
            galeria.consulta += 1;
            galeria.carregando = false;
            galeria.miniaturas.clear();
            cx.notify();
        }
    }

    pub(super) fn capturas_perfil(
        &self,
        dados: &PerfilSocialLauncherApi,
        compacto: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let proprio = self.pagina == Pagina::Perfil(None);
        let galeria = &self.perfil_tela.galeria;
        let edicao = self.perfil_tela.edicao.as_ref();
        let publicadas = || {
            dados.capturas_favoritas.iter().map(|c| CapturaVisivel {
                id: c.id.clone(),
                nome: c.nome.clone(),
                instancia: c.instancia_nome.clone(),
                data: c.criada_em.clone(),
                imagem: imagem_publica(&c.imagem_url),
            })
        };
        let local = |c: &midia::Captura| CapturaVisivel {
            id: c.id.clone(),
            nome: c.nome.clone(),
            instancia: c.instancia_nome.clone(),
            data: c
                .criada_em
                .map(chrono::DateTime::<chrono::Utc>::from)
                .map(|d| d.to_rfc3339()),
            imagem: galeria.miniaturas.get(&c.id).cloned().map(img),
        };
        let expandidas = proprio && galeria.todas;
        let visiveis: Vec<_> = if expandidas {
            galeria.pagina_capturas().iter().map(local).collect()
        } else if let Some(edicao) = edicao {
            edicao
                .escolhidas
                .iter()
                .filter_map(|id| {
                    publicadas()
                        .find(|c| &c.id == id)
                        .or_else(|| galeria.capturas.iter().find(|c| &c.id == id).map(local))
                })
                .collect()
        } else {
            publicadas().collect()
        };
        let pagina = galeria.pagina;
        let paginas = galeria.capturas.len().div_ceil(midia::TAMANHO_PAGINA);
        painel().p_4().flex().flex_col().gap_3().bg(rgb(0x121212))
            .child(
                div().flex().justify_between().items_center()
                    .when(edicao.is_some(), |barra| barra.pr_10())
                    .child(div().text_xl().font_weight(FontWeight::BOLD)
                        .child(if expandidas { "Capturas" } else { "Capturas favoritas" }))
                    .when(proprio, |barra| barra.child(
                        acao("alternar-galeria-perfil", if expandidas { "Ver favoritas" } else { "Ver todas" }, "chevronDireita")
                            .on_click(cx.listener(|tela, _, _, cx| tela.alternar_galeria_perfil(cx))),
                    )),
            )
            .children(edicao.map(|edicao| {
                let locais = galeria.pagina_capturas().iter()
                    .filter(|c| !dados.capturas_favoritas.iter().any(|p| p.id == c.id))
                    .map(local);
                div().flex().flex_col().gap_2()
                    .child(div().text_xs().child("Escolha até 3 capturas"))
                    .child(div().flex().flex_wrap().gap_2().children(publicadas().chain(locais).map(|c| {
                        let ordem = edicao.escolhidas.iter().position(|i| i == &c.id);
                        opcao("captura-perfil", &c.id, &c.nome, ordem)
                            .w(px(210.)).flex_col().items_start().gap_1()
                            .children(c.imagem.map(|img| img.w_full().h(px(105.)).object_fit(ObjectFit::Cover)))
                            .child(div().text_xs().child(c.instancia))
                            .on_click(cx.listener(move |tela, _, _, cx| {
                                if let Some(edicao) = tela.perfil_tela.edicao.as_mut().filter(|e| !e.salvando) {
                                    Edicao::alternar(&mut edicao.escolhidas, &c.id, 3);
                                    cx.notify();
                                }
                            }))
                    })))
            }))
            .when(galeria.carregando && (expandidas || edicao.is_some()), |area| {
                area.child(div().text_xs().child("Carregando capturas..."))
            })
            .when(visiveis.is_empty() && !galeria.carregando, |area| area.child(
                div().min_h(px(180.)).p_6().border_1().border_color(rgba(0xffffff20)).flex().flex_col()
                    .items_center().justify_center().gap_2().text_center()
                    .child(div().text_sm().font_weight(FontWeight::BOLD).child("Nenhuma captura encontrada"))
                    .child(div().text_xs().text_color(rgba(0xffffff88)).child(if proprio {
                        "As imagens salvas na pasta screenshots das suas instâncias aparecerão aqui."
                    } else {
                        "Este jogador ainda não publicou capturas favoritas."
                    })),
            ))
            .children(mosaico(visiveis, compacto))
            .when(paginas > 1 && (expandidas || edicao.is_some()), |area| {
                area.child(
                    div().flex().gap_2().items_center()
                        .when(pagina > 0, |a| a.child(
                            acao("capturas-anterior", "Anterior", "chevronEsquerda").on_click(
                                cx.listener(move |tela, _, _, cx| tela.pagina_capturas_perfil(pagina - 1, cx)),
                            ),
                        ))
                        .child(div().text_xs().child(format!("{} / {paginas} · {} capturas", pagina + 1, galeria.capturas.len())))
                        .when(pagina + 1 < paginas, |a| a.child(
                            acao("capturas-proxima", "Próxima", "chevronDireita").on_click(
                                cx.listener(move |tela, _, _, cx| tela.pagina_capturas_perfil(pagina + 1, cx)),
                            ),
                        )),
                )
            })
    }
}

fn mosaico(capturas: Vec<CapturaVisivel>, compacto: bool) -> Vec<Div> {
    let mut capturas = capturas.into_iter();
    let mut linhas = Vec::new();
    while let Some(primeira) = capturas.next() {
        let outras: Vec<_> = capturas
            .by_ref()
            .take(2)
            .map(CapturaVisivel::card)
            .collect();
        let coluna = div()
            .flex()
            .gap_2()
            .min_w_0()
            .when(compacto, |c| c.flex_row().h(px(160.)))
            .when(!compacto, |c| c.flex_col().flex_1())
            .children(
                outras
                    .into_iter()
                    .map(|card| div().flex_1().min_h_0().min_w_0().child(card)),
            );
        linhas.push(
            div()
                .flex()
                .gap_2()
                .when(compacto, |linha| linha.flex_col())
                .when(!compacto, |linha| linha.h(px(390.)))
                .child(
                    div()
                        .when(compacto, |cartao| cartao.h(px(250.)))
                        .when(!compacto, |cartao| cartao.w(gpui::relative(0.63)))
                        .child(primeira.card()),
                )
                .child(coluna),
        );
    }
    linhas
}
