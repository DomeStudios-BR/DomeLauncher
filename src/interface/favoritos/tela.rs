use super::*;
use gpui::{img, Div, ObjectFit, Pixels, StyledImage};
use gpui_component::menu::{ContextMenuExt, PopupMenuItem};
use std::collections::HashMap;

const TIPOS: [(&str, &str, &str); 5] = [
    ("todos", "Todos", "coracao"),
    ("mod", "Mods", "pacote"),
    ("modpack", "Modpacks", "pacote"),
    ("resourcepack", "Texturas", "imagem"),
    ("shader", "Shaders", "brilho"),
];

#[derive(Clone)]
struct Arrasto {
    chave: String,
    titulo: String,
    grupo: bool,
}
impl gpui::Render for Arrasto {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(0x272727))
            .p_2()
            .text_sm()
            .child(self.titulo.clone())
    }
}

fn url_projeto(p: &ProjetoFavorito) -> Option<String> {
    let slug = if p.slug.is_empty() { &p.id } else { &p.slug };
    match p.source.as_str() {
        "dome" => Some(format!("https://domestudios.com.br/modpacks/{}", p.id)),
        "modrinth" => Some(format!("https://modrinth.com/{}/{slug}", p.tipo)),
        "curseforge" => {
            let categoria = match p.tipo.as_str() {
                "mod" => "mc-mods",
                "modpack" => "modpacks",
                "resourcepack" => "texture-packs",
                "shader" => "shaders",
                _ => return None,
            };
            Some(format!(
                "https://www.curseforge.com/minecraft/{categoria}/{slug}"
            ))
        }
        _ => None,
    }
}

