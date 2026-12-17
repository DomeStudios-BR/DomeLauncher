use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, AppContext, Context, Entity, FontWeight, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, RenderImage, ScrollHandle, StatefulInteractiveElement,
    Styled, StyledImage, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};
use serde::Deserialize;

use crate::{
    aplicacao::mods_conteudo::{self, FiltrosBuscaOnline},
    comandos::social_launcher::modpacks_dome,
    dome_social::api_publica,
    favoritos::ProjetoFavorito,
    launcher::ModPlatform,
};

use super::{
    assets,
    componentes::{acao, icone, painel},
    favoritos::item_do_resultado,
    filtros_catalogo::{correspondem, ORDENACOES},
    projeto::formatar_total,
    Launcher, Pagina,
};

mod contagens;
mod entrada;
mod filtros;
mod servidores;

const PAGINA: usize = 20;
// Cabeçalho, descrição de duas linhas, rodapé e espaçamento interno.
const ALTURA_CARTAO: gpui::Pixels = px(202.);
type ResultadosPagina = Result<Vec<Option<Resultado>>, String>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fonte {
    Modrinth,
    CurseForge,
    Dome,
}

impl Fonte {
    const TODAS: [Self; 3] = [Self::Modrinth, Self::CurseForge, Self::Dome];

    fn indice(self) -> usize {
        match self {
            Self::Modrinth => 0,
            Self::CurseForge => 1,
            Self::Dome => 2,
        }
    }

    fn rotulo(self) -> &'static str {
        match self {
            Self::Modrinth => "Modrinth",
            Self::CurseForge => "CurseForge",
            Self::Dome => "Dome (beta)",
        }
    }
}

#[derive(Clone)]
struct Resultado {
    novo: bool,
    projeto: ProjetoFavorito,
    outras_fontes: Vec<ProjetoFavorito>,
    seguidores: u64,
    lancamento: Option<String>,
}

#[derive(Default)]
struct LinhasCatalogo {
    limites: Vec<gpui::Bounds<gpui::Pixels>>,
    colunas: usize,
}

impl LinhasCatalogo {
    // Mantenha uma linha extra pronta em cada lado da área visível.
    fn espaco_fora_da_tela(
        &self,
        indice: usize,
        colunas: usize,
        topo: gpui::Pixels,
        altura: gpui::Pixels,
    ) -> Option<gpui::Pixels> {
        if self.colunas != colunas || altura <= px(0.) {
            return None;
        }
        let margem = px(320.);
        let fim = topo + altura + margem;
        if let Some(linha) = self.limites.get(indice) {
            return (linha.bottom() < topo - margem || linha.top() > fim)
                .then_some(linha.size.height);
        }
        // Na paginação, só meça as primeiras linhas novas. A altura provisória
        // das demais é substituída antes de entrarem na área visível.
        let ultima = self.limites.last()?;
        let distancia = indice - self.limites.len();
        (ultima.bottom() + ultima.size.height * distancia as f32 > fim)
            .then_some(ultima.size.height)
    }
}

pub(super) struct Explorar {
    servidores: servidores::ExplorarServidores,
    busca: Entity<InputState>,
    pub(super) tipo: &'static str,
    filtros: filtros::Filtros,
    pub(super) posicao: ScrollHandle,
    offsets: [u32; 3],
    mais: [bool; 3],
    carregando: bool,
    erros: Vec<String>,
    consulta: u64,
    geracao_busca: u64,
    desatualizado: bool,
    entrada: entrada::Entrada,
    linhas: Rc<RefCell<LinhasCatalogo>>,
    resultados: Vec<Resultado>,
    revisao_contagens: u64,
    contagens: HashMap<String, u64>,
    pendentes: std::collections::HashSet<String>,
    icones: HashMap<String, Arc<RenderImage>>,
}

