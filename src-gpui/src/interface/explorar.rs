use std::{collections::HashMap, sync::Arc};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, AppContext, Context, Entity, FontWeight, Image, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, StatefulInteractiveElement, Styled, StyledImage, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};
use serde::Deserialize;

use crate::{
    aplicacao::mods_conteudo, comandos::social_launcher::modpacks_dome, dome_social::api_publica,
    favoritos::ProjetoFavorito, launcher::ModPlatform,
};

use super::{
    assets,
    componentes::{acao, icone, painel},
    favoritos::item_do_resultado,
    projeto::formatar_total,
    Launcher, Pagina,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fonte {
    Todas,
    Modrinth,
    CurseForge,
    Dome,
}

struct Resultado {
    projeto: ProjetoFavorito,
    seguidores: u64,
    lancamento: Option<String>,
}

pub(super) struct Explorar {
    busca: Entity<InputState>,
    tipo: &'static str,
    fonte: Fonte,
    consulta: u64,
    desatualizado: bool,
    resultados: Option<Result<Vec<Resultado>, String>>,
    icones: HashMap<String, Arc<Image>>,
}

impl Explorar {
    pub fn novo(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        let busca = cx.new(|cx| InputState::new(janela, cx).placeholder("Buscar projetos..."));
        cx.subscribe(&busca, |tela, _, evento, cx| {
            if matches!(evento, InputEvent::PressEnter { .. }) {
                tela.buscar_projetos(cx);
            }
        })
        .detach();
        Self {
            busca,
            tipo: "modpack",
            fonte: Fonte::Todas,
            consulta: 0,
            desatualizado: false,
            resultados: None,
            icones: HashMap::new(),
        }
    }

    pub fn sem_resultados(&self) -> bool {
        self.consulta == 0 || self.desatualizado
    }
}

impl Launcher {
    pub(super) fn invalidar_catalogo_dome(&mut self, cx: &mut Context<Self>) {
        self.explorar.desatualizado = true;
        if self.pagina == Pagina::Explorar {
            self.buscar_projetos(cx);
        }
    }

    pub(super) fn buscar_projetos(&mut self, cx: &mut Context<Self>) {
        self.explorar.consulta += 1;
        self.explorar.desatualizado = false;
        let consulta = self.explorar.consulta;
        self.explorar.resultados = None;
        self.explorar.icones.clear();
        let busca = self.explorar.busca.read(cx).value().trim().to_owned();
        let fonte = self.explorar.fonte;
        let tipo = self.explorar.tipo;
        let tarefa = self.runtime.spawn(consultar_catalogo(busca, fonte, tipo));
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let imagens: Vec<_> = resultado
                .as_ref()
                .into_iter()
                .flatten()
                .filter(|item| !item.projeto.icon_url.is_empty())
                .map(|item| (item.projeto.chave(), item.projeto.icon_url.clone()))
                .collect();
            let executor = tela
                .update(cx, |tela, cx| {
                    if tela.explorar.consulta != consulta {
                        return None;
                    }
                    tela.explorar.resultados = Some(resultado);
                    cx.notify();
                    Some(tela.runtime.clone())
                })
                .ok()
                .flatten();
            let Some(executor) = executor else { return };
            use futures::StreamExt;
            let mut imagens = futures::stream::iter(imagens)
                .map(|(chave, url)| {
                    executor.spawn(async move { (chave, assets::baixar_imagem(&url).await) })
                })
                .buffer_unordered(6);
            while let Some(Ok((chave, imagem))) = imagens.next().await {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.explorar.consulta == consulta {
                        if let Some(imagem) = imagem {
                            tela.explorar.icones.insert(chave, imagem);
                            cx.notify();
                        }
                    }
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn render_explorar(
        &self,
        largura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let abas = [
            ("modpack", "Modpacks", "biblioteca"),
            ("mod", "Mods", "pacote"),
            ("resourcepack", "Resource Packs", "imagem"),
            ("shader", "Shaders", "brilho"),
        ];
        let fontes = [
            (Fonte::Todas, "Todas"),
            (Fonte::Modrinth, "Modrinth"),
            (Fonte::CurseForge, "CurseForge"),
            (Fonte::Dome, "Dome (beta)"),
        ];
        let resultados = match &self.explorar.resultados {
            Some(Ok(projetos)) if projetos.is_empty() => {
                painel().p_4().child("Nenhum projeto encontrado.")
            }
            Some(Ok(projetos)) => {
                let colunas = if largura >= px(1536.) {
                    3
                } else if largura >= px(1024.) {
                    2
                } else {
                    1
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .children(projetos.chunks(colunas).map(|linha| {
                        div()
                            .flex()
                            .gap_6()
                            .children(linha.iter().map(|projeto| self.cartao_projeto(projeto, cx)))
                            .children((linha.len()..colunas).map(|_| div().flex_1().min_w_0()))
                    }))
            }
            Some(Err(erro)) => painel().p_4().child(erro.clone()),
            None => painel().p_4().child("Buscando projetos…"),
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children(abas.into_iter().map(|(tipo, rotulo, icone)| {
                        acao(tipo, rotulo, icone)
                            .when(self.explorar.tipo == tipo, |botao| {
                                botao.text_color(rgb(0x6ee7b7))
                            })
                            .on_click(cx.listener(move |tela, _, _, cx| {
                                tela.explorar.tipo = tipo;
                                if tipo != "modpack" && tela.explorar.fonte == Fonte::Dome {
                                    tela.explorar.fonte = Fonte::Todas;
                                }
                                tela.buscar_projetos(cx);
                            }))
                    })),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(campo_busca(&self.explorar.busca))
                    .child(
                        acao("buscar-projeto", "Buscar", "pesquisar")
                            .on_click(cx.listener(|tela, _, _, cx| tela.buscar_projetos(cx))),
                    ),
            )
            .child(
                div().flex().gap_2().children(
                    fontes
                        .into_iter()
                        .filter(|(fonte, _)| {
                            self.explorar.tipo == "modpack" || *fonte != Fonte::Dome
                        })
                        .map(|(fonte, titulo)| {
                            div()
                                .id(titulo)
                                .px_3()
                                .py_2()
                                .text_sm()
                                .cursor_pointer()
                                .when(self.explorar.fonte == fonte, |opcao| {
                                    opcao.bg(rgb(0x10241d)).text_color(rgb(0x6ee7b7))
                                })
                                .child(titulo)
                                .on_click(cx.listener(move |tela, _, _, cx| {
                                    tela.explorar.fonte = fonte;
                                    tela.buscar_projetos(cx);
                                }))
                        }),
                ),
            )
            .child(resultados)
    }

    fn cartao_projeto(&self, item: &Resultado, cx: &mut Context<Self>) -> impl IntoElement {
        let projeto = &item.projeto;
        let chave = projeto.chave();
        let rota = Pagina::Projeto(Box::new(projeto.clone()));
        let (fonte, cor, fundo) = match projeto.source.as_str() {
            "dome" => ("Dome", 0x7dd3fc, 0x38bdf81a),
            "modrinth" => ("Modrinth", 0x1bd96a, 0x1bd96a1a),
            _ => ("CurseForge", 0xf58a67, 0xf164361a),
        };
        painel()
            .id(gpui::SharedString::from(chave.clone()))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .cursor_pointer()
            .hover(|estilo| estilo.border_color(rgba(0xffffff33)))
            .on_click(cx.listener(move |tela, _, _, cx| tela.navegar(rota.clone(), cx)))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(
                        div()
                            .size(px(64.))
                            .flex_shrink_0()
                            .rounded_2xl()
                            .overflow_hidden()
                            .bg(rgba(0x00000066))
                            .flex()
                            .items_center()
                            .justify_center()
                            .map(|area| match self.explorar.icones.get(&chave) {
                                Some(imagem) => area.child(
                                    img(imagem.clone()).size_full().object_fit(ObjectFit::Cover),
                                ),
                                None if projeto.tipo == "modpack" => area.child(
                                    img(assets::icone_dome())
                                        .size_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                                _ => area.child(icone("pacote", 22.)),
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .items_start()
                            .child(
                                div()
                                    .w_full()
                                    .text_lg()
                                    .font_weight(FontWeight::BOLD)
                                    .truncate()
                                    .child(projeto.title.clone()),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .mb_2()
                                    .text_xs()
                                    .text_color(rgba(0xffffff99))
                                    .truncate()
                                    .child(format!("por {}", projeto.author)),
                            )
                            .child(
                                div()
                                    .rounded_full()
                                    .px_2()
                                    .py_0p5()
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::BOLD)
                                    .bg(rgba(fundo))
                                    .text_color(rgb(cor))
                                    .child(fonte),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .text_color(rgba(0xffffff99))
                    .line_clamp(3)
                    .child(projeto.description.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgba(0xffffff0d))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_3()
                            .text_size(px(10.))
                            .text_color(rgba(0xffffff80))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .items_center()
                                    .child(icone("download", 12.))
                                    .child(formatar_total(projeto.downloads.unwrap_or(0))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .items_center()
                                    .child(icone("coracao", 12.))
                                    .child(formatar_total(item.seguidores)),
                            )
                            .children(
                                item.lancamento
                                    .as_deref()
                                    .and_then(|data| {
                                        chrono::DateTime::parse_from_rfc3339(data).ok()
                                    })
                                    .map(|data| data.format("%d/%m/%Y").to_string()),
                            ),
                    )
                    .child(self.botao_favorito_projeto(projeto.clone(), cx)),
            )
    }
}

#[derive(Deserialize)]
struct ResultadoDome {
    id: String,
    #[serde(alias = "name")]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(alias = "iconUrl")]
    icon_url: Option<String>,
    #[serde(default)]
    author: String,
    slug: Option<String>,
    #[serde(alias = "downloadCount", alias = "download_count")]
    downloads: Option<u64>,
    #[serde(alias = "date_published", alias = "dataLancamento")]
    date_created: Option<String>,
    follows: Option<u64>,
}

async fn consultar_catalogo(
    busca: String,
    fonte: Fonte,
    tipo: &str,
) -> Result<Vec<Resultado>, String> {
    let plataformas = async {
        let plataforma = match fonte {
            Fonte::Todas => None,
            Fonte::Modrinth => Some(ModPlatform::Modrinth),
            Fonte::CurseForge => Some(ModPlatform::CurseForge),
            Fonte::Dome => return Ok(Vec::new()),
        };
        mods_conteudo::search_mods_online(busca.clone(), plataforma, Some(tipo.to_owned()), None)
            .await
            .map(|lista| {
                lista
                    .into_iter()
                    .filter_map(|item| {
                        Some(Resultado {
                            projeto: item_do_resultado(&item, tipo)?,
                            seguidores: item.follows.unwrap_or(0),
                            lancamento: item.data_lancamento,
                        })
                    })
                    .collect::<Vec<_>>()
            })
    };
    let dome = async {
        if tipo != "modpack" || !matches!(fonte, Fonte::Todas | Fonte::Dome) {
            return Ok(Vec::new());
        }
        let dados = modpacks_dome::gerenciar_modpacks_dome(
            api_publica(),
            "buscar".into(),
            None,
            Some(serde_json::json!({"busca": busca})),
        )
        .await?;
        let lista: Vec<ResultadoDome> =
            serde_json::from_value(dados).map_err(|erro| erro.to_string())?;
        Ok(lista
            .into_iter()
            .map(|item| Resultado {
                projeto: ProjetoFavorito {
                    slug: item.slug.unwrap_or_else(|| item.id.clone()),
                    id: item.id,
                    source: "dome".into(),
                    title: item.title,
                    description: item.description,
                    icon_url: item.icon_url.unwrap_or_default(),
                    author: item.author,
                    tipo: "modpack".into(),
                    downloads: item.downloads,
                },
                seguidores: item.follows.unwrap_or_default(),
                lancamento: item.date_created,
            })
            .collect::<Vec<_>>())
    };
    let (plataformas, dome) = tokio::join!(plataformas, dome);
    match fonte {
        Fonte::Dome => dome,
        Fonte::Todas if tipo == "modpack" => match (plataformas, dome) {
            (Ok(mut plataformas), Ok(dome)) => {
                plataformas.extend(dome);
                Ok(plataformas)
            }
            (Ok(lista), Err(_)) | (Err(_), Ok(lista)) => Ok(lista),
            (Err(a), Err(b)) => Err(format!("{a}\n{b}")),
        },
        _ => plataformas,
    }
}

pub(super) fn campo_busca(estado: &Entity<InputState>) -> impl IntoElement {
    painel().flex_1().min_w_0().bg(rgb(0x1e1e1e)).child(
        Input::new(estado).appearance(false).prefix(
            div()
                .text_color(rgba(0xffffff7f))
                .child(icone("pesquisar", 15.)),
        ),
    )
}
