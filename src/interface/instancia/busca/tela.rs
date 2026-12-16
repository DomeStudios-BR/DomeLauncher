use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, Context, Div, FontWeight, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage,
};
use gpui_component::{
    button::Button,
    input::Input,
    menu::{DropdownMenu, PopupMenuItem},
};

use crate::{
    favoritos::ProjetoFavorito,
    interface::{
        componentes::{acao, icone, painel},
        projeto::formatar_total,
        rolagem,
    },
};

use super::{correspondem, Busca, Fonte, Launcher, Pagina, ORDENACOES};

impl Busca {
    fn atualizar_placeholder(&self, janela: &mut gpui::Window, cx: &mut Context<Launcher>) {
        let texto = self
            .fonte_unica()
            .map_or("Buscar no Modrinth e CurseForge...".to_owned(), |f| {
                format!("Buscar no {}...", f.nome())
            });
        self.campo
            .update(cx, |campo, cx| campo.set_placeholder(texto, janela, cx));
    }
}

impl Launcher {
    pub(in crate::interface) fn render_busca_instancia(
        &self,
        id: &str,
        altura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(busca) = self.buscas_instancias.get(id) else {
            return div().p_4().child("Busca indisponível.");
        };
        let id = id.to_owned();
        let filtrar = id.clone();
        let limpar = id.clone();
        let mais = id.clone();
        let filtros = busca.fontes.iter().filter(|&&ativa| ativa).count()
            + usize::from(busca.ordenacao != 0)
            + busca.inclui.len()
            + busca.nega.len();
        let tela = cx.entity().downgrade();
        let destino = id.clone();
        let acento = self.acento();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_6()
                    .pb_4()
                    .border_b_1()
                    .border_color(rgba(0xffffff0d))
                    .child(
                        div()
                            .id("voltar-conteudo")
                            .p_2()
                            .rounded(px(8.))
                            .cursor_pointer()
                            .text_color(rgba(0xffffff99))
                            .hover(|d| d.bg(rgba(0xffffff1a)).text_color(rgb(0xffffff)))
                            .child(icone("chevronEsquerda", 20.))
                            .on_click(
                                cx.listener(|t, _, janela, cx| {
                                    t.voltar_busca_instancia(janela, cx)
                                }),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .bg(rgba(0xffffff0d))
                            .border_1()
                            .border_color(rgba(0xffffff1a))
                            .rounded(px(8.))
                            .child(
                                Input::new(&busca.campo)
                                    .appearance(false)
                                    .cleanable(true)
                                    .prefix(
                                        div()
                                            .text_color(rgba(0xffffff4d))
                                            .child(icone("pesquisar", 16.)),
                                    ),
                            ),
                    ),
            )
            .child(
                self.barra_categorias(busca.categoria(), cx).child(
                    div()
                        .flex()
                        .gap_2()
                        .when(filtros > 0, |acoes| {
                            acoes.child(acao("limpar-filtros", "Limpar", "fechar").on_click(
                                cx.listener(move |tela, _, janela, cx| {
                                    if let Some(busca) = tela.buscas_instancias.get_mut(&limpar) {
                                        busca.fontes = [false; 2];
                                        busca.atualizar_placeholder(janela, cx);
                                        busca.ordenacao = 0;
                                        busca.inclui.clear();
                                        busca.nega.clear();
                                        busca.categorias_abertas = false;
                                    }
                                    tela.buscar_conteudo_online(&limpar, false, cx);
                                }),
                            ))
                        })
                        .child(
                            acao("filtros-conteudo", "Filtros", "configuracoes")
                                .rounded(px(8.))
                                .py_1p5()
                                .when(busca.filtros || filtros > 0, |b| {
                                    b.bg(acento.fundo(25))
                                        .border_color(acento.fundo(76))
                                        .text_color(acento.claro())
                                })
                                .when(filtros > 0, |b| {
                                    b.child(
                                        div()
                                            .px_1p5()
                                            .rounded_sm()
                                            .bg(acento.claro())
                                            .text_color(rgb(0x000000))
                                            .text_size(px(10.))
                                            .child(filtros.to_string()),
                                    )
                                })
                                .child(icone(
                                    if busca.filtros {
                                        "chevronCima"
                                    } else {
                                        "chevronBaixo"
                                    },
                                    12.,
                                ))
                                .on_click(cx.listener(move |tela, _, _, cx| {
                                    if let Some(busca) = tela.buscas_instancias.get_mut(&filtrar) {
                                        busca.filtros = !busca.filtros;
                                        if busca.filtros {
                                            tela.buscar_categorias_instancia(&filtrar, cx);
                                        }
                                        cx.notify();
                                    }
                                })),
                        ),
                ),
            )
            .when(busca.filtros, |lista| {
                lista.child(self.filtros_busca_instancia(&id, busca, altura, cx))
            })
            .child(
                rolagem::suave(
                    SharedString::from(format!("resultados-instancia-{id}")),
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_4()
                        .children(busca.erros.iter().map(|erro| {
                            div()
                                .text_xs()
                                .text_color(rgb(0xfca5a5))
                                .child(erro.clone())
                        }))
                        .children(
                            busca
                                .mensagem
                                .as_ref()
                                .map(|mensagem| painel().p_3().text_sm().child(mensagem.clone())),
                        )
                        .when(busca.buscando && busca.resultados.is_empty(), |lista| {
                            lista.child(
                                div()
                                    .py_12()
                                    .flex()
                                    .justify_center()
                                    .text_color(acento.normal())
                                    .child(icone("carregando", 32.)),
                            )
                        })
                        .when(!busca.buscando && busca.resultados.is_empty(), |lista| {
                            lista.child(
                                div()
                                    .py_12()
                                    .text_color(rgba(0xffffff66))
                                    .text_center()
                                    .child("Nenhum resultado encontrado"),
                            )
                        })
                        .children(grupos(busca).into_iter().map(|variantes| {
                            self.cartao_busca_instancia(&id, busca, variantes, cx)
                        }))
                        .when(
                            busca.mais.contains(&true)
                                && (!busca.buscando || !busca.resultados.is_empty()),
                            |lista| {
                                lista.child(
                                    div().flex().justify_center().child(
                                        acao(
                                            "mais-conteudo",
                                            if busca.buscando {
                                                "Buscando…"
                                            } else {
                                                "Carregar mais"
                                            },
                                            "chevronBaixo",
                                        )
                                        .on_click(
                                            cx.listener(move |tela, _, _, cx| {
                                                tela.buscar_conteudo_online(&mais, true, cx)
                                            }),
                                        ),
                                    ),
                                )
                            },
                        )
                        .when(!busca.selecao.is_empty() || busca.instalando, |lista| {
                            lista.pb(px(96.))
                        }),
                )
                .com_indicador(acento.fundo(153))
                .preservar_posicao(busca.posicao.clone())
                .ao_aproximar_do_fim(move |app| {
                    let _ = tela.update(app, |t, cx| t.buscar_conteudo_online(&destino, true, cx));
                }),
            )
    }