impl Explorar {
    pub fn novo(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        let busca = cx.new(|cx| {
            InputState::new(janela, cx)
                .placeholder("Pesquisar modpacks, mods, textures, shaders...")
        });
        cx.subscribe(&busca, |tela, _, evento, cx| match evento {
            InputEvent::PressEnter { .. } => tela.buscar_projetos(cx),
            InputEvent::Change => tela.agendar_catalogo(cx),
            _ => {}
        })
        .detach();
        Self {
            servidores: servidores::ExplorarServidores::novo(janela, cx),
            busca,
            tipo: "modpack",
            filtros: filtros::Filtros::novo(janela, cx),
            posicao: ScrollHandle::new(),
            offsets: [0; 3],
            mais: [false; 3],
            carregando: false,
            erros: Vec::new(),
            consulta: 0,
            geracao_busca: 0,
            desatualizado: false,
            entrada: Default::default(),
            linhas: Default::default(),
            resultados: Vec::new(),
            revisao_contagens: 0,
            contagens: Default::default(),
            pendentes: Default::default(),
            icones: HashMap::new(),
        }
    }

    pub(super) fn tem_catalogo_projetos(&self) -> bool {
        self.tipo != "server"
    }

    pub fn sem_resultados(&self) -> bool {
        self.consulta == 0 || self.desatualizado
    }
}

impl Launcher {
    pub(super) fn invalidar_catalogo_dome(&mut self, cx: &mut Context<Self>) {
        self.explorar.desatualizado = true;
        self.atualizar_busca_explorar(cx);
    }

    pub(super) fn atualizar_busca_explorar(&mut self, cx: &mut Context<Self>) {
        if self.pagina != Pagina::Explorar {
            self.explorar.servidores.ocultar();
        } else if self.explorar.tipo == "server" {
            self.consultar_servidores(cx);
        } else if self.explorar.sem_resultados() {
            self.buscar_projetos(cx);
        } else {
            self.consultar_contagens_explorar(cx);
        }
    }

