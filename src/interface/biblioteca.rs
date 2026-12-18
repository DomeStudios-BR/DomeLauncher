use gpui::prelude::FluentBuilder;
use gpui::AppContext;
use gpui::{
    div, img, px, rgb, rgba, Context, FontWeight, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, PathPromptOptions, StatefulInteractiveElement, Styled, StyledImage,
};

use gpui_component::{
    button::Button,
    menu::{DropdownMenu, PopupMenuItem},
    Sizable,
};
mod analise;
mod estado;
mod execucoes;
mod opcoes;
pub(super) use opcoes::EdicaoInstancia;
mod grupos;
mod importacao;
pub(super) use importacao::Importacao;
mod menu;
pub(super) use analise::Analise;
pub(super) use menu::{Alvo, Menu};
mod exclusoes;
mod lote;
pub(super) use estado::Preferencias;
use estado::{tempo_jogado, Ordem};
pub(super) use exclusoes::Exclusoes;

use crate::{
    aplicacao::{importacao_exportacao, instancias_basicas},
    comandos::modpacks,
    launcher::Instance,
};

use super::{
    componentes::{acao, base_acao, icone, painel},
    Launcher, Pagina,
};

#[derive(Clone)]
struct ArrastoInstancia {
    id: String,
    nome: String,
}
impl gpui::Render for ArrastoInstancia {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(0x272727))
            .px_3()
            .py_2()
            .text_xs()
            .text_color(rgb(0xffffff))
            .child(self.nome.clone())
    }
}