    fn filtros_busca_instancia(
        &self,
        id: &str,
        busca: &Busca,
        altura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = id.to_owned();
        let categoria = id.clone();
        let aberto = busca.categorias_abertas;
        let resumo = match (busca.inclui.len(), busca.nega.len()) {
            (0, 0) => "Todas as categorias".into(),
            (1, 0) => "1 incluída".into(),
            (0, 1) => "1 negada".into(),
            (i, 0) => format!("{i} incluídas"),
            (0, n) => format!("{n} negadas"),
            (i, n) => format!(
                "{i} incluída{} • {n} negada{}",
                if i == 1 { "" } else { "s" },
                if n == 1 { "" } else { "s" }
            ),
        };
        let ref_tela = cx.entity().downgrade();
        let ordem = busca.ordenacao;
        let selecionadas = busca.fonte_unica();
        let fontes_ativas = busca.fontes;
        let fonte_rotulo = selecionadas.map_or(
            if fontes_ativas == [true; 2] {
                "Modrinth e CurseForge"
            } else {
                "Todas as fontes"
            },
            Fonte::nome,
        );
        painel().p_3().flex().flex_col().gap_2().child(
            div()
                .flex()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(rotulo("Fonte"))
                        .child(
                            Button::new("fontes-busca")
                                .label(fonte_rotulo)
                                .dropdown_menu({
                                    let id = id.clone();
                                    let tela = ref_tela.clone();
                                    move |menu, _, _| {
                                        Fonte::TODAS.into_iter().fold(menu, |menu, fonte| {
                                            let id = id.clone();
                                            let tela = tela.clone();
                                            let texto = format!(
                                                "{}{}",
                                                if fontes_ativas[fonte.indice()] {
                                                    "✓ "
                                                } else {
                                                    ""
                                                },
                                                fonte.nome()
                                            );
                                            menu.item(PopupMenuItem::new(texto).on_click(
                                                move |_, janela, cx| {
                                                    let _ = tela.update(cx, |tela, cx| {
                                                        if let Some(busca) =
                                                            tela.buscas_instancias.get_mut(&id)
                                                        {
                                                            busca.fontes[fonte.indice()] =
                                                                !busca.fontes[fonte.indice()];
                                                            busca.atualizar_placeholder(janela, cx);
                                                            busca.inclui.clear();
                                                            busca.nega.clear();
                                                            busca.categorias_abertas = false;
                                                        }
                                                        tela.buscar_categorias_instancia(&id, cx);
                                                        tela.buscar_conteudo_online(&id, false, cx);
                                                    });
                                                },
                                            ))
                                        })
                                    }
                                }),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(rotulo("Ordenação"))
                        .child(
                            Button::new("ordem-busca")
                                .label(ORDENACOES[ordem].1)
                                .dropdown_menu({
                                    let id = id.clone();
                                    move |menu, _, _| {
                                        ORDENACOES.into_iter().enumerate().fold(
                                            menu,
                                            |menu, (indice, (_, texto))| {
                                                let id = id.clone();
                                                let tela = ref_tela.clone();
                                                menu.item(PopupMenuItem::new(texto).on_click(
                                                    move |_, _, cx| {
                                                        let _ = tela.update(cx, |tela, cx| {
                                                            if let Some(busca) =
                                                                tela.buscas_instancias.get_mut(&id)
                                                            {
                                                                busca.ordenacao = indice;
                                                            }
                                                            tela.buscar_conteudo_online(
                                                                &id, false, cx,
                                                            );
                                                        });
                                                    },
                                                ))
                                            },
                                        )
                                    }
                                }),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .relative()
                        .min_w_0()
                        .child(rotulo("Categorias"))
                        .child(
                            acao(
                                "categorias-busca",
                                if selecionadas.is_some() {
                                    resumo
                                } else {
                                    "Marque uma única fonte".to_owned()
                                },
                                "chevronBaixo",
                            )
                            .when(selecionadas.is_some(), |botao| {
                                botao.on_click(cx.listener(move |tela, _, _, cx| {
                                    if let Some(busca) = tela.buscas_instancias.get_mut(&categoria)
                                    {
                                        busca.categorias_abertas = !aberto;
                                    }
                                    tela.buscar_categorias_instancia(&categoria, cx);
                                    cx.notify();
                                }))
                            })
                            .when(selecionadas.is_none(), |botao| botao.opacity(0.5)),
                        )
                        .when(aberto, |d| {
                            d.when_some(selecionadas, |d, fonte| {
                                d.child(self.menu_categorias(&id, busca, fonte, altura, cx))
                            })
                        }),
                ),
        )
    }

    fn menu_categorias(
        &self,
        id: &str,
        busca: &Busca,
        fonte: Fonte,
        altura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = id.to_owned();
        let fechar = id.clone();
        let limpar = id.clone();
        let painel = painel()
            .id("menu-categorias")
            .absolute()
            .top_full()
            .mt_1()
            .w_full()
            .left_0()
            .p_1()
            .rounded_xl()
            .bg(rgb(0x171719))
            .shadow_xl()
            .occlude()
            .on_mouse_down_out(cx.listener(move |t, _, _, cx| {
                if let Some(b) = t.buscas_instancias.get_mut(&fechar) {
                    b.categorias_abertas = false;
                    cx.notify();
                }
            }))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let painel = match busca.categorias.get(busca.tipo) {
            Some(Some(Err(erro))) => painel.child(
                div()
                    .text_xs()
                    .text_color(rgb(0xfca5a5))
                    .child(erro.clone()),
            ),
            Some(Some(Ok(categorias))) => painel.child(rolagem::suave(
                "categorias-instancia",
                div()
                    .max_h((altura - px(474.)).clamp(px(90.), px(256.)))
                    .when(!busca.inclui.is_empty() || !busca.nega.is_empty(), |d| {
                        d.child(
                            div()
                                .id("limpar-categorias")
                                .px_3()
                                .py_2()
                                .rounded_lg()
                                .text_xs()
                                .text_color(rgba(0xffffff73))
                                .cursor_pointer()
                                .hover(|d| d.bg(rgba(0xffffff0d)))
                                .child("Limpar categorias")
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    if let Some(b) = t.buscas_instancias.get_mut(&limpar) {
                                        b.inclui.clear();
                                        b.nega.clear();
                                    }
                                    t.buscar_conteudo_online(&limpar, false, cx);
                                })),
                        )
                    })
                    .children(categorias.iter().filter(|c| fonte.tem(c)).map(|categoria| {
                        let chave = categoria.id.clone();
                        div()
                            .id(SharedString::from(format!("categoria-{chave}")))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .py_1p5()
                            .rounded_lg()
                            .text_color(rgba(0xffffff99))
                            .when(busca.inclui.contains(&chave), |d| {
                                d.bg(rgba(0x10b98114)).text_color(rgb(0xa7f3d0))
                            })
                            .when(busca.nega.contains(&chave), |d| {
                                d.bg(rgba(0xef444414)).text_color(rgb(0xfecaca))
                            })
                            .children([true, false].map(|incluir| {
                                let id = id.clone();
                                let chave = chave.clone();
                                let atual = if incluir { &busca.inclui } else { &busca.nega };
                                let marcada = atual.contains(&chave);
                                let habilitada = marcada || atual.len() < 10;
                                let cor = rgb(if incluir { 0x6ee7b7 } else { 0xfca5a5 });
                                div()
                                    .id(if incluir { "incluir" } else { "negar" })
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
                                    .when(marcada, |d| {
                                        d.text_color(cor).border_color(cor).bg(rgba(if incluir {
                                            0x10b98126
                                        } else {
                                            0xef444426
                                        }))
                                    })
                                    .when(habilitada, |d| {
                                        d.cursor_pointer()
                                            .hover(move |d| d.text_color(cor).border_color(cor))
                                    })
                                    .when(habilitada, |b| {
                                        b.on_click(cx.listener(move |tela, _, _, cx| {
                                            if let Some(busca) = tela.buscas_instancias.get_mut(&id)
                                            {
                                                let (atual, oposta) = if incluir {
                                                    (&mut busca.inclui, &mut busca.nega)
                                                } else {
                                                    (&mut busca.nega, &mut busca.inclui)
                                                };
                                                if !atual.remove(&chave) {
                                                    atual.insert(chave.clone());
                                                    oposta.remove(&chave);
                                                }
                                            }
                                            tela.buscar_conteudo_online(&id, false, cx);
                                        }))
                                    })
                                    .when(!habilitada, |b| b.opacity(0.45))
                            }))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .child(categoria.nome.clone()),
                            )
                    })),
            )),
            _ => painel.child(div().text_xs().child("Carregando categorias…")),
        };
        gpui::deferred(painel)
    }

    fn cartao_busca_instancia(
        &self,
        id: &str,
        busca: &Busca,
        variantes: Vec<&ProjetoFavorito>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let projeto = variantes[0];
        let abrir = projeto.clone();
        let selecionar = projeto.clone();
        let instalar = projeto.clone();
        let destino = id.to_owned();
        let revisar = id.to_owned();
        let marcado = variantes
            .iter()
            .any(|p| busca.selecao.iter().any(|s| s.chave() == p.chave()));
        let instalado = variantes.iter().any(|p| busca.ja_instalado(p));
        let direto = variantes
            .iter()
            .any(|p| busca.direto.as_ref() == Some(&p.chave()));
        let favorito = self.tem_projeto_favorito(&variantes);
        let total = variantes
            .iter()
            .filter_map(|p| p.downloads)
            .reduce(|a, b| a.saturating_add(b));
        painel()
            .id(SharedString::from(projeto.chave()))
            .flex_shrink_0()
            .border_color(rgba(0xffffff0d))
            .bg(rgba(0xffffff08))
            .hover(move |d| d.bg(rgba(if favorito { 0xec489917 } else { 0xffffff0d })))
            .p_4()
            .rounded_xl()
            .flex()
            .items_start()
            .gap_4()
            .when(favorito, |d| {
                d.border_color(rgba(0xf472b68c)).bg(rgba(0xec489910))
            })
            .when(marcado, |d| d.border_color(self.acento().fundo(120)))
            .when(!instalado, |d| {
                d.cursor_pointer()
                    .on_click(cx.listener(move |tela, _, _, cx| {
                        tela.selecionar_conteudo_online(&destino, selecionar.clone(), cx)
                    }))
            })
            .child(
                div()
                    .size(px(56.))
                    .rounded_xl()
                    .overflow_hidden()
                    .flex_shrink_0()
                    .bg(rgba(0x00000066))
                    .flex()
                    .items_center()
                    .justify_center()
                    .map(
                        |d| match busca.icones.get(&projeto.chave()).and_then(Option::as_ref) {
                            Some(imagem) => d.child(
                                img(imagem.clone()).size_full().object_fit(ObjectFit::Cover),
                            ),
                            None => d.child(
                                div()
                                    .text_color(rgba(0xffffff42))
                                    .child(icone("caixa", 24.)),
                            ),
                        },
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .id("abrir-projeto")
                                                    .font_weight(FontWeight::BOLD)
                                                    .cursor_pointer()
                                                    .hover(|d| d.text_color(self.acento().claro()))
                                                    .child(projeto.title.clone())
                                                    .on_click(cx.listener(
                                                        move |tela, _, _, cx| {
                                                            cx.stop_propagation();
                                                            tela.navegar(
                                                                Pagina::Projeto(Box::new(
                                                                    abrir.clone(),
                                                                )),
                                                                cx,
                                                            );
                                                        },
                                                    )),
                                            )
                                            .when(favorito, |d| {
                                                d.child(
                                                    div()
                                                        .text_color(rgb(0xf472b6))
                                                        .child(icone("coracao", 14.)),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_1()
                                            .text_xs()
                                            .text_color(rgba(0xffffff66))
                                            .child(format!("por {} · via", projeto.author))
                                            .children(variantes.iter().map(|p| {
                                                if p.source == "modrinth" {
                                                    div()
                                                        .text_color(rgb(0x34d399))
                                                        .child("Modrinth")
                                                } else {
                                                    div()
                                                        .text_color(rgb(0xfb923c))
                                                        .child("CurseForge")
                                                }
                                            })),
                                    ),
                            )
                            .child(
                                crate::interface::componentes::base_acao(
                                    "instalar-projeto-busca",
                                    if direto {
                                        format!(
                                            "Instalando… {}%",
                                            busca.progresso.as_ref().map_or(0, |p| p.percentual)
                                        )
                                    } else if instalado {
                                        "Instalado".into()
                                    } else {
                                        "Instalar".into()
                                    },
                                    if direto { "carregando" } else { "download" },
                                )
                                .px_4()
                                .rounded_xl()
                                .text_size(px(14.))
                                .border_color(rgba(0))
                                .bg(rgba(0xffffff1a))
                                .when(instalado || busca.planejando || busca.instalando, |b| {
                                    b.opacity(0.5)
                                })
                                .when(
                                    !instalado && !busca.planejando && !busca.instalando,
                                    |b| {
                                        b.bg(self.acento().normal())
                                            .hover(|d| d.bg(self.acento().claro()))
                                            .text_color(rgb(0x07110e))
                                            .on_click(cx.listener(move |tela, _, _, cx| {
                                                cx.stop_propagation();
                                                tela.revisar_selecao_online(
                                                    &revisar,
                                                    Some(instalar.clone()),
                                                    cx,
                                                );
                                            }))
                                    },
                                ),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgba(0xffffff80))
                            .line_clamp(2)
                            .child(projeto.description.clone()),
                    )
                    .children(total.map(|total| {
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .text_xs()
                            .text_color(rgba(0xffffff66))
                            .child(icone("download", 11.))
                            .child(formatar_total(total))
                    })),
            )
    }
}

fn rotulo(texto: &'static str) -> Div {
    div()
        .text_size(px(9.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(0xffffff66))
        .child(texto.to_uppercase())
}

fn grupos(busca: &Busca) -> Vec<Vec<&ProjetoFavorito>> {
    let mut linhas: Vec<Vec<&ProjetoFavorito>> = Vec::new();
    for projeto in &busca.resultados {
        if let Some(linha) = linhas
            .iter_mut()
            .find(|linha| linha.len() == 1 && correspondem(linha[0], projeto))
        {
            linha.push(projeto);
            if projeto.source == "modrinth" {
                linha.swap(0, 1);
            }
        } else {
            linhas.push(vec![projeto]);
        }
    }
    if ORDENACOES[busca.ordenacao].0 == "downloads" {
        linhas.sort_by_cached_key(|linha| {
            std::cmp::Reverse(
                linha
                    .iter()
                    .map(|projeto| projeto.downloads.unwrap_or(0))
                    .sum::<u64>(),
            )
        });
    }
    linhas
}
