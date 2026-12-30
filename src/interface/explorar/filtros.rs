use std::collections::{HashMap, HashSet};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Div, Entity, FontWeight, InteractiveElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};

use crate::{
    aplicacao::{
        instancias_basicas::get_minecraft_versions,
        mods_conteudo::{listar_categorias_busca_online, CategoriaBuscaOnline, FiltrosBuscaOnline},
    },
    interface::{
        componentes::{base_acao, icone},
        filtros_catalogo::ORDENACOES,
        rolagem,
    },
};

use super::{Fonte, Launcher};

const LOADERS: [(&str, &str); 4] = [
    ("fabric", "Fabric"),
    ("forge", "Forge"),
    ("neoforge", "NeoForge"),
    ("quilt", "Quilt"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Ordem,
    Categorias,
    Fonte,
    Minecraft,
    Loader,
}

impl Menu {
    fn rotulo(self) -> &'static str {
        match self {
            Self::Ordem => "Ordenar por",
            Self::Categorias => "Categorias",
            Self::Fonte => "Fonte",
            Self::Minecraft => "Minecraft",
            Self::Loader => "Modloader",
        }
    }
}

pub(super) struct Filtros {
    pub(super) abertos: bool,
    pub(super) ordenacao: usize,
    fontes: [bool; 3],
    loader: Option<&'static str>,
    minecraft: Option<String>,
    busca_versao: Entity<InputState>,
    menu: Option<Menu>,
    versoes: Option<Result<Vec<String>, String>>,
    carregando_versoes: bool,

    categorias: HashMap<&'static str, Option<Result<Vec<CategoriaBuscaOnline>, String>>>,
    inclui: HashSet<String>,
    nega: HashSet<String>,
}