impl Launcher {
    fn salvar_biblioteca(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = self.preferencias_biblioteca.salvar() {
            self.erro = Some(e);
        }
        cx.notify();
    }
    pub(super) fn biblioteca(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lista = self.preferencias_biblioteca.lista;
        let ordem = self.preferencias_biblioteca.ordem;
        let inversa = self.preferencias_biblioteca.inversa;

        let tela = cx.entity().downgrade();
        let filtro = self.filtro_biblioteca.read(cx).value().to_lowercase();
        let mut instancias: Vec<_> = self
            .instancias
            .iter()
            .filter(|instancia| {
                instancia.name.to_lowercase().contains(&filtro)
                    || versao(instancia).to_lowercase().contains(&filtro)
            })
            .collect();
        self.preferencias_biblioteca.ordenar(&mut instancias);
        let quantidade = instancias.len();
        let exportando = !self.preferencias_biblioteca.exportando.is_empty();
        let selecionada = self.selecionada.clone().filter(|_| !exportando);
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(super::explorar::campo_busca(&self.filtro_biblioteca))
                    .child(
                        Button::new("ordem-biblioteca")
                            .small()
                            .icon(gpui_component::Icon::empty().path("setasVertical"))
                            .label(ordem.titulo())
                            .dropdown_menu(move |menu, _, _| {
                                Ordem::TODAS.into_iter().fold(menu, |menu, item| {
                                    let tela = tela.clone();
                                    let seta = if item != ordem || item == Ordem::Manual {
                                        ""
                                    } else if inversa {
                                        " ↓"
                                    } else {
                                        " ↑"
                                    };
                                    menu.item(
                                        PopupMenuItem::new(format!("{}{seta}", item.titulo()))
                                            .on_click(move |_, _, cx| {
                                                let _ = tela.update(cx, |tela, cx| {
                                                    tela.preferencias_biblioteca.alternar(item);
                                                    tela.salvar_biblioteca(cx);
                                                });
                                            }),
                                    )
                                })
                            }),
                    )
                    .child(
                        div()
                            .id("novo-grupo")
                            .p_2()
                            .border_1()
                            .border_color(rgba(0xffffff0d))
                            .cursor_pointer()
                            .child(icone("pastaMais", 13.))
                            .on_click(cx.listener(|t, _, w, cx| {
                                t.criar_grupo(w, cx);
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .border_1()
                            .border_color(rgba(0xffffff0d))
                            .children([(false, "grade"), (true, "lista")].map(|(modo, figura)| {
                                div()
                                    .id(figura)
                                    .p_2()
                                    .cursor_pointer()
                                    .text_color(rgba(0xffffff55))
                                    .when(modo == lista, |d| {
                                        d.bg(self.acento().fundo(25))
                                            .text_color(self.acento().texto())
                                    })
                                    .child(icone(figura, 14.))
                                    .on_click(cx.listener(move |tela, _, _, cx| {
                                        tela.preferencias_biblioteca.lista = modo;
                                        tela.salvar_biblioteca(cx);
                                    }))
                            })),
                    )
                    .child(
                        acao("importar", self.importacao.rotulo(), "upload")
                            .on_click(cx.listener(|tela, _, _, cx| tela.importar(cx))),
                    )
                    .child(
                        acao(
                            "exportar-biblioteca",
                            "Exportar",
                            if exportando { "carregando" } else { "download" },
                        )
                        .when(selecionada.is_none(), |d| d.opacity(0.4))
                        .when_some(selecionada, |d, id| {
                            d.on_click(cx.listener(move |tela, _, _, cx| {
                                tela.exportar(vec![id.clone()], false, cx)
                            }))
                        }),
                    )
                    .child(
                        acao("nova-instancia", "Nova", "mais")
                            .text_color(self.acento().claro())
                            .bg(rgb(0x172823))
                            .border_color(self.acento().fundo(51))
                            .on_click(
                                cx.listener(|tela, _, janela, cx| tela.abrir_criacao(janela, cx)),
                            ),
                    ),
            )
            .children(self.andamento_importacao(cx))
            .children(self.pastas_pendentes.iter().enumerate().map(|(indice, pasta)| {
                let id = pasta.clone();
                div().flex().items_center().gap_3().p_3().rounded_lg().bg(rgb(0x30271d))
                    .child(div().flex_1().min_w_0().child(format!("{pasta} — Não foi possível recuperar a configuração. Preserve a pasta e confira os manifestos do jogo e do loader.")))
                    .child(Button::new(gpui::ElementId::from(("abrir-pendente", indice))).small().label("Abrir pasta")
                        .on_click(cx.listener(move |tela, _, _, cx| tela.abrir_pasta(&id, cx))))
                    .id(("pendente", indice))
            }))
            .when(self.estado.is_none(), |biblioteca| {
                biblioteca.child(
                    div()
                        .py(px(80.))
                        .flex()
                        .justify_center()
                        .text_color(rgba(0xffffff94))
                        .child("Carregando instâncias…"),
                )
            })
            .when(
                self.estado.is_some() && self.pastas_pendentes.is_empty() && instancias.is_empty() && !self.importacao.em_curso(),
                |biblioteca| {
                    biblioteca.child(
                        painel()
                            .rounded(px(16.))
                            .py(px(80.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .bg(rgb(0x171717))
                            .border_color(rgba(0xffffff0d))
                            .text_color(rgba(0xffffff94))
                            .child(
                                div()
                                    .mb_4()
                                    .text_color(rgba(0xffffff33))
                                    .child(icone("caixa", 48.)),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .child("Nenhuma instância encontrada"),
                            )
                            .when(filtro.is_empty(), |vazio| {
                                vazio
                                    .child(
                                        div().mt_1().text_sm().child(
                                            "Crie sua primeira instância para começar a jogar",
                                        ),
                                    )
                                    .child(
                                        div()
                                            .mt_4()
                                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .flex()
                                            .gap_2()
                                            .child(
                                                acao("criar-vazio", "Criar Instância", "mais")
                                                    .on_click(cx.listener(
                                                        |tela, _, janela, cx| {
                                                            tela.abrir_criacao(janela, cx)
                                                        },
                                                    )),
                                            )
                                            .child(
                                                acao(
                                                    "importar-vazio",
                                                    "Importar Instância",
                                                    "download",
                                                )
                                                .on_click(
                                                    cx.listener(|tela, _, _, cx| tela.importar(cx)),
                                                ),
                                            ),
                                    )
                            }),
                    )
                },
            )
            .children(
                self.preferencias_biblioteca
                    .grupos
                    .todos()
                    .iter()
                    .filter_map(|grupo| {
                        let itens: Vec<_> = instancias
                            .iter()
                            .copied()
                            .filter(|i| self.preferencias_biblioteca.grupo(&i.id) == grupo.id)
                            .collect();
                        if itens.is_empty()
                            && (!filtro.is_empty()
                                || (quantidade == 0
                                    && self.preferencias_biblioteca.grupos.todos().len() == 1))
                            && self.preferencias_biblioteca.editando != Some(grupo.id)
                        {
                            return None;
                        }
                        Some(self.grupo_biblioteca(grupo, itens, cx))
                    }),
            )
    }

    fn cartao_instancia(&self, instancia: &Instance, cx: &mut Context<Self>) -> impl IntoElement {
        let id = instancia.id.clone();
        let selecionada = self.preferencias_biblioteca.selecao.as_ref().map_or_else(
            || self.selecionada.as_ref() == Some(&id),
            |ids| ids.contains(&id),
        );
        let destino = id.clone();
        let id_menu = id.clone();

        let nome = instancia.name.clone();
        let lista = self.preferencias_biblioteca.lista;
        let tempo = tempo_jogado(instancia, self.execucoes.get(&id) == Some(&true));
        let informacao = |figura, valor: String| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .min_w_0()
                .text_size(px(10.))
                .line_height(px(15.))
                .text_color(rgba(0xffffff40))
                .child(icone(figura, 9.))
                .child(
                    div()
                        .when(lista, |d| d.flex_shrink_0().whitespace_nowrap())
                        .when(!lista, |d| d.min_w_0().text_ellipsis())
                        .child(valor),
                )
        };
        let etiqueta = |valor: String| {
            div()
                .px_2()
                .py_0p5()
                .bg(rgba(0xffffff0d))
                .text_size(px(10.))
                .text_color(rgba(0xffffff55))
                .child(valor)
        };
        let lado = if lista { 36. } else { 64. };
        let multipla = self.preferencias_biblioteca.selecao.is_some();
        let marca = || {
            div()
                .size(px(20.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .when(selecionada, |d| {
                    d.border_color(self.acento().claro())
                        .bg(self.acento().normal())
                        .text_color(rgb(0x07120d))
                        .child(icone("checagem", 12.))
                })
                .when(!selecionada, |d| {
                    d.border_color(rgba(0xffffff33)).bg(rgb(0x151516))
                })
        };
        painel()
            .id(gpui::SharedString::from(format!(
                "biblioteca-instancia-{id}"
            )))
            .px_3()
            .min_w_0()
            .flex()
            .items_center()
            .cursor_pointer()
            .relative()
            .when(multipla && lista, |d| d.child(marca()))
            .when(lista, |d| d.w_full().py_2().gap_3())
            .when(!lista, |d| d.w(px(124.)).py_3().flex_col())
            .when(selecionada, |d| {
                d.border_color(self.acento().fundo(77))
                    .bg(self.acento().fundo(26))
            })
            .when(!selecionada, |d| {
                d.bg(rgba(if lista { 0xffffff05 } else { 0xffffff08 }))
                    .border_color(rgba(0xffffff0d))
                    .hover(|d| d.border_color(rgba(0xffffff1a)).bg(rgba(0xffffff0d)))
            })
            .child(
                div()
                    .size(px(lado))
                    .flex_shrink_0()
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgb(0x151516))
                    .rounded(px(if lista { 8. } else { 12. }))
                    .overflow_hidden()
                    .child(self.imagem_instancia(instancia, lado - 2.)),
            )
            .child(nome_instancia(&instancia.name, lista))
            .when(lista, |d| {
                d.child(etiqueta(instancia.version.clone())).child(etiqueta(
                    instancia
                        .loader_type
                        .clone()
                        .unwrap_or_else(|| "Vanilla".into()),
                ))
            })
            .when(!lista, |d| {
                d.child(informacao("gamepad", versao(instancia)).mt_0p5())
            })
            .child(
                informacao("relogio", tempo)
                    .when(lista, |d| d.flex_shrink_0().w(px(96.)).justify_end())
                    .when(!lista, |d| d.mt_0p5()),
            )
            .when(multipla && !lista, |d| {
                d.child(marca().absolute().top_2().right_2())
            })
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_drag(
                ArrastoInstancia {
                    id: id.clone(),
                    nome: nome.clone(),
                },
                |a, _, _, cx| cx.new(|_| a.clone()),
            )
            .drag_over::<ArrastoInstancia>(|d, _, _, _| d.border_color(rgb(0x34d399)))
            .on_drag_move(cx.listener(
                move |tela, e: &gpui::DragMoveEvent<ArrastoInstancia>, _, cx| {
                    let pos = e.event.position;
                    if !e.bounds.contains(&pos) {
                        return;
                    }
                    let origem = &e.drag(cx).id;
                    if *origem == destino {
                        return;
                    }
                    let depois = if lista {
                        pos.y >= e.bounds.origin.y + e.bounds.size.height / 2.
                    } else {
                        pos.x >= e.bounds.origin.x + e.bounds.size.width / 2.
                    };
                    // Conservar também as instâncias ocultas pela busca.
                    let mut todas: Vec<_> = tela.instancias.iter().collect();
                    tela.preferencias_biblioteca.ordenar(&mut todas);
                    let ids = todas.into_iter().map(|i| i.id.clone()).collect();
                    if tela
                        .preferencias_biblioteca
                        .mover(ids, origem, &destino, depois)
                    {
                        tela.salvar_biblioteca(cx);
                    }
                },
            ))
            .on_click(cx.listener(move |tela, clique: &gpui::ClickEvent, _, cx| {
                if tela.preferencias_biblioteca.selecao.is_some() {
                    tela.preferencias_biblioteca.alternar_selecao(&id);
                    cx.notify();
                    return;
                }
                tela.selecionada = Some(id.clone());
                if clique.click_count() > 1 {
                    tela.navegar(Pagina::Instancia(id.clone()), cx);
                }
                cx.notify();
            }))
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |t, e: &gpui::MouseDownEvent, w, cx| {
                    if t.preferencias_biblioteca.selecao.is_none() {
                        t.selecionada = Some(id_menu.clone());
                    }
                    t.abrir_menu_biblioteca(Alvo::Cartao(id_menu.clone()), e, w, cx);
                }),
            )
    }

    pub(super) fn imagem_instancia(&self, instancia: &Instance, tamanho: f32) -> gpui::Img {
        let imagem = instancia
            .icon
            .as_ref()
            .and_then(|fonte| self.icones.get(fonte))
            .cloned()
            .map(gpui::ImageSource::from)
            .unwrap_or_else(|| {
                gpui::ImageSource::Resource(gpui::Resource::Embedded("dome.png".into()))
            });
        img(imagem)
            .size(px(tamanho))
            .flex_shrink_0()
            .object_fit(ObjectFit::Cover)
    }

    pub(super) fn barra_instancia(
        &self,
        altura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let alvo = self.barra_jogo.id.as_ref()?;
        let nivel = self.barra_jogo.nivel;
        let instancia = self.instancias.iter().find(|i| &i.id == alvo)?;
        let id = instancia.id.clone();
        let ocupada = self.operacao.as_ref() == Some(&id);
        let rodando = self.execucoes.get(&id) == Some(&true);
        let (rotulo, imagem) = match (ocupada, rodando, self.conta.is_some()) {
            (true, true, _) => ("ENCERRANDO", "carregando"),
            (true, false, _) => ("INICIANDO", "carregando"),
            (_, true, _) => ("ENCERRAR", "fechar"),
            (_, _, true) => ("JOGAR", "tocar"),
            _ => ("LOGIN", "login"),
        };
        Some(
            div()
                .absolute()
                .bottom(px(24. - 80. * (1. - nivel)))
                .opacity(nivel)
                .left_6()
                .right_6()
                .flex()
                .justify_center()
                .child(
                    painel()
                        .relative()
                        .occlude()
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .w_full()
                        .max_w(px(1600.))
                        .bg(rgb(0x101010))
                        .p_3()
                        .flex()
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(self.imagem_instancia(instancia, 44.))
                                .child(
                                    div()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_ellipsis()
                                                .font_weight(FontWeight::BOLD)
                                                .child(instancia.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_ellipsis()
                                                .text_xs()
                                                .text_color(rgba(0xffffff80))
                                                .child(versao(instancia)),
                                        )
                                        .children(self.indicador_execucoes(&id, altura, cx)),
                                ),
                        )
                        .child(
                            base_acao("jogar-barra", rotulo, imagem)
                                .h(px(48.))
                                .min_w(px(144.))
                                .font_family("Minecraft Ten")
                                .text_size(px(20.))
                                .when(!rodando, |b| {
                                    b.hover(|s| {
                                        if self.conta.is_some() {
                                            s.bg(self.acento().claro())
                                        } else {
                                            s.bg(rgb(0x252525)).text_color(rgb(0xffffff))
                                        }
                                    })
                                })
                                .when(rodando, |b| {
                                    b.bg(rgba(0x34d3991a))
                                        .border_color(rgba(0x34d39940))
                                        .text_color(rgb(0x6ee7b7))
                                        .hover(|s| {
                                            s.bg(rgba(0xf871711a))
                                                .border_color(rgba(0xf8717166))
                                                .text_color(rgb(0xfca5a5))
                                        })
                                })
                                .when(!rodando && self.conta.is_some(), |botao| {
                                    botao
                                        .bg(self.acento().normal())
                                        .border_color(self.acento().claro())
                                        .text_color(rgb(0x07120a))
                                })
                                .on_click(cx.listener(move |tela, _, janela, cx| {
                                    tela.jogar_barra(id.clone(), janela, cx)
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .justify_end()
                                .child(self.opcoes_barra(instancia, cx)),
                        )
                        .when(self.barra_jogo.saindo(), |barra| {
                            barra.child(div().absolute().inset_0().occlude())
                        }),
                ),
        )
    }

    pub(super) fn abrir_pasta(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(estado) = &self.estado {
            if let Err(erro) =
                instancias_basicas::abrir_pasta_instancia(estado, id.to_owned(), None)
            {
                self.mostrar_erro(erro, cx);
            }
        }
    }
}

// O GPUI 0.2.2 pode encurtar o trecho em negrito durante uma medição
// provisória. Calcule as reticências só depois de conhecer a largura final.
fn nome_instancia(nome: &str, lista: bool) -> impl IntoElement {
    let nome: gpui::SharedString = super::componentes::texto_externo(nome)
        .replace(['\r', '\n'], " ")
        .into();
    let tamanho = px(if lista { 14. } else { 12. });
    let altura = px(if lista { 20. } else { 16. });
    div()
        .min_w_0()
        .overflow_hidden()
        .font_weight(FontWeight::BOLD)
        .when(lista, |d| d.flex_1())
        .when(!lista, |d| d.mt_2().w_full())
        .child(
            gpui::canvas(
                move |limites, janela, cx| {
                    let estilo = janela.text_style();
                    let texto = cx
                        .text_system()
                        .line_wrapper(estilo.font(), tamanho)
                        .truncate_line(nome, limites.size.width, "…", &mut Vec::new());
                    let trecho = estilo.to_run(texto.len());
                    janela
                        .text_system()
                        .shape_line(texto, tamanho, &[trecho], None)
                },
                move |limites, linha, janela, cx| {
                    let mut origem = limites.origin;
                    if !lista {
                        origem.x += (limites.size.width - linha.width) * 0.5;
                    }
                    let _ = linha.paint(origem, altura, janela, cx);
                },
            )
            .w_full()
            .h(altura),
        )
}

pub(super) fn versao(instancia: &Instance) -> String {
    format!(
        "{} {}",
        instancia
            .loader_type
            .as_deref()
            .unwrap_or(&instancia.mc_type),
        instancia.version
    )
}