impl Launcher {
    pub(in crate::interface) fn render_favoritos(
        &self,
        largura: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let f = &self.favoritos;
        let busca = f.filtro.read(cx).value().trim().to_lowercase();
        let filtrando = !busca.is_empty() || f.tipo != "todos";
        let itens: HashMap<_, _> = f
            .colecao
            .favoritos
            .iter()
            .filter(|p| f.tipo == "todos" || p.tipo == f.tipo)
            .filter(|p| {
                busca.is_empty()
                    || [&p.title, &p.author, &p.description]
                        .iter()
                        .any(|t| t.to_lowercase().contains(&busca))
            })
            .map(|p| (p.chave(), p))
            .collect();
        let total = f.colecao.favoritos.len();
        let colunas = if largura >= px(1280.) {
            3
        } else if largura >= px(768.) {
            2
        } else {
            1
        };
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_sm()
                    .text_color(rgba(0xffffff80))
                    .child(
                        div()
                            .size(px(48.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_1()
                            .border_color(rgba(0xec489933))
                            .bg(rgba(0xec48991a))
                            .text_color(rgb(0xec4899))
                            .child(icone("coracao", 24.)),
                    )
                    .child(format!("{total} favoritos"))
                    .when(f.sincronizando, |d| d.child(icone("carregando", 14.))),
            )
            .when_some(f.erro.clone(), |d, erro| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .text_sm()
                        .text_color(rgb(0xfcd34d))
                        .child(div().flex_1().child(erro))
                        .child(
                            acao("repetir-favoritos", "Tentar novamente", "recarregar")
                                .on_click(cx.listener(|t, _, _, cx| t.carregar_favoritos(cx))),
                        ),
                )
            })
            .child(
                div()
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgba(0xffffff0d))
                    .px_2()
                    .py_1()
                    .child(
                        Input::new(&f.filtro)
                            .appearance(false)
                            .cleanable(true)
                            .prefix(
                                div()
                                    .text_color(rgba(0xffffff4d))
                                    .child(icone("pesquisar", 18.)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .pb_3()
                    .border_b_1()
                    .border_color(rgba(0xffffff1a))
                    .children(TIPOS.into_iter().map(|(tipo, nome, simbolo)| {
                        div()
                            .id(tipo)
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(rgba(0xffffff80))
                            .when(tipo == f.tipo, |d| {
                                d.bg(rgba(0xec48991a)).text_color(rgb(0xf9a8d4))
                            })
                            .hover(|d| d.text_color(rgb(0xffffff)))
                            .child(icone(simbolo, 15.))
                            .child(nome)
                            .on_click(cx.listener(move |t, _, _, cx| {
                                t.favoritos.tipo = tipo;
                                cx.notify();
                            }))
                    }))
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("novo-grupo-favorito")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .bg(rgba(0xffffff08))
                            .border_1()
                            .border_color(rgba(0xffffff0d))
                            .text_color(rgba(0xffffff66))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgba(0xffffff14)))
                            .child(icone("pastaMais", 14.))
                            .tooltip(|_, app| app.new(|_| Dica("Criar grupo")).into())
                            .on_click(
                                cx.listener(|t, _, w, cx| t.iniciar_nome_favorito(None, w, cx)),
                            ),
                    ),
            )
            .when(f.editando == Some(None), |d| {
                d.child(self.editor_grupo_favorito(cx))
            })
            .when(itens.is_empty(), |d| {
                d.child(
                    div()
                        .text_center()
                        .py_6()
                        .text_color(rgba(0xffffff66))
                        .child(if total > 0 {
                            "Nenhum resultado"
                        } else if f.carregando || f.sincronizando {
                            "Carregando favoritos"
                        } else {
                            "Nenhum favorito ainda"
                        }),
                )
            })
            .children(f.colecao.grupos.iter().filter_map(|grupo| {
                let lista: Vec<_> = grupo
                    .favoritos
                    .iter()
                    .filter_map(|k| itens.get(k).copied())
                    .collect();
                if filtrando
                    && lista.is_empty()
                    && f.editando.as_ref().and_then(Option::as_ref) != Some(&grupo.id)
                {
                    return None;
                }
                Some(self.grupo_favorito(grupo, lista, colunas, cx))
            }))
    }

    fn editor_grupo_favorito(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().child(Input::new(&self.favoritos.nome_grupo)))
            .child(
                acao("salvar-nome-favorito", "Salvar", "confirmar")
                    .on_click(cx.listener(|t, _, _, cx| t.salvar_nome_favorito(cx))),
            )
            .child(
                acao("cancelar-nome-favorito", "Cancelar", "fechar").on_click(cx.listener(
                    |t, _, _, cx| {
                        t.favoritos.editando = None;
                        cx.notify();
                    },
                )),
            )
    }

    fn grupo_favorito(
        &self,
        g: &GrupoFavoritos,
        itens: Vec<&ProjetoFavorito>,
        colunas: u16,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = g.id.clone();
        let alvo = id.clone();
        let alternar = id.clone();
        let renomear = g.clone();
        let excluir = g.clone();
        let editando = self.favoritos.editando.as_ref().and_then(Option::as_ref) == Some(&id);
        let pode_excluir = self.favoritos.colecao.grupos.len() > 1;
        let cabecalho = if editando {
            self.editor_grupo_favorito(cx)
        } else {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id(SharedString::from(format!("alternar-{id}")))
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .py_2()
                        .text_xs()
                        .cursor_pointer()
                        .font_weight(FontWeight::BOLD)
                        .child(icone(
                            if g.recolhido {
                                "chevronDireita"
                            } else {
                                "chevronBaixo"
                            },
                            13.,
                        ))
                        .child(div().truncate().child(g.nome.clone()))
                        .child(
                            div()
                                .text_color(rgba(0xffffff66))
                                .child(itens.len().to_string()),
                        )
                        .on_drag(
                            Arrasto {
                                chave: id.clone(),
                                titulo: g.nome.clone(),
                                grupo: true,
                            },
                            |a, _, _, cx| cx.new(|_| a.clone()),
                        )
                        .on_click(cx.listener(move |t, _, _, cx| {
                            t.editar_favorito(Edicao::AlternarGrupo(alternar.clone()), cx)
                        })),
                )
                .child(
                    acao(
                        SharedString::from(format!("renomear-{id}")),
                        "Renomear",
                        "editar",
                    )
                    .on_click(cx.listener(move |t, _, w, cx| {
                        t.iniciar_nome_favorito(Some(&renomear), w, cx)
                    })),
                )
                .when(pode_excluir, |d| {
                    d.child(
                        acao(
                            SharedString::from(format!("excluir-{id}")),
                            "Excluir",
                            "lixeira",
                        )
                        .on_click(cx.listener(move |t, _, w, cx| {
                            t.confirmar_exclusao_grupo(&excluir, w, cx)
                        })),
                    )
                })
        };
        div()
            .id(SharedString::from(format!("grupo-{id}")))
            .flex()
            .flex_col()
            .gap_2()
            .drag_over::<Arrasto>(|d, _, _, _| d.bg(rgba(0x10b98112)))
            .on_drop(cx.listener(move |t, a: &Arrasto, _, cx| {
                if a.grupo {
                    if a.chave != alvo {
                        t.editar_favorito(Edicao::OrdenarGrupo(a.chave.clone(), alvo.clone()), cx);
                    }
                } else {
                    t.editar_favorito(Edicao::Mover(a.chave.clone(), alvo.clone(), None), cx);
                }
            }))
            .child(cabecalho)
            .when(!g.recolhido, |d| {
                if itens.is_empty() {
                    d.child(
                        div()
                            .mx_1()
                            .py_6()
                            .text_xs()
                            .text_center()
                            .border_1()
                            .border_color(rgba(0xffffff0d))
                            .text_color(rgba(0xffffff55))
                            .child("Arraste favoritos para este grupo"),
                    )
                } else {
                    d.child(
                        div()
                            .grid()
                            .grid_cols(colunas)
                            .gap_4()
                            .px_1()
                            .pb_2()
                            .children(itens.into_iter().map(|p| self.cartao_favorito(p, &id, cx))),
                    )
                }
            })
    }
    fn cartao_favorito(
        &self,
        p: &ProjetoFavorito,
        grupo: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let chave = p.chave();
        let abrir = p.clone();
        let remover = p.clone();
        let instalar = p.clone();
        let menu_item = p.clone();
        let destino = grupo.to_owned();
        let antes = chave.clone();
        let tela = cx.entity().downgrade();
        let instalado = p.tipo == "modpack"
            && self
                .modpacks_instalados
                .values()
                .any(|m| m.source == p.source && m.project_id == p.id);
        let tipo = TIPOS
            .iter()
            .find(|(tipo, _, _)| *tipo == p.tipo)
            .map_or("Projeto", |(_, nome, _)| *nome);
        let destinos: Vec<_> = self
            .favoritos
            .colecao
            .grupos
            .iter()
            .filter(|g| g.id != grupo)
            .map(|g| (g.id.clone(), g.nome.clone()))
            .collect();
        let imagem = div()
            .size(px(56.))
            .flex_shrink_0()
            .rounded_xl()
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0xffffff0d));
        let imagem = if p.icon_url.starts_with("https://") {
            imagem.child(
                img(p.icon_url.clone())
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
        } else {
            imagem.child(icone("pacote", 24.))
        };
        div()
            .id(SharedString::from(format!("favorito-{chave}")))
            .min_w_0()
            .flex()
            .flex_col()
            .p_4()
            .gap_3()
            .border_1()
            .border_color(rgba(0xffffff0d))
            .bg(rgba(0xffffff08))
            .cursor_pointer()
            .hover(|d| d.border_color(rgba(0xffffff1a)).bg(rgba(0xffffff0d)))
            .on_drag(
                Arrasto {
                    chave: chave.clone(),
                    titulo: p.title.clone(),
                    grupo: false,
                },
                |a, _, _, cx| cx.new(|_| a.clone()),
            )
            .drag_over::<Arrasto>(|d, _, _, _| d.border_color(rgb(0x34d399)))
            .on_drop(cx.listener(move |t, a: &Arrasto, _, cx| {
                if !a.grupo {
                    cx.stop_propagation();
                    if a.chave != antes {
                        t.editar_favorito(
                            Edicao::Mover(a.chave.clone(), destino.clone(), Some(antes.clone())),
                            cx,
                        );
                    }
                }
            }))
            .on_click(cx.listener(move |t, _, _, cx| {
                t.navegar(Pagina::Projeto(Box::new(abrir.clone())), cx)
            }))
            .child(
                div().flex().items_center().gap_3().child(imagem).child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::BOLD)
                                .child(p.title.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .text_color(rgba(0xffffff66))
                                .child(p.author.clone()),
                        )
                        .child(
                            div()
                                .mt_1()
                                .text_xs()
                                .text_color(rgba(0xffffff80))
                                .child(format!("{tipo} · {}", p.source)),
                        ),
                ),
            )
            .child(
                div()
                    .h(px(40.))
                    .text_sm()
                    .line_height(px(20.))
                    .line_clamp(2)
                    .overflow_hidden()
                    .text_color(rgba(0xffffff80))
                    .child(p.description.clone()),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        div()
                            .id(SharedString::from(format!("remover-{chave}")))
                            .p_2()
                            .bg(rgba(0xffffff0d))
                            .text_color(rgba(0xffffff66))
                            .hover(|d| d.text_color(rgb(0xf87171)))
                            .child(icone("lixeira", 16.))
                            .tooltip(|_, app| app.new(|_| Dica("Remover dos favoritos")).into())
                            .on_click(cx.listener(move |t, _, _, cx| {
                                cx.stop_propagation();
                                t.editar_favorito(Edicao::Favorito(remover.clone(), false), cx);
                            })),
                    )
                    .child(
                        acao(
                            SharedString::from(format!("instalar-{chave}")),
                            if instalado { "Instalado" } else { "Instalar" },
                            if instalado { "checagem" } else { "download" },
                        )
                        .text_color(rgb(0x000000))
                        .bg(if instalado {
                            rgb(0xfbbf24)
                        } else {
                            self.acento().normal()
                        })
                        .when(instalado, |d| d.opacity(0.5).cursor_default())
                        .on_click(cx.listener(move |t, _, _, cx| {
                            cx.stop_propagation();
                            if !instalado {
                                t.escolher_versao_favorito(instalar.clone(), cx);
                            }
                        })),
                    ),
            )
            .context_menu(move |menu, _, _| {
                let detalhes = tela.clone();
                let projeto = menu_item.clone();
                let instalacao = tela.clone();
                let pacote = menu_item.clone();
                let mut menu = menu
                    .item(PopupMenuItem::label(menu_item.title.clone()))
                    .item(
                        PopupMenuItem::new("Ver detalhes").on_click(move |_, _, cx| {
                            let _ = detalhes.update(cx, |t, cx| {
                                t.navegar(Pagina::Projeto(Box::new(projeto.clone())), cx)
                            });
                        }),
                    )
                    .item(PopupMenuItem::new("Instalar").disabled(instalado).on_click(
                        move |_, _, cx| {
                            let _ = instalacao
                                .update(cx, |t, cx| t.escolher_versao_favorito(pacote.clone(), cx));
                        },
                    ));
                if let Some(url) = url_projeto(&menu_item) {
                    let link = url.clone();
                    menu = menu
                        .item(
                            PopupMenuItem::new("Abrir página do projeto")
                                .on_click(move |_, _, cx| cx.open_url(&url)),
                        )
                        .item(PopupMenuItem::new("Copiar link").on_click(move |_, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(link.clone()))
                        }));
                }
                for (id, nome) in &destinos {
                    let mover = tela.clone();
                    let chave = menu_item.chave();
                    let id = id.clone();
                    menu = menu.item(PopupMenuItem::new(format!("Mover para {nome}")).on_click(
                        move |_, _, cx| {
                            let _ = mover.update(cx, |t, cx| {
                                t.editar_favorito(
                                    Edicao::Mover(chave.clone(), id.clone(), None),
                                    cx,
                                )
                            });
                        },
                    ));
                }
                let excluir = tela.clone();
                let item = menu_item.clone();
                menu.item(
                    PopupMenuItem::new("Remover dos favoritos").on_click(move |_, _, cx| {
                        let _ = excluir.update(cx, |t, cx| {
                            t.editar_favorito(Edicao::Favorito(item.clone(), false), cx)
                        });
                    }),
                )
            })
    }
}