impl Filtros {
    pub(super) fn novo(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        let busca_versao = cx.new(|cx| InputState::new(janela, cx).placeholder("Todas as versões"));
        cx.subscribe(&busca_versao, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self {
            abertos: false,
            ordenacao: 0,
            fontes: [false; 3],
            loader: None,
            minecraft: None,
            busca_versao,
            menu: None,
            versoes: None,
            carregando_versoes: false,

            categorias: HashMap::new(),
            inclui: HashSet::new(),
            nega: HashSet::new(),
        }
    }

    pub(super) fn quantidade(&self) -> usize {
        self.fontes.iter().filter(|fonte| **fonte).count()
            + self.inclui.len()
            + self.nega.len()
            + usize::from(self.loader.is_some())
            + usize::from(self.minecraft.is_some())
            + usize::from(self.ordenacao > 0)
    }

    pub(super) fn mudar_tipo(&mut self, tipo: &str) {
        if tipo != "modpack" {
            self.fontes[Fonte::Dome.indice()] = false;
        }
        if !usa_loader(tipo) {
            self.loader = None;
        }
        self.limpar_categorias();
    }

    pub(super) fn tem_categorias(&self) -> bool {
        !self.inclui.is_empty() || !self.nega.is_empty()
    }

    fn limpar_categorias(&mut self) {
        self.inclui.clear();
        self.nega.clear();
        self.menu = None;
    }

    fn categorias(&self, tipo: &str) -> &[CategoriaBuscaOnline] {
        self.categorias
            .get(tipo)
            .and_then(|c| c.as_ref())
            .and_then(|c| c.as_ref().ok())
            .map_or(&[], Vec::as_slice)
    }

    fn fonte_disponivel(&self, fonte: Fonte, tipo: &str) -> bool {
        (tipo == "modpack" || fonte != Fonte::Dome)
            && (self.fontes == [false; 3] || self.fontes[fonte.indice()])
    }

    pub(super) fn fontes_consultadas(&self, tipo: &str) -> [bool; 3] {
        Fonte::TODAS.map(|fonte| {
            self.fonte_disponivel(fonte, tipo)
                && (self.inclui.is_empty() && self.nega.is_empty()
                    || self.categorias(tipo).iter().any(|categoria| {
                        tem_categoria(fonte, categoria)
                            && (self.inclui.contains(&categoria.id)
                                || self.nega.contains(&categoria.id))
                    }))
        })
    }

    pub(super) fn parametros(
        &self,
        fonte: Fonte,
        tipo: &str,
        offset: u32,
        limite: usize,
    ) -> FiltrosBuscaOnline {
        let mut parametros = FiltrosBuscaOnline {
            game_version: self.minecraft.clone(),
            loader: self.loader.map(str::to_owned),
            sort: Some(ORDENACOES[self.ordenacao].0.into()),
            offset: Some(offset),
            limit: Some(limite as u32),
            ..Default::default()
        };
        for categoria in self.categorias(tipo) {
            let (modrinth, curseforge) = if self.inclui.contains(&categoria.id) {
                (
                    &mut parametros.categorias_modrinth,
                    &mut parametros.categorias_curseforge,
                )
            } else if self.nega.contains(&categoria.id) {
                (
                    &mut parametros.categorias_negadas_modrinth,
                    &mut parametros.categorias_negadas_curseforge,
                )
            } else {
                continue;
            };
            match fonte {
                Fonte::Modrinth => modrinth.extend(categoria.modrinth.clone()),
                Fonte::CurseForge => curseforge.extend(categoria.curseforge),
                Fonte::Dome => {}
            }
        }
        parametros
    }
}

fn usa_loader(tipo: &str) -> bool {
    matches!(tipo, "mod" | "modpack")
}

fn tem_categoria(fonte: Fonte, categoria: &CategoriaBuscaOnline) -> bool {
    match fonte {
        Fonte::Modrinth => categoria.modrinth.is_some(),
        Fonte::CurseForge => categoria.curseforge.is_some(),
        Fonte::Dome => false,
    }
}

impl Launcher {
    pub(super) fn carregar_categorias_catalogo(&mut self, cx: &mut Context<Self>) {
        let tipo = self.explorar.tipo;
        let filtros = &mut self.explorar.filtros;
        if !filtros.abertos
            || filtros
                .categorias
                .get(tipo)
                .is_some_and(|r| !matches!(r, Some(Err(_))))
        {
            return;
        }
        filtros.categorias.insert(tipo, None);
        let tarefa = self
            .runtime
            .spawn(listar_categorias_busca_online(Some(tipo.into())));
        cx.spawn(async move |tela, cx| {
            let resposta = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                tela.explorar
                    .filtros
                    .categorias
                    .insert(tipo, Some(resposta));
                cx.notify();
            });
        })
        .detach();
    }

    fn carregar_versoes_catalogo(&mut self, cx: &mut Context<Self>) {
        let filtros = &mut self.explorar.filtros;
        if filtros.carregando_versoes || matches!(filtros.versoes, Some(Ok(_))) {
            return;
        }
        filtros.carregando_versoes = true;
        let tarefa = self.runtime.spawn(get_minecraft_versions());
        cx.spawn(async move |tela, cx| {
            let resposta = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let filtros = &mut tela.explorar.filtros;
                filtros.carregando_versoes = false;
                filtros.versoes = Some(resposta.map(|manifesto| {
                    manifesto
                        .versions
                        .into_iter()
                        .filter(|versao| versao.r#type == "release")
                        .take(80)
                        .map(|versao| versao.id)
                        .collect()
                }));
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn acoes_filtros_catalogo(&self, quantidade: usize, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .when(quantidade > 0, |barra| {
                barra.child(
                    base_acao("limpar-filtros-explorar", "Limpar", "fechar")
                        .border_0()
                        .rounded_xl()
                        .px_2p5()
                        .bg(rgba(0))
                        .text_color(rgba(0xffffff66))
                        .hover(|d| d.bg(rgba(0xffffff0d)).text_color(rgb(0xffffff)))
                        .on_click(cx.listener(|tela, _, _, cx| {
                            let filtros = &mut tela.explorar.filtros;
                            filtros.ordenacao = 0;
                            filtros.fontes = [false; 3];
                            filtros.loader = None;
                            filtros.minecraft = None;
                            filtros.limpar_categorias();

                            tela.buscar_projetos(cx);
                        })),
                )
            })
            .child(
                base_acao("filtros-explorar", "Filtros", "configuracoes")
                    .gap_2()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgba(0xffffff0d))
                    .text_color(rgba(0xffffff80))
                    .hover(|b| b.text_color(rgb(0xffffff)))
                    .when(self.explorar.filtros.abertos || quantidade > 0, |botao| {
                        botao
                            .border_color(self.acento().fundo(77))
                            .bg(self.acento().fundo(26))
                            .text_color(self.acento().texto())
                    })
                    .when(quantidade > 0, |botao| {
                        botao.child(
                            div()
                                .rounded(px(4.))
                                .bg(self.acento().claro())
                                .px_1p5()
                                .py_0p5()
                                .text_size(px(9.))
                                .line_height(px(13.))
                                .text_color(rgb(0))
                                .child(quantidade.to_string()),
                        )
                    })
                    .on_click(cx.listener(|tela, _, _, cx| {
                        let filtros = &mut tela.explorar.filtros;
                        filtros.menu = None;
                        filtros.abertos = !filtros.abertos;
                        if filtros.abertos {
                            tela.carregar_categorias_catalogo(cx);
                            tela.carregar_versoes_catalogo(cx);
                        }
                        cx.notify();
                    })),
            )
    }

    pub(in crate::interface) fn fechar_filtro_explorar(&mut self, cx: &mut Context<Self>) -> bool {
        if self.explorar.filtros.menu.take().is_none() {
            return false;
        }
        cx.notify();
        true
    }

    pub(super) fn render_filtros_catalogo(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(px(16.))
            .border_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgba(0xffffff09))
            .child(div().flex().gap_3().children(
                [Menu::Ordem, Menu::Categorias, Menu::Fonte].map(|m| self.campo_catalogo(m, cx)),
            ))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .children([Menu::Minecraft, Menu::Loader].map(|m| self.campo_catalogo(m, cx))),
            )
    }

    fn campo_catalogo(&self, menu: Menu, cx: &mut Context<Self>) -> Div {
        let f = &self.explorar.filtros;
        let aberto = f.menu == Some(menu);
        let desativado = menu == Menu::Loader && !usa_loader(self.explorar.tipo);
        let titulo = f.resumo(menu);
        let seta = div()
            .flex_shrink_0()
            .text_color(rgba(0xffffff59))
            .child(icone(
                if aberto {
                    "chevronCima"
                } else {
                    "chevronBaixo"
                },
                14.,
            ));
        let controle = div()
            .id(menu.rotulo())
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .h(px(34.))
            .rounded_xl()
            .border_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgb(0x171717))
            .text_xs()
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(0xffffff))
            .when(desativado, |d| d.opacity(0.35).cursor_not_allowed())
            .when(!desativado, |d| {
                d.cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .when(aberto, |d| d.border_color(self.acento().fundo(128)))
                    .on_click(cx.listener(move |t, _, w, cx| {
                        let f = &mut t.explorar.filtros;
                        f.menu = (!aberto).then_some(menu);
                        if !aberto {
                            match menu {
                                Menu::Minecraft => {
                                    let dica = f.resumo(menu);
                                    f.busca_versao.update(cx, |campo, cx| {
                                        campo.set_value("", w, cx);
                                        campo.set_placeholder(dica, w, cx);
                                        campo.focus(w, cx);
                                    });
                                    t.carregar_versoes_catalogo(cx);
                                }
                                Menu::Categorias => t.carregar_categorias_catalogo(cx),
                                _ => {}
                            }
                        }
                        cx.notify();
                    }))
            })
            .child(div().flex_1().min_w_0().truncate().child(titulo))
            .child(seta);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1p5()
            .relative()
            .child(
                div()
                    .text_size(px(10.))
                    .line_height(px(15.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgba(0xffffff73))
                    .child(menu.rotulo()),
            )
            .child(controle)
            .when(aberto, |d| {
                let opcoes = self.opcoes_catalogo(menu, cx);
                let altura = if menu == Menu::Categorias { 256. } else { 208. };
                let lista = div()
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .rounded_xl()
                    .bg(rgb(0x171717))
                    .shadow_xl()
                    .p_1()
                    .child(rolagem::suave(
                        menu.rotulo(),
                        opcoes
                            .max_h(px(altura))
                            .text_xs()
                            .font_weight(FontWeight::BOLD),
                    ));
                d.child(gpui::deferred(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top_full()
                        // Inclua o botão no limite do menu para o clique de fechamento
                        // não reabrir o seletor depois do evento de clique externo.
                        .mt(px(-34.))
                        .when(menu != Menu::Minecraft, |d| d.pt(px(38.)))
                        .when(menu == Menu::Minecraft, |d| {
                            d.child(
                                div()
                                    .occlude()
                                    .flex()
                                    .items_center()
                                    .h(px(34.))
                                    .rounded_xl()
                                    .bg(rgb(0x171717))
                                    .border_1()
                                    .border_color(self.acento().fundo(128))
                                    .mb_1()
                                    .child(
                                        div().flex_1().min_w_0().child(
                                            Input::new(&f.busca_versao)
                                                .appearance(false)
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .id("fechar-versoes-explorar")
                                            .px_3()
                                            .cursor_pointer()
                                            .child(icone("chevronCima", 14.))
                                            .on_click(cx.listener(|t, _, _, cx| {
                                                t.fechar_filtro_explorar(cx);
                                            })),
                                    ),
                            )
                        })
                        .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                            t.fechar_filtro_explorar(cx);
                        }))
                        .child(lista.occlude()),
                ))
            })
    }

    fn opcoes_catalogo(&self, menu: Menu, cx: &mut Context<Self>) -> Div {
        let f = &self.explorar.filtros;
        let tipo = self.explorar.tipo;
        let area = div().flex().flex_col();
        match menu {
            Menu::Ordem => area.children(ORDENACOES.iter().enumerate().map(|(i, (_, nome))| {
                self.opcao_catalogo(nome, i == f.ordenacao)
                    .on_click(cx.listener(move |t, _, _, cx| {
                        t.explorar.filtros.ordenacao = i;
                        t.explorar.filtros.menu = None;
                        t.buscar_projetos(cx);
                    }))
            })),
            Menu::Loader => area.children(
                std::iter::once((None, "Todos os loaders"))
                    .chain(LOADERS.map(|(id, nome)| (Some(id), nome)))
                    .map(|(id, nome)| {
                        self.opcao_catalogo(nome, id == f.loader)
                            .on_click(cx.listener(move |t, _, _, cx| {
                                t.explorar.filtros.loader = id;
                                t.explorar.filtros.menu = None;
                                t.buscar_projetos(cx);
                            }))
                    }),
            ),
            Menu::Fonte => area.children(
                [Fonte::Dome, Fonte::Modrinth, Fonte::CurseForge]
                    .into_iter()
                    .filter(|fonte| tipo == "modpack" || *fonte != Fonte::Dome)
                    .map(|fonte| {
                        let ativo = f.fontes[fonte.indice()];
                        let cor = match fonte {
                            Fonte::Modrinth => 0x1bd96a,
                            Fonte::CurseForge => 0xfdba74,
                            Fonte::Dome => 0x7dd3fc,
                        };
                        div()
                            .id(fonte.rotulo())
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .rounded_lg()
                            .cursor_pointer()
                            .text_color(rgba(0xffffff99))
                            .hover(|d| d.bg(rgba(0xffffff0d)))
                            .when(ativo, |d| d.text_color(rgb(cor)).bg(rgba((cor << 8) | 26)))
                            .child(
                                div()
                                    .size(px(16.))
                                    .rounded(px(4.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .border_1()
                                    .border_color(if ativo { rgb(cor) } else { rgba(0xffffff33) })
                                    .when(ativo, |d| d.child(icone("checagem", 11.))),
                            )
                            .child(fonte.rotulo())
                            .on_click(cx.listener(move |t, _, _, cx| {
                                let f = &mut t.explorar.filtros;
                                f.fontes[fonte.indice()] = !ativo;
                                f.limpar_categorias();
                                f.menu = Some(Menu::Fonte);
                                t.buscar_projetos(cx);
                            }))
                    }),
            ),
            Menu::Minecraft => {
                let busca = f.busca_versao.read(cx).value().trim().to_lowercase();
                let lista = f
                    .versoes
                    .as_ref()
                    .and_then(|r| r.as_ref().ok())
                    .into_iter()
                    .flatten()
                    .filter(|v| v.to_lowercase().contains(&busca))
                    .collect::<Vec<_>>();
                area.when(f.carregando_versoes, |d| d.child("Carregando versões…"))
                    .children(f.versoes.as_ref().and_then(|r| r.as_ref().err()).cloned())
                    .when(!busca.is_empty() && lista.is_empty(), |d| {
                        d.child(
                            div()
                                .p_3()
                                .text_color(rgba(0xffffff66))
                                .child("Nenhuma versão encontrada."),
                        )
                    })
                    .children(
                        std::iter::once(None)
                            .chain(lista.into_iter().cloned().map(Some))
                            .map(|versao| {
                                self.opcao_catalogo(
                                    versao.as_deref().unwrap_or("Todas as versões"),
                                    f.minecraft == versao,
                                )
                                .on_click(cx.listener(
                                    move |t, _, _, cx| {
                                        t.explorar.filtros.minecraft = versao.clone();
                                        t.explorar.filtros.menu = None;
                                        t.buscar_projetos(cx);
                                    },
                                ))
                            }),
                    )
            }
            Menu::Categorias => self.categorias_catalogo(cx),
        }
    }

    fn opcao_catalogo(&self, nome: &str, ativo: bool) -> gpui::Stateful<Div> {
        div()
            .id(SharedString::from(format!("opcao-{nome}")))
            .flex_shrink_0()
            .px_3()
            .py_2()
            .rounded_lg()
            .cursor_pointer()
            .when(ativo, |d| {
                d.bg(self.acento().fundo(38))
                    .text_color(self.acento().texto())
            })
            .hover(|d| d.bg(rgba(0xffffff1a)))
            .child(nome.to_owned())
    }
    fn categorias_catalogo(&self, cx: &mut Context<Self>) -> Div {
        let f = &self.explorar.filtros;
        let tipo = self.explorar.tipo;
        let area = div().flex().flex_col();
        let categorias = match f.categorias.get(tipo) {
            Some(Some(Err(e))) => return area.child(e.clone()),
            Some(Some(Ok(itens))) => itens,
            _ => return area.child("Carregando categorias…"),
        };
        let mut categorias = categorias
            .iter()
            .filter(|c| {
                Fonte::TODAS
                    .into_iter()
                    .any(|fonte| f.fonte_disponivel(fonte, tipo) && tem_categoria(fonte, c))
            })
            .peekable();
        if categorias.peek().is_none() {
            return area.child("Nenhuma categoria disponível para esta fonte.");
        }
        area.when(f.tem_categorias(), |d| {
            d.child(
                self.opcao_catalogo("Limpar categorias", false)
                    .text_color(rgba(0xffffff73))
                    .on_click(cx.listener(|t, _, _, cx| {
                        t.explorar.filtros.inclui.clear();
                        t.explorar.filtros.nega.clear();
                        t.buscar_projetos(cx);
                    })),
            )
        })
        .children(categorias.map(|c| {
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .rounded_lg()
                .px_2()
                .py_1p5()
                .when(f.inclui.contains(&c.id), |d| d.bg(self.acento().fundo(20)))
                .when(f.nega.contains(&c.id), |d| d.bg(rgba(0xef444414)))
                .children([true, false].map(|incluir| {
                    let id = c.id.clone();
                    let atuais = if incluir { &f.inclui } else { &f.nega };
                    let ativo = atuais.contains(&id);
                    let habilitado = ativo || atuais.len() < 10;
                    let cor = if incluir {
                        self.acento().texto()
                    } else {
                        rgb(0xfca5a5)
                    };
                    let fundo = if incluir {
                        self.acento().fundo(38)
                    } else {
                        rgba(0xf8717126)
                    };
                    div()
                        .id(SharedString::from(format!("categoria-{incluir}-{id}")))
                        .size(px(24.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_md()
                        .border_1()
                        .border_color(rgba(0xffffff26))
                        .text_color(rgba(0xffffff4d))
                        .child(icone(if incluir { "checagem" } else { "fechar" }, 11.))
                        .tooltip(move |_, app| {
                            app.new(|_| {
                                crate::interface::componentes::Dica(match (incluir, habilitado) {
                                    (true, true) => "Incluir",
                                    (false, true) => "Negar",
                                    (true, false) => "Limite de 10 inclusões atingido",
                                    (false, false) => "Limite de 10 negações atingido",
                                })
                            })
                            .into()
                        })
                        .when(ativo, |d| d.text_color(cor).border_color(cor).bg(fundo))
                        .when(!habilitado, |d| d.cursor_not_allowed().opacity(0.25))
                        .when(habilitado, |d| {
                            d.cursor_pointer()
                                .hover(move |d| d.text_color(cor).border_color(cor))
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    let f = &mut t.explorar.filtros;
                                    let (atuais, opostas) = if incluir {
                                        (&mut f.inclui, &mut f.nega)
                                    } else {
                                        (&mut f.nega, &mut f.inclui)
                                    };
                                    if !atuais.remove(&id) {
                                        atuais.insert(id.clone());
                                        opostas.remove(&id);
                                    }
                                    t.buscar_projetos(cx);
                                }))
                        })
                }))
                .child(div().flex_1().min_w_0().truncate().child(c.nome.clone()))
        }))
    }
}

impl Filtros {
    fn resumo(&self, menu: Menu) -> String {
        match menu {
            Menu::Ordem => ORDENACOES[self.ordenacao].1.into(),
            Menu::Categorias => match (self.inclui.len(), self.nega.len()) {
                (0, 0) => "Todas as categorias".into(),
                (n, 0) => format!("{n} incluídas"),
                (0, n) => format!("{n} negadas"),
                (i, n) => format!("{i} incluídas • {n} negadas"),
            },
            Menu::Fonte => {
                let fontes: Vec<_> = Fonte::TODAS
                    .into_iter()
                    .filter(|f| self.fontes[f.indice()])
                    .collect();
                match fontes.as_slice() {
                    [] => "Todas as fontes".into(),
                    [f] => f.rotulo().into(),
                    _ => format!("{} fontes selecionadas", fontes.len()),
                }
            }
            Menu::Minecraft => self
                .minecraft
                .clone()
                .unwrap_or_else(|| "Todas as versões".into()),
            Menu::Loader => LOADERS
                .iter()
                .find(|(id, _)| Some(*id) == self.loader)
                .map_or("Todos os loaders", |(_, nome)| *nome)
                .into(),
        }
    }
}