    fn agendar_catalogo(&mut self, cx: &mut Context<Self>) {
        self.explorar.consulta += 1;
        let consulta = self.explorar.consulta;
        self.explorar.carregando = true;
        cx.spawn(async move |tela, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(250))
                .await;
            let _ = tela.update(cx, |tela, cx| {
                if tela.explorar.consulta == consulta {
                    tela.buscar_projetos(cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn buscar_projetos(&mut self, cx: &mut Context<Self>) {
        if !self.explorar.tem_catalogo_projetos() {
            return;
        }
        self.explorar.offsets = [0; 3];
        self.explorar.mais = self.explorar.filtros.fontes_consultadas(self.explorar.tipo);
        self.explorar.geracao_busca += 1;
        self.explorar.resultados.clear();
        for (_, imagem) in self.explorar.icones.drain() {
            cx.drop_image(imagem, None);
        }
        self.atualizar_contagens_explorar(cx);
        self.explorar.linhas.borrow_mut().limites.clear();
        self.explorar.erros.clear();
        self.explorar
            .posicao
            .set_offset(gpui::point(px(0.), px(0.)));
        self.explorar.desatualizado = false;
        self.consultar_pagina_catalogo(cx);
    }

    pub(super) fn carregar_mais_projetos(&mut self, cx: &mut Context<Self>) {
        if self.explorar.tem_catalogo_projetos()
            && !self.explorar.carregando
            && self.explorar.mais.contains(&true)
        {
            self.consultar_pagina_catalogo(cx);
        }
    }

    fn consultar_pagina_catalogo(&mut self, cx: &mut Context<Self>) {
        self.explorar.consulta += 1;
        self.explorar.carregando = true;
        let consulta = self.explorar.consulta;
        let busca = self.explorar.busca.read(cx).value().trim().to_owned();
        let tipo = self.explorar.tipo;
        let geracao_busca = self.explorar.geracao_busca;
        let limite = if self.explorar.mais.iter().filter(|ativo| **ativo).count() > 1 {
            50
        } else {
            PAGINA
        };
        let pedidos: Vec<_> = Fonte::TODAS
            .into_iter()
            .filter(|fonte| self.explorar.mais[fonte.indice()])
            .map(|fonte| {
                (
                    fonte,
                    self.explorar.filtros.parametros(
                        fonte,
                        tipo,
                        self.explorar.offsets[fonte.indice()],
                        limite,
                    ),
                )
            })
            .collect();
        let tarefa = self.runtime.spawn(async move {
            futures::future::join_all(pedidos.into_iter().map(|(fonte, parametros)| {
                let busca = busca.clone();
                async move {
                    (
                        fonte,
                        consultar_catalogo(busca, fonte, tipo, parametros).await,
                    )
                }
            }))
            .await
        });
        cx.spawn(async move |tela, cx| {
            let resposta = tarefa.await;
            let resultado = tela.update(cx, |tela, cx| {
                let explorar = &mut tela.explorar;
                if explorar.consulta != consulta || explorar.tipo != tipo {
                    return None;
                }
                explorar.carregando = false;
                let imagens = match resposta {
                    Ok(paginas) => explorar.anexar_paginas(paginas),
                    Err(erro) => {
                        explorar.mais = [false; 3];
                        explorar.erros.push(erro.to_string());
                        Vec::new()
                    }
                };
                tela.consultar_contagens_explorar(cx);
                cx.notify();
                Some((
                    assets::carregador_miniaturas(tela.runtime.clone(), 128),
                    imagens,
                ))
            });
            let Ok(Some((carregar, imagens))) = resultado else {
                return;
            };
            use futures::StreamExt;
            #[cfg(all(target_os = "linux", target_env = "gnu"))]
            let lote_grande = imagens.len() >= 6;
            let mut imagens = futures::stream::iter(imagens)
                .map(carregar)
                .buffer_unordered(6)
                .ready_chunks(6);
            while let Some(lote) = imagens.next().await {
                let ativo = tela.update(cx, |tela, cx| {
                    if tela.explorar.tipo != tipo || tela.explorar.geracao_busca != geracao_busca {
                        return false;
                    }
                    let mut mudou = false;
                    for (chave, imagem) in lote.into_iter().flatten() {
                        let Some(imagem) = imagem else { continue };
                        if let Some(anterior) = tela.explorar.icones.insert(chave, imagem) {
                            cx.drop_image(anterior, None);
                        }
                        mudou = true;
                    }
                    if mudou && tela.pagina == Pagina::Explorar {
                        cx.notify();
                    }
                    true
                });
                if !matches!(ativo, Ok(true)) {
                    break;
                }
            }
            #[cfg(all(target_os = "linux", target_env = "gnu"))]
            if lote_grande {
                cx.background_executor()
                    .spawn(async { crate::interface::memoria_linux::devolver_blocos_livres() })
                    .detach();
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn render_explorar(
        &self,
        largura: gpui::Pixels,
        janela: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.explorar.tipo == "server" {
            return self
                .render_servidores(largura, janela, cx)
                .into_any_element();
        }
        let projetos = &self.explorar.resultados;
        let colunas = if largura >= px(1536.) {
            3
        } else if largura >= px(1024.) {
            2
        } else {
            1
        };
        let filtros = self.explorar.filtros.quantidade();
        let posicao = self.explorar.posicao.clone();
        let topo = posicao.bounds().top() - posicao.offset().y;
        let altura = posicao.bounds().size.height;
        let tempo = self.explorar.entrada.quadro();
        let medidas = self.explorar.linhas.clone();
        let linhas = medidas.borrow();
        let grade = div().flex().flex_col().gap_4().flex_shrink_0().children(
            projetos.chunks(colunas).enumerate().map(|(indice, linha)| {
                if let Some(h) = linhas.espaco_fora_da_tela(indice, colunas, topo, altura) {
                    return div().h(h).flex_shrink_0();
                }
                div()
                    .h(ALTURA_CARTAO)
                    .flex()
                    .gap_6()
                    .flex_shrink_0()
                    .children(linha.iter().enumerate().map(|(coluna, projeto)| {
                        let cartao = self.cartao_projeto(projeto, cx);
                        if projeto.novo {
                            entrada::subir(cartao, tempo, indice * colunas + coluna, janela)
                        } else {
                            cartao
                        }
                    }))
                    .children((linha.len()..colunas).map(|_| div().flex_1().min_w_0()))
            }),
        );
        drop(linhas);
        let grade = grade.on_children_prepainted(move |mut limites, janela, _| {
            let mut anteriores = medidas.borrow_mut();
            let offset = posicao.offset().y;
            for linha in &mut limites {
                linha.origin.y -= offset;
            }
            // Ao redimensionar, recalcule também as linhas fora da tela.
            if anteriores
                .limites
                .first()
                .zip(limites.first())
                .is_some_and(|(a, b)| {
                    a.size.width != b.size.width || (a.top() - b.top()).abs() > px(1.)
                })
            {
                anteriores.limites.clear();
                janela.request_animation_frame();
            } else {
                *anteriores = LinhasCatalogo { limites, colunas };
            }
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgba(0xffffff0d))
                    .px_2()
                    .py_2()
                    .child(
                        Input::new(&self.explorar.busca)
                            .appearance(false)
                            .h(px(40.))
                            .prefix(
                                div()
                                    .text_color(rgba(0xffffff33))
                                    .child(icone("pesquisar", 20.)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .items_center()
                    .justify_between()
                    .child(self.abas_explorar(cx))
                    .child(self.acoes_filtros_catalogo(filtros, cx)),
            )
            .when(self.explorar.filtros.abertos, |area| {
                area.child(self.render_filtros_catalogo(cx))
            })
            .children(
                self.explorar
                    .erros
                    .iter()
                    .map(|erro| painel().p_3().text_sm().child(erro.clone())),
            )
            .when(!projetos.is_empty(), |area| area.child(grade))
            .when(self.explorar.carregando, |area| {
                area.child(entrada::esqueletos(colunas, !projetos.is_empty()))
            })
            .when(!self.explorar.carregando && projetos.is_empty(), |area| {
                area.child(painel().p_4().child("Nenhum projeto encontrado."))
            })
            .when(
                !self.explorar.carregando && self.explorar.mais.contains(&true),
                |area| {
                    area.child(div().flex().justify_center().child(
                        acao("mais-projetos", "Carregar mais", "chevronBaixo").on_click(
                            cx.listener(|tela, _, _, cx| tela.carregar_mais_projetos(cx)),
                        ),
                    ))
                },
            )
            .into_any_element()
    }

    fn abas_explorar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let abas = [
            ("modpack", "Modpacks", "pacote"),
            ("mod", "Mods", "pacote"),
            ("resourcepack", "Textures", "imagem"),
            ("shader", "Shaders", "brilho"),
            ("server", "Servidores", "globo"),
        ];
        let cor = self.acento();
        div()
            .flex()
            .flex_wrap()
            .p_1()
            .border_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgba(0xffffff0d))
            .children(abas.into_iter().map(|(tipo, rotulo, figura)| {
                div()
                    .id(tipo)
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .px_3()
                    .py_1p5()
                    .text_size(px(13.))
                    .line_height(px(17.))
                    .font_weight(FontWeight::BOLD)
                    .map(|b| {
                        if self.explorar.tipo == tipo {
                            b.bg(cor.normal()).text_color(rgb(0x000000))
                        } else {
                            b.text_color(rgba(0xffffff66))
                                .hover(|b| b.text_color(rgb(0xffffff)))
                        }
                    })
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .on_click(cx.listener(move |tela, _, _, cx| {
                        if tela.explorar.tipo == tipo {
                            if tela.explorar.filtros.tem_categorias() {
                                tela.explorar.filtros.mudar_tipo(tipo);
                                tela.buscar_projetos(cx);
                            }
                            return;
                        }
                        let veio_dos_servidores = tela.explorar.tipo == "server";
                        tela.explorar.tipo = tipo;
                        tela.explorar.filtros.mudar_tipo(tipo);
                        if tipo == "server" {
                            tela.explorar.consulta += 1;
                            tela.consultar_servidores(cx);
                            return;
                        }
                        if veio_dos_servidores {
                            tela.explorar.servidores.ocultar();
                        }
                        tela.carregar_categorias_catalogo(cx);
                        tela.buscar_projetos(cx);
                    }))
                    .child(icone(figura, 14.))
                    .child(rotulo)
            }))
    }

    fn cartao_projeto(
        &self,
        item: &Resultado,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let projeto = &item.projeto;
        let chave = projeto.chave();
        let locais = self.projetos_favoritos();
        let favorito = item
            .variantes()
            .find(|p| locais.iter().any(|f| f.source == p.source && f.id == p.id))
            .unwrap_or(projeto);
        let total = item.total_favoritos(&self.explorar.contagens, locais);
        let rota = Pagina::Projeto(Box::new(projeto.clone()));
        painel()
            .id(gpui::SharedString::from(chave.clone()))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .py_3()
            .cursor_pointer()
            .hover(|estilo| estilo.border_color(rgba(0xffffff33)))
            .on_click(cx.listener(move |tela, _, _, cx| tela.navegar(rota.clone(), cx)))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(
                        div()
                            .size(px(56.))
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
                                    .child(
                                        super::componentes::texto_externo(&projeto.title)
                                            .into_owned(),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .mb_1()
                                    .text_xs()
                                    .text_color(rgba(0xffffff99))
                                    .truncate()
                                    .child(format!("por {}", projeto.author)),
                            )
                            .child(
                                div().w_full().flex().gap_2().flex_shrink_0().children(
                                    std::iter::once(projeto)
                                        .chain(&item.outras_fontes)
                                        .map(|p| etiqueta_fonte(&p.source)),
                                ),
                            ),
                    ),
            )
            .child(
                div()
                    .h(px(40.))
                    .overflow_hidden()
                    .line_height(px(20.))
                    .text_sm()
                    .text_color(rgba(0xffffff99))
                    .line_clamp(2)
                    .child(super::componentes::texto_externo(&projeto.description).into_owned()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgba(0xffffff0d))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_3()
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgba(0xffffff66))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .items_center()
                                    .child(icone("download", 12.))
                                    .child(formatar_total(item.downloads())),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .items_center()
                                    .id(gpui::SharedString::from(format!("contagem-{chave}")))
                                    .tooltip(move |janela, cx| {
                                        gpui_component::tooltip::Tooltip::new(format!(
                                            "{total} · Seguidores no Modrinth e favoritos no Dome"
                                        ))
                                        .build(janela, cx)
                                    })
                                    .child(
                                        div()
                                            .text_color(rgba(0xf472b699))
                                            .child(icone("coracao", 12.)),
                                    )
                                    .child(if total >= 1000 {
                                        format!("{:.1}K", total as f64 / 1000.)
                                    } else {
                                        total.to_string()
                                    }),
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
                    .child(self.botao_favorito_projeto(favorito.clone(), cx)),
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

impl Resultado {
    fn downloads(&self) -> u64 {
        std::iter::once(&self.projeto)
            .chain(&self.outras_fontes)
            .filter_map(|p| p.downloads)
            .fold(0, u64::saturating_add)
    }
}

impl Explorar {
    fn anexar_paginas(&mut self, paginas: Vec<(Fonte, ResultadosPagina)>) -> Vec<(String, String)> {
        let mut principais = [Vec::new(), Vec::new(), Vec::new()];
        let mut complementos = [Vec::new(), Vec::new(), Vec::new()];
        for (fonte, resposta) in paginas {
            let i = fonte.indice();
            match resposta {
                Ok(itens) => {
                    self.mais[i] = itens.len() >= PAGINA;
                    self.offsets[i] += itens.len().min(PAGINA) as u32;
                    for (posicao, item) in itens.into_iter().enumerate() {
                        if let Some(item) = item {
                            if posicao < PAGINA {
                                principais[i].push(item);
                            } else if fonte != Fonte::Dome {
                                complementos[i].push(item);
                            }
                        }
                    }
                }
                Err(erro) => {
                    self.mais[i] = false;
                    self.erros.push(format!("{} · {erro}", fonte.rotulo()));
                }
            }
        }
        let mut novos = Vec::new();
        let tamanho = principais.iter().map(Vec::len).max().unwrap_or(0);
        for posicao in 0..tamanho {
            novos.extend(principais.iter().filter_map(|itens| itens.get(posicao)));
        }
        for (fonte, itens) in complementos.iter().take(2).enumerate() {
            novos.extend(itens.iter().filter(|item| {
                principais[1 - fonte]
                    .iter()
                    .any(|p| correspondem(&p.projeto, &item.projeto))
            }));
        }
        let anteriores = self.resultados.len();
        let mut imagens = Vec::new();
        for item in novos {
            let projeto = &item.projeto;
            let repetido = self.resultados.iter().any(|p| {
                std::iter::once(&p.projeto)
                    .chain(&p.outras_fontes)
                    .any(|p| p.chave() == projeto.chave())
            });
            if repetido {
                continue;
            }
            if !projeto.icon_url.is_empty() && !self.icones.contains_key(&projeto.chave()) {
                imagens.push((projeto.chave(), projeto.icon_url.clone()));
            }
            if let Some(atual) = self.resultados.iter_mut().find(|p| {
                p.outras_fontes.is_empty()
                    && projeto.source != "dome"
                    && p.projeto.source != "dome"
                    && correspondem(&p.projeto, projeto)
            }) {
                if projeto.source == "modrinth" {
                    let anterior = std::mem::replace(atual, item.clone());
                    atual.outras_fontes.push(anterior.projeto);
                } else {
                    atual.outras_fontes.push(projeto.clone());
                }
            } else {
                self.resultados.push(item.clone());
            }
        }
        self.entrada = Default::default();
        for (indice, item) in self.resultados.iter_mut().enumerate() {
            item.novo = indice >= anteriores;
        }
        if ORDENACOES[self.filtros.ordenacao].0 == "downloads" {
            self.resultados
                .sort_by_cached_key(|r| std::cmp::Reverse(r.downloads()));
        }
        imagens
    }
}

fn etiqueta_fonte(origem: &str) -> gpui::Div {
    let (fonte, cor, fundo) = match origem {
        "dome" => ("Dome", 0x7dd3fc, 0x38bdf81a),
        "modrinth" => ("Modrinth", 0x1bd96a, 0x1bd96a1a),
        _ => ("CurseForge", 0xf58a67, 0xf164361a),
    };
    div()
        .rounded_full()
        .flex_shrink_0()
        .border_1()
        .border_color(rgba((fundo & 0xffffff00) | 51))
        .px_2()
        .py_0p5()
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .bg(rgba(fundo))
        .text_color(rgb(cor))
        .child(fonte)
}

async fn consultar_catalogo(
    busca: String,
    fonte: Fonte,
    tipo: &str,
    filtros: FiltrosBuscaOnline,
) -> ResultadosPagina {
    let plataforma = match fonte {
        Fonte::Modrinth => Some(ModPlatform::Modrinth),
        Fonte::CurseForge => Some(ModPlatform::CurseForge),
        Fonte::Dome => None,
    };
    if plataforma.is_some() {
        return mods_conteudo::search_mods_online(
            busca,
            plataforma,
            Some(tipo.into()),
            Some(filtros),
        )
        .await
        .map(|lista| {
            lista
                .into_iter()
                .map(|item| {
                    if item.oculto_por_categoria {
                        return None;
                    }
                    Some(Resultado {
                        novo: false,
                        projeto: item_do_resultado(&item, tipo)?,
                        outras_fontes: Vec::new(),
                        seguidores: item.follows.unwrap_or(0),
                        lancamento: item.data_lancamento,
                    })
                })
                .collect()
        });
    }
    let dados = modpacks_dome::gerenciar_modpacks_dome(
        api_publica(),
        "buscar".into(),
        None,
        Some(serde_json::json!({
            "busca": busca,
            "minecraft": filtros.game_version.unwrap_or_default(),
            "loader": filtros.loader.unwrap_or_default(),
            "offset": filtros.offset.unwrap_or_default(),
            "limit": filtros.limit.unwrap_or(PAGINA as u32),
            "sort": filtros.sort.unwrap_or_default(),
        })),
    )
    .await?;
    let lista: Vec<ResultadoDome> =
        serde_json::from_value(dados).map_err(|erro| erro.to_string())?;
    Ok(lista
        .into_iter()
        .map(|item| {
            Some(Resultado {
                novo: false,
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
                outras_fontes: Vec::new(),
                seguidores: item.follows.unwrap_or_default(),
                lancamento: item.date_created,
            })
        })
        .collect())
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

#[cfg(test)]
mod testes_linhas_catalogo {
    use super::*;
    use gpui::{point, size, Bounds};

    #[test]
    fn preserva_alturas_e_renderiza_a_vizinhanca_da_tela() {
        let linhas = LinhasCatalogo {
            colunas: 3,
            limites: [(200., 249.), (465., 271.), (752., 230.), (1800., 276.)]
                .map(|(y, h)| Bounds::new(point(px(0.), px(y)), size(px(1500.), px(h))))
                .to_vec(),
        };
        let espaco = |i, colunas| linhas.espaco_fora_da_tela(i, colunas, px(800.), px(600.));
        assert_eq!(espaco(0, 3), Some(px(249.)));
        assert_eq!(espaco(1, 3), None);
        assert_eq!(espaco(2, 3), None);
        assert_eq!(espaco(3, 3), Some(px(276.)));
        assert_eq!(espaco(0, 2), None);
        assert_eq!(espaco(4, 3), Some(px(276.)));
        assert_eq!(linhas.espaco_fora_da_tela(4, 3, px(1800.), px(600.)), None);
        assert_eq!(linhas.espaco_fora_da_tela(4, 3, px(0.), px(0.)), None);
    }
}
