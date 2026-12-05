use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};

use crate::{
    aplicacao::mods_conteudo::ModSearchResult,
    favoritos::{Colecao, Edicao, GrupoFavoritos, ProjetoFavorito, ServicoFavoritos},
    launcher::ModPlatform,
};

use super::{
    componentes::{acao, icone, painel, Dica},
    explorar::campo_busca,
    Launcher, Pagina,
};

pub(super) struct Favoritos {
    servico: ServicoFavoritos,
    perfil: Option<String>,
    geracao: u64,
    colecao: Colecao,
    filtro: Entity<InputState>,
    nome_grupo: Entity<InputState>,
    tipo: &'static str,
    movendo: Option<String>,
    carregando: bool,
    sincronizando: bool,
    erro: Option<String>,
}

impl Favoritos {
    pub fn novo(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        let filtro = cx.new(|cx| InputState::new(janela, cx).placeholder("Buscar favoritos..."));
        cx.subscribe(&filtro, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self {
            servico: ServicoFavoritos::default(),
            perfil: None,
            geracao: 0,
            colecao: Colecao::default(),
            filtro,
            tipo: "todos",
            movendo: None,
            carregando: false,
            sincronizando: false,
            erro: None,
            nome_grupo: cx.new(|cx| InputState::new(janela, cx).placeholder("Nome do grupo")),
        }
    }
}

impl Launcher {
    pub(super) fn carregar_favoritos(&mut self, cx: &mut Context<Self>) {
        let perfil = self
            .social_dome
            .perfil
            .as_ref()
            .map(|perfil| perfil.perfil_id.clone());
        let tela = &mut self.favoritos;
        if tela.perfil == perfil && (tela.carregando || tela.sincronizando) {
            return;
        }
        if tela.perfil != perfil {
            tela.perfil = perfil.clone();
            tela.colecao = Colecao::default();
            tela.sincronizando = false;
            tela.movendo = None;
        }
        tela.geracao += 1;
        tela.carregando = true;
        tela.erro = None;
        let geracao = tela.geracao;
        let servico = tela.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.abrir(perfil).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                if tela.favoritos.geracao != geracao {
                    return;
                }
                tela.favoritos.carregando = false;
                match resultado {
                    Ok(colecao) => {
                        tela.favoritos.colecao = colecao;
                        tela.sincronizar_favoritos(cx);
                    }
                    Err(erro) => tela.favoritos.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn sincronizar_favoritos(&mut self, cx: &mut Context<Self>) {
        let Some(perfil) = self.favoritos.perfil.clone() else {
            return;
        };
        if self.favoritos.sincronizando {
            return;
        }
        self.favoritos.sincronizando = true;
        let geracao = self.favoritos.geracao;
        let (servico, social) = (
            self.favoritos.servico.clone(),
            self.social_dome.servico.clone(),
        );
        let tarefa = self
            .runtime
            .spawn(async move { servico.sincronizar(social, perfil).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                if tela.favoritos.geracao != geracao {
                    return;
                }
                tela.favoritos.sincronizando = false;
                match resultado {
                    Ok(colecao) => {
                        tela.favoritos.colecao = colecao;
                        tela.favoritos.erro = None;
                    }
                    Err(erro) => tela.favoritos.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn editar_favorito(&mut self, edicao: Edicao, cx: &mut Context<Self>) {
        if self.favoritos.carregando || self.favoritos.sincronizando {
            return;
        }
        self.favoritos.carregando = true;
        let geracao = self.favoritos.geracao;
        let perfil = self.favoritos.perfil.clone();
        let servico = self.favoritos.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.editar(perfil, edicao).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                if tela.favoritos.geracao != geracao {
                    return;
                }
                tela.favoritos.carregando = false;
                match resultado {
                    Ok(colecao) => {
                        tela.favoritos.colecao = colecao;
                        tela.favoritos.movendo = None;
                        tela.sincronizar_favoritos(cx);
                    }
                    Err(erro) => tela.mostrar_erro(erro, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn botao_favorito_projeto(
        &self,
        item: ProjetoFavorito,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let existe = self
            .favoritos
            .colecao
            .favoritos
            .iter()
            .any(|atual| atual.chave() == item.chave());
        let dica = if existe {
            "Remover dos favoritos"
        } else {
            "Adicionar aos favoritos"
        };
        div()
            .id(SharedString::from(format!("favoritar-{}", item.chave())))
            .size(px(36.))
            .rounded_xl()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(rgba(0xffffff0d))
            .text_color(rgba(0xffffff66))
            .hover(|estilo| estilo.bg(rgba(0xffffff1a)).text_color(rgba(0xffffffb3)))
            .when(existe, |botao| {
                botao.bg(rgba(0xec489933)).text_color(rgb(0xf472b6))
            })
            .child(icone("coracao", 16.))
            .tooltip(move |_, app| app.new(|_| Dica(dica)).into())
            .on_click(cx.listener(move |tela, _, _, cx| {
                cx.stop_propagation();
                tela.editar_favorito(Edicao::Favorito(item.clone(), !existe), cx)
            }))
    }

    pub(super) fn render_favoritos(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let estado = &self.favoritos;
        let filtro = estado.filtro.read(cx).value().trim().to_lowercase();
        let grupos = &estado.colecao.grupos;
        let itens: Vec<_> = estado
            .colecao
            .favoritos
            .iter()
            .filter(|item| estado.tipo == "todos" || item.tipo == estado.tipo)
            .filter(|item| {
                filtro.is_empty()
                    || item.title.to_lowercase().contains(&filtro)
                    || item.author.to_lowercase().contains(&filtro)
                    || item.description.to_lowercase().contains(&filtro)
            })
            .collect();
        let sem_grupo = itens
            .iter()
            .copied()
            .filter(|item| {
                !grupos
                    .iter()
                    .any(|grupo| grupo.favoritos.contains(&item.chave()))
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(campo_busca(&estado.filtro))
                    .child(
                        acao("atualizar-favoritos", "Sincronizar", "recarregar")
                            .on_click(cx.listener(|tela, _, _, cx| tela.carregar_favoritos(cx))),
                    ),
            )
            .child(
                div().flex().gap_2().children(
                    [
                        ("todos", "Todos", "coracao"),
                        ("mod", "Mods", "pacote"),
                        ("modpack", "Modpacks", "pacote"),
                        ("resourcepack", "Texturas", "imagem"),
                        ("shader", "Shaders", "brilho"),
                    ]
                    .into_iter()
                    .map(|(tipo, titulo, icone)| {
                        acao(tipo, titulo, icone)
                            .when(tipo == estado.tipo, |botao| botao.text_color(rgb(0x6ee7b7)))
                            .on_click(cx.listener(move |tela, _, _, cx| {
                                tela.favoritos.tipo = tipo;
                                cx.notify();
                            }))
                    }),
                ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&estado.nome_grupo)))
                    .child(
                        acao("criar-grupo-favorito", "Novo grupo", "pastaMais").on_click(
                            cx.listener(|tela, _, _, cx| {
                                let nome =
                                    tela.favoritos.nome_grupo.read(cx).value().trim().to_owned();
                                if !nome.is_empty() {
                                    tela.editar_favorito(Edicao::CriarGrupo(nome), cx);
                                }
                            }),
                        ),
                    ),
            )
            .when(estado.sincronizando, |tela| {
                tela.child(div().text_xs().child("Sincronizando favoritos…"))
            })
            .children(estado.erro.as_ref().map(|erro| {
                div()
                    .text_xs()
                    .text_color(rgb(0xfca5a5))
                    .child(erro.clone())
            }))
            .child(self.grupo_favorito(None, sem_grupo, cx))
            .children(grupos.iter().map(|grupo| {
                let do_grupo = grupo
                    .favoritos
                    .iter()
                    .filter_map(|chave| itens.iter().copied().find(|item| item.chave() == *chave))
                    .collect();
                self.grupo_favorito(Some(grupo), do_grupo, cx)
            }))
    }

    fn grupo_favorito(
        &self,
        grupo: Option<&GrupoFavoritos>,
        itens: Vec<&ProjetoFavorito>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let nome = grupo.map_or_else(|| "Favoritos".to_owned(), |grupo| grupo.nome.clone());
        let id_grupo = grupo.map(|grupo| grupo.id.clone());
        let recolhido = grupo.is_some_and(|grupo| grupo.recolhido);
        painel()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(format!("{nome}  {}", itens.len())),
                    )
                    .children(id_grupo.map(|id| {
                        acao(
                            SharedString::from(format!("grupo-favoritos-{id}")),
                            if recolhido { "Abrir" } else { "Recolher" },
                            "chevronBaixo",
                        )
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            tela.editar_favorito(Edicao::AlternarGrupo(id.clone()), cx)
                        }))
                    })),
            )
            .when(!recolhido, |painel| {
                painel.children(itens.into_iter().map(|item| self.cartao_favorito(item, cx)))
            })
    }

    fn cartao_favorito(&self, item: &ProjetoFavorito, cx: &mut Context<Self>) -> impl IntoElement {
        let chave = item.chave();
        let remover = item.clone();
        let mover = chave.clone();
        let abrir = item.clone();
        painel()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_ellipsis()
                            .child(item.title.clone()),
                    )
                    .child(
                        acao(
                            SharedString::from(format!("abrir-favorito-{chave}")),
                            "Abrir",
                            "lista",
                        )
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            tela.navegar(Pagina::Projeto(Box::new(abrir.clone())), cx);
                        })),
                    )
                    .child(
                        acao(
                            SharedString::from(format!("mover-favorito-{chave}")),
                            "Mover",
                            "pasta",
                        )
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            tela.favoritos.movendo = (tela.favoritos.movendo.as_ref()
                                != Some(&mover))
                            .then(|| mover.clone());
                            cx.notify();
                        })),
                    )
                    .child(
                        acao(
                            SharedString::from(format!("remover-favorito-{chave}")),
                            "Remover",
                            "lixeira",
                        )
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            tela.editar_favorito(Edicao::Favorito(remover.clone(), false), cx)
                        })),
                    ),
            )
            .when(self.favoritos.movendo.as_ref() == Some(&chave), |painel| {
                let destinos = std::iter::once((None, "Favoritos".to_owned())).chain(
                    self.favoritos
                        .colecao
                        .grupos
                        .iter()
                        .map(|grupo| (Some(grupo.id.clone()), grupo.nome.clone())),
                );
                painel.child(div().flex().gap_2().flex_wrap().children(destinos.map(
                    |(grupo, nome)| {
                        let item = chave.clone();
                        acao(
                            SharedString::from(format!(
                                "destino-{}",
                                grupo.as_deref().unwrap_or_default()
                            )),
                            "Mover para",
                            "pasta",
                        )
                        .child(nome)
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            tela.editar_favorito(Edicao::Mover(item.clone(), grupo.clone()), cx)
                        }))
                    },
                )))
            })
    }
}

pub(super) fn item_do_resultado(projeto: &ModSearchResult, tipo: &str) -> Option<ProjetoFavorito> {
    let fonte = match projeto.platform {
        ModPlatform::Modrinth => "modrinth",
        ModPlatform::CurseForge => "curseforge",
        ModPlatform::Ftb => return None,
    };
    Some(ProjetoFavorito {
        id: projeto.id.clone(),
        source: fonte.into(),
        title: projeto.name.clone(),
        description: projeto.description.clone(),
        icon_url: projeto.icon_url.clone().unwrap_or_default(),
        author: projeto.author.clone(),
        tipo: projeto.project_type.as_deref().unwrap_or(tipo).to_owned(),
        slug: projeto.slug.clone().unwrap_or_else(|| projeto.id.clone()),
        downloads: projeto.download_count,
    })
}
