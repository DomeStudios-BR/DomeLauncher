use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, Context, Div, FontWeight, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage, Window,
};
use gpui_component::text::TextView;

use crate::{favoritos::ProjetoFavorito, launcher::Instance};

use super::{assets, Aba, Launcher, Pagina, Versao, VERSOES_POR_PAGINA};
use crate::interface::{
    componentes::{acao, icone, painel},
    explorar::campo_busca,
};

impl Launcher {
    pub(in crate::interface) fn render_projeto(
        &self,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let tela = &self.projeto;
        let Some(projeto) = &tela.projeto else {
            return div().p_5().child("Projeto indisponível.");
        };
        let modpack = projeto.tipo == "modpack";
        let troca = tela.alvo_modpack.is_some();
        let embutido = troca && matches!(self.pagina, Pagina::Instancia(_));
        let metadados = tela
            .metadados
            .as_ref()
            .and_then(|dados| dados.as_ref().ok());
        let instalando = self.operacao.as_deref() == Some("instalar-projeto");
        let instalado = tela
            .selecionada()
            .is_some_and(|versao| tela.instalada(versao, &projeto.tipo));
        let varias_copias = modpack && !troca && tela.instalados.len() > 1;
        let disponivel = self.operacao.is_none()
            && !varias_copias
            && !instalado
            && self.estado.is_some()
            && (modpack || tela.destino.is_some())
            && tela
                .selecionada()
                .and_then(|versao| versao.arquivo(&projeto.tipo))
                .is_some();
        let abas = [
            (Aba::Descricao, "Descrição"),
            (Aba::Versoes, "Versões"),
            (Aba::Galeria, "Galeria"),
            (Aba::Conteudo, if modpack { "Mods" } else { "Dependências" }),
            (Aba::Changelog, "Changelog"),
        ];
        let rotulo = if instalando && troca {
            tela.progresso
                .as_ref()
                .map(|p| format!("Atualizando… {}%", p.porcentagem))
                .unwrap_or_else(|| "Trocando versão…".into())
        } else if instalado {
            "Instalado".into()
        } else if varias_copias {
            "Escolha a cópia na Biblioteca".into()
        } else if tela.atualizacao_disponivel() {
            "Atualizar".into()
        } else if instalando {
            tela.progresso
                .as_ref()
                .map(|p| format!("Instalando… {}%", p.porcentagem))
                .unwrap_or_else(|| "Instalando…".into())
        } else {
            (if troca { "Trocar versão" } else { "Instalar" }).into()
        };
        let mut instalar = Some(
            div()
                .id("instalar-projeto")
                .h(px(36.))
                .px_4()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .flex_shrink_0()
                .border_1()
                .border_color(rgb(0x6ee7b7))
                .bg(rgb(0x10b981))
                .text_color(rgb(0x000000))
                .text_xs()
                .font_weight(FontWeight::BLACK)
                .child(icone(
                    if instalado {
                        "checagem"
                    } else if instalando {
                        "carregando"
                    } else {
                        "download"
                    },
                    13.,
                ))
                .child(if embutido {
                    rotulo
                } else {
                    rotulo.to_uppercase()
                })
                .when(disponivel, |botao| {
                    botao
                        .cursor_pointer()
                        .hover(|estilo| estilo.bg(rgb(0x34d399)))
                        .on_click(cx.listener(|tela, _, _, cx| tela.instalar_projeto(cx)))
                })
                .when(!disponivel, |botao| botao.opacity(0.5)),
        );
        let corpo =
            match tela.aba {
                Aba::Descricao => div()
                    .mx_auto()
                    .w_full()
                    .max_w(px(1024.))
                    .children(metadados.filter(|d| !d.body.is_empty()).map(|d| {
                        self.descricao_com_videos("descricao-projeto", &d.body, janela, cx)
                    }))
                    .when(metadados.is_none_or(|d| d.body.is_empty()), |area| {
                        area.child(match &tela.metadados {
                            None => "Carregando descrição…".to_owned(),
                            Some(Err(erro)) => erro.clone(),
                            _ => projeto.description.clone(),
                        })
                    }),
                Aba::Versoes => self.render_versoes(&projeto.tipo, cx),
                Aba::Galeria => self.render_galeria(),
                Aba::Changelog => {
                    let mut area = div().flex().flex_col().gap_2();
                    match &tela.changelog {
                        Some(Ok(conteudo)) if !conteudo.is_empty() => {
                            area = area.child(
                                TextView::html("changelog-projeto", conteudo.clone(), janela, cx)
                                    .selectable(true)
                                    .w_full(),
                            );
                        }
                        Some(Err(erro)) => area = area.child(erro.clone()),
                        Some(Ok(_)) => area = area.child("Nenhum changelog disponível."),
                        None if tela.selecionada().is_some() => {
                            area = area.child("Carregando changelog…")
                        }
                        None => area = area.child("Selecione uma versão para ver o changelog."),
                    }
                    area
                }
                Aba::Conteudo => self.render_conteudos(modpack, cx),
            };
        let mut estado = Some(
            div()
                .children(tela.progresso.as_ref().map(|p| {
                    div()
                        .mt_2()
                        .text_xs()
                        .text_color(rgb(0x6ee7b7))
                        .child(format!("{} · {}%", p.etapa, p.porcentagem))
                }))
                .children(tela.instalacao.as_ref().map(|s| {
                    let (cor, mensagem) = match s {
                        Ok(()) => (
                            0x6ee7b7,
                            if troca {
                                "Versão trocada com sucesso."
                            } else {
                                "Instalado com sucesso."
                            }
                            .to_owned(),
                        ),
                        Err(erro) => (0xfca5a5, erro.clone()),
                    };
                    div().mt_2().text_xs().text_color(rgb(cor)).child(mensagem)
                })),
        );
        div()
            .flex()
            .flex_col()
            .when(!embutido, |pagina| {
                pagina.child(
                    div()
                        .flex()
                        .gap_4()
                        .p_5()
                        .border_b_1()
                        .border_color(rgba(0xffffff1a))
                        .child(
                            div()
                                .size(px(80.))
                                .flex_shrink_0()
                                .rounded_xl()
                                .overflow_hidden()
                                .border_1()
                                .border_color(rgba(0xffffff26))
                                .bg(rgba(0x0000004d))
                                .flex()
                                .items_center()
                                .justify_center()
                                .map(|area| match &tela.icone {
                                    Some(imagem) => area.child(
                                        img(imagem.clone())
                                            .size_full()
                                            .object_fit(ObjectFit::Cover),
                                    ),
                                    None if modpack => area.child(
                                        img(assets::icone_dome())
                                            .size_full()
                                            .object_fit(ObjectFit::Cover),
                                    ),
                                    None => area.child(icone("pacote", 30.)),
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex()
                                        .justify_between()
                                        .gap_4()
                                        .items_start()
                                        .child(
                                            div()
                                                .min_w_0()
                                                .text_3xl()
                                                .font_weight(FontWeight::BLACK)
                                                .truncate()
                                                .child(projeto.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .gap_2()
                                                .items_center()
                                                .child(
                                                    self.botao_favorito_projeto(
                                                        projeto.clone(),
                                                        cx,
                                                    ),
                                                )
                                                .children(instalar.take()),
                                        ),
                                )
                                .when(!projeto.author.is_empty(), |area| {
                                    area.child(
                                        div()
                                            .text_sm()
                                            .text_color(rgba(0xffffff99))
                                            .child(format!("por {}", projeto.author)),
                                    )
                                })
                                .child(div().mt_2().text_sm().text_color(rgba(0xffffffbf)).child(
                                    if projeto.description.is_empty() {
                                        "Sem descrição disponível.".to_owned()
                                    } else {
                                        projeto.description.clone()
                                    },
                                ))
                                .child(
                                    div()
                                        .mt_3()
                                        .flex()
                                        .flex_wrap()
                                        .gap_3()
                                        .items_center()
                                        .text_size(px(11.))
                                        .text_color(rgba(0xffffff73))
                                        .children(projeto.downloads.map(|n| {
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(icone("download", 11.))
                                                .child(formatar_total(n))
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(icone("coracao", 11.))
                                                .child(formatar_total(
                                                    metadados
                                                        .and_then(|d| d.followers)
                                                        .unwrap_or(0),
                                                )),
                                        )
                                        .child(projeto.tipo.to_uppercase())
                                        .child(projeto.source.to_uppercase())
                                        .children(
                                            metadados
                                                .into_iter()
                                                .flat_map(|dados| dados.categorias().take(5))
                                                .map(|categoria| {
                                                    div()
                                                        .rounded_full()
                                                        .border_1()
                                                        .border_color(rgba(0xffffff1a))
                                                        .bg(rgba(0xffffff0d))
                                                        .px_2()
                                                        .py_0p5()
                                                        .child(categoria.to_owned())
                                                }),
                                        ),
                                )
                                .children(estado.take()),
                        ),
                )
            })
            .child(
                div()
                    .px_5()
                    .py_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .border_b_1()
                    .border_color(rgba(0xffffff1a))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .rounded_xl()
                            .border_1()
                            .border_color(rgba(0xffffff1a))
                            .bg(rgba(0x00000040))
                            .p_1()
                            .children(abas.map(|(aba, rotulo)| {
                                div()
                                    .id(rotulo)
                                    .rounded_lg()
                                    .px_3()
                                    .py_1p5()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgba(0xffffff99))
                                    .cursor_pointer()
                                    .when(tela.aba == aba, |botao| {
                                        botao.bg(rgb(0x10b981)).text_color(rgb(0x000000))
                                    })
                                    .child(rotulo)
                                    .on_click(cx.listener(move |tela, _, _, cx| {
                                        if tela.projeto.aba != aba {
                                            tela.videos_descricao.clear();
                                            tela.projeto.aba = aba;
                                            tela.carregar_aba_projeto(cx);
                                            cx.notify();
                                        }
                                    }))
                            })),
                    )
                    .children(instalar),
            )
            .child(
                div()
                    .p_5()
                    .children(estado)
                    .child(crate::interface::animacoes::aba(
                        ("aba-projeto", tela.aba as usize),
                        corpo,
                    )),
            )
    }

    fn render_versoes(&self, tipo: &str, cx: &mut Context<Self>) -> Div {
        let tela = &self.projeto;
        let colunas = 2;
        let lista = match tela.versoes.as_ref() {
            None => div().child("Carregando versões…"),
            Some(Err(erro)) => div().text_color(rgb(0xfca5a5)).child(erro.clone()).child(
                acao("recarregar-versoes", "Tentar novamente", "recarregar")
                    .on_click(cx.listener(|tela, _, _, cx| tela.consultar_versoes_projeto(cx))),
            ),
            Some(Ok(versoes)) if versoes.is_empty() => div().child("Nenhuma versão disponível."),
            Some(Ok(versoes)) => {
                let paginas = versoes.len().div_ceil(VERSOES_POR_PAGINA);
                let inicio = tela.pagina * VERSOES_POR_PAGINA;
                let fim = (inicio + VERSOES_POR_PAGINA).min(versoes.len());
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .when(paginas > 1, |area| {
                        area.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .child(
                                    acao("versoes-anterior", "Anterior", "chevronEsquerda")
                                        .when(tela.pagina > 0, |a| {
                                            a.on_click(cx.listener(|tela, _, _, cx| {
                                                tela.projeto.pagina -= 1;
                                                cx.notify();
                                            }))
                                        })
                                        .when(tela.pagina == 0, |a| a.opacity(0.4)),
                                )
                                .child(format!("{} / {paginas}", tela.pagina + 1))
                                .child(
                                    acao("versoes-proxima", "Próxima", "chevronDireita")
                                        .when(tela.pagina + 1 < paginas, |a| {
                                            a.on_click(cx.listener(|tela, _, _, cx| {
                                                tela.projeto.pagina += 1;
                                                cx.notify();
                                            }))
                                        })
                                        .when(tela.pagina + 1 >= paginas, |a| a.opacity(0.4)),
                                ),
                        )
                    })
                    .children(versoes[inicio..fim].chunks(colunas).map(|linha| {
                        div()
                            .flex()
                            .gap_3()
                            .children(
                                linha
                                    .iter()
                                    .map(|versao| self.cartao_versao(versao, tipo, cx)),
                            )
                            .children((linha.len()..colunas).map(|_| div().flex_1().min_w_0()))
                    }))
            }
        };
        div()
            .flex()
            .items_start()
            .gap_4()
            .child(lista.flex_1().min_w_0())
            .when(tipo != "modpack", |area| {
                area.child(self.render_escolher_instancia(cx))
            })
    }

    fn cartao_versao(
        &self,
        versao: &Versao,
        tipo: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = versao.id.clone();
        let selecionada = self.projeto.versao.as_ref() == Some(&id);
        let instalada = self.projeto.instalada(versao, tipo);
        let jogo = versao
            .game_versions
            .iter()
            .take(4)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        let loader = versao.loaders.join(", ");
        painel()
            .id(SharedString::from(format!("versao-projeto-{id}")))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .p_3()
            .text_xs()
            .bg(rgba(0x00000033))
            .cursor_pointer()
            .when(instalada, |a| {
                a.bg(rgba(0x0ea5e91a)).border_color(rgba(0x38bdf873))
            })
            .when(selecionada, |a| {
                a.bg(rgba(0x10b9811a)).border_color(rgba(0x34d39999))
            })
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_between()
                    .gap_2()
                    .child(
                        etiqueta(versao.version_number.clone())
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff)),
                    )
                    .when(instalada, |a| {
                        a.child(
                            div()
                                .text_size(px(10.))
                                .text_color(rgb(0x7dd3fc))
                                .child("INSTALADA"),
                        )
                    }),
            )
            .child(etiqueta(format!(
                "MC: {}",
                if jogo.is_empty() { "qualquer" } else { &jogo }
            )))
            .child(etiqueta(format!(
                "Loader: {}",
                if loader.is_empty() {
                    "não informado"
                } else {
                    &loader
                }
            )))
            .children(
                versao
                    .date_published
                    .as_deref()
                    .and_then(|data| chrono::DateTime::parse_from_rfc3339(data).ok())
                    .map(|data| {
                        etiqueta(format!(
                            "Lançou: {}",
                            data.with_timezone(&chrono::Local).format("%d/%m/%Y")
                        ))
                    }),
            )
            .children(
                versao
                    .version_type
                    .as_ref()
                    .filter(|_| {
                        self.projeto
                            .projeto
                            .as_ref()
                            .is_some_and(|p| p.source == "dome")
                    })
                    .map(|tipo| div().text_color(rgb(0x7dd3fc)).child(tipo.clone())),
            )
            .when(versao.arquivo(tipo).is_none(), |a| {
                a.child(
                    div()
                        .text_color(rgb(0xfdba74))
                        .child("Download indisponível pelo launcher"),
                )
            })
            .on_click(cx.listener(move |tela, _, _, cx| {
                if tela.projeto.alvo_modpack.is_some() && tela.operacao.is_some() {
                    return;
                }
                tela.projeto.versao = Some(id.clone());
                tela.projeto.confirmacao_modpack = None;
                tela.projeto.instalacao = None;
                cx.notify();
            }))
    }

    fn render_escolher_instancia(&self, cx: &mut Context<Self>) -> Div {
        let filtro = self.projeto.filtro.read(cx).value().trim().to_lowercase();
        let selecionada = self.projeto.destino.as_deref();
        let disponiveis: Vec<_> = self
            .instancias
            .iter()
            .filter(|i| i.name.to_lowercase().contains(&filtro))
            .collect();
        painel()
            .w(px(240.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(0x151516))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BLACK)
                    .text_color(rgba(0xffffffb3))
                    .child("INSTALAÇÃO"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgba(0xffffffa6))
                    .child("Escolha a instância:"),
            )
            .child(campo_busca(&self.projeto.filtro))
            .child(self.opcao_instancia(None, selecionada, cx))
            .children(
                disponiveis
                    .iter()
                    .map(|instancia| self.opcao_instancia(Some(instancia), selecionada, cx)),
            )
            .when(disponiveis.is_empty(), |area| {
                area.child(div().text_xs().text_color(rgba(0xffffff73)).child(
                    if self.instancias.is_empty() {
                        "Nenhuma instância disponível no launcher."
                    } else {
                        "Nenhuma instância encontrada."
                    },
                ))
            })
    }

    fn opcao_instancia(
        &self,
        instancia: Option<&Instance>,
        selecionada: Option<&str>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = instancia.map(|i| i.id.clone());
        painel()
            .id(SharedString::from(format!(
                "destino-projeto-{}",
                id.as_deref().unwrap_or_default()
            )))
            .px_3()
            .py_2()
            .hover(|a| a.border_color(rgba(0xffffff4d)))
            .cursor_pointer()
            .when(id.as_deref() == selecionada, |a| {
                a.bg(rgba(0x10b9811a)).border_color(rgba(0x34d39973))
            })
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(
                        instancia.map_or_else(|| "Todas as Versões".to_owned(), |i| i.name.clone()),
                    ),
            )
            .children(instancia.map(|i| {
                div()
                    .mt_1()
                    .flex()
                    .gap_1()
                    .items_center()
                    .text_size(px(11.))
                    .text_color(rgba(0xffffff73))
                    .child(icone("gamepad", 10.))
                    .child(format!(
                        "{} {}",
                        i.loader_type.as_deref().unwrap_or(&i.mc_type),
                        i.version
                    ))
            }))
            .on_click(cx.listener(move |tela, _, _, cx| {
                if tela.projeto.destino != id && tela.operacao.is_none() {
                    tela.projeto.destino.clone_from(&id);
                    tela.projeto.instalacao = None;
                    tela.consultar_versoes_projeto(cx);
                }
            }))
    }

    fn render_galeria(&self) -> Div {
        let Some(dados) = &self.projeto.metadados else {
            return div().child("Carregando galeria…");
        };
        match dados {
            Err(erro) => div().child(erro.clone()),
            Ok(dados) if dados.gallery.is_empty() => {
                div().child("Este projeto não possui imagens na galeria.")
            }
            Ok(dados) => div()
                .flex()
                .flex_col()
                .gap_3()
                .children(dados.gallery.chunks(2).map(|linha| {
                    div()
                        .flex()
                        .gap_3()
                        .children(linha.iter().map(|imagem| {
                            painel()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .rounded_xl()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h(px(240.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .bg(rgba(0x0000004d))
                                        .map(|area| match &imagem.imagem {
                                            Some(imagem) => area.child(
                                                img(imagem.clone())
                                                    .size_full()
                                                    .object_fit(ObjectFit::Contain),
                                            ),
                                            None => area
                                                .text_color(rgba(0xffffff73))
                                                .child(icone("imagem", 28.)),
                                        }),
                                )
                                .children(imagem.title.as_ref().map(|titulo| {
                                    div()
                                        .px_3()
                                        .pt_2()
                                        .font_weight(FontWeight::BOLD)
                                        .child(titulo.clone())
                                }))
                                .children(imagem.description.as_ref().map(|descricao| {
                                    div().px_3().py_2().text_sm().child(descricao.clone())
                                }))
                        }))
                        .when(linha.len() == 1, |area| {
                            area.child(div().flex_1().min_w_0())
                        })
                })),
        }
    }

    fn render_conteudos(&self, modpack: bool, cx: &mut Context<Self>) -> Div {
        match &self.projeto.relacionados {
            Some(Err(erro)) => div().child(erro.clone()),
            None if self.projeto.selecionada().is_some() => div().child("Carregando conteúdo…"),
            None => div().child("Selecione uma versão para ver o conteúdo."),
            Some(Ok(lista)) if lista.is_empty() => div().child(if modpack {
                "Nenhum mod encontrado."
            } else {
                "Nenhuma dependência encontrada."
            }),
            Some(Ok(lista)) => {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(lista.iter().enumerate().map(|(indice, item)| {
                        let projeto =
                            item.projeto_id
                                .as_ref()
                                .zip(item.fonte.as_ref())
                                .map(|(id, fonte)| ProjetoFavorito {
                                    id: id.clone(),
                                    source: fonte.clone(),
                                    title: item.nome.clone(),
                                    description: String::new(),
                                    icon_url: item.icone.clone().unwrap_or_default(),
                                    author: String::new(),
                                    tipo: item.tipo.clone().unwrap_or_else(|| "mod".into()),
                                    slug: id.clone(),
                                    downloads: None,
                                });
                        painel()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .p_3()
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        match crate::interface::social::miniatura_url(
                                            item.icone.as_deref(),
                                            32.,
                                        ) {
                                            Some(imagem) => {
                                                imagem.rounded(px(5.)).into_any_element()
                                            }
                                            None => icone("pacote", 24.).into_any_element(),
                                        },
                                    )
                                    .child(div().flex().flex_col().child(item.nome.clone()).child(
                                        div().text_xs().text_color(rgba(0xffffff80)).child(
                                            if item.versao.is_empty() {
                                                item.arquivo.clone()
                                            } else {
                                                item.versao.clone()
                                            },
                                        ),
                                    )),
                            )
                            .children(item.obrigatoria.map(|obrigatoria| {
                                etiqueta(
                                    if obrigatoria {
                                        "Obrigatória"
                                    } else {
                                        "Opcional"
                                    }
                                    .into(),
                                )
                            }))
                            .children(projeto.map(|projeto| {
                                acao(("abrir-relacionado", indice), "Abrir", "lista").on_click(
                                    cx.listener(move |tela, _, _, cx| {
                                        tela.navegar(
                                            Pagina::Projeto(Box::new(projeto.clone())),
                                            cx,
                                        );
                                    }),
                                )
                            }))
                    }))
            }
        }
    }
}

fn etiqueta(texto: String) -> Div {
    div()
        .min_w_0()
        .rounded(px(4.))
        .px_2()
        .py_1()
        .border_1()
        .border_color(rgba(0xffffff1a))
        .bg(rgba(0x00000033))
        .text_color(rgba(0xffffff99))
        .child(texto)
}

pub(in crate::interface) fn formatar_total(total: u64) -> String {
    match total {
        1_000_000.. => format!("{:.1}M", total as f64 / 1_000_000.),
        1_000.. => format!("{:.1}K", total as f64 / 1_000.),
        _ => total.to_string(),
    }
}
