use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, relative, rgb, rgba, Context, Div, ElementId, ExternalPaths, FontWeight,
    InteractiveElement, IntoElement, MouseButton, ObjectFit, ParentElement, Pixels, SharedString,
    Stateful, StatefulInteractiveElement, Styled, StyledImage,
};
use gpui_component::input::Input;

use crate::skin::{textura::SKINS_PADRAO, Variante};

use super::super::{
    componentes::{acao, icone, painel},
    rolagem,
};
use super::{CartaoSkin, Launcher, ModoEditor, MINIATURAS_PADRAO};

impl Launcher {
    pub(in crate::interface) fn render_skins(
        &self,
        largura: Pixels,
        altura: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(nome) = &self.conta else {
            return div()
                .min_h((altura - px(188.)).max(px(300.)))
                .flex()
                .items_center()
                .justify_center()
                .px_6()
                .child(
                    painel()
                        .w_full()
                        .max_w(px(512.))
                        .text_center()
                        .rounded(px(16.))
                        .p_8()
                        .bg(rgb(0x121214))
                        .child(
                            div()
                                .text_2xl()
                                .font_weight(FontWeight::BOLD)
                                .child("Faça login para gerenciar skins"),
                        )
                        .child(
                            div()
                                .mt_2()
                                .text_sm()
                                .text_color(rgba(0xffffff8c))
                                .child("Entre com sua conta Microsoft para enviar e trocar skins."),
                        ),
                );
        };

        let skin = &self.skins;
        let vertical = largura < px(1024.);
        div()
            .w_full()
            .max_w(px(900.))
            .mx_auto()
            .p_8()
            .flex()
            .gap_8()
            .when(vertical, |painel| painel.flex_col())
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .when(!vertical, |painel| painel.w(relative(1. / 3.5)))
                    .child(
                        div()
                            .mb_4()
                            .rounded(px(4.))
                            .bg(rgba(0x00000066))
                            .border_1()
                            .border_color(rgba(0xffffff0d))
                            .px_3()
                            .py_1()
                            .text_xs()
                            .text_color(rgba(0xffffffb3))
                            .child(nome.clone()),
                    )
                    .child(
                        div()
                            .h(px(400.))
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if skin.visual.is_some() {
                                skin.previa.clone().into_any_element()
                            } else if skin.consultando {
                                div()
                                    .text_color(rgb(0x34d399))
                                    .child(icone("carregando", 32.))
                                    .into_any_element()
                            } else {
                                div()
                                    .text_xs()
                                    .text_color(rgba(0xffffff73))
                                    .child("Prévia indisponível")
                                    .into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .mt_4()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgba(0xffffff33))
                            .child("ARRASTE PARA GIRAR"),
                    )
                    .child(
                        opcao("trocar-capa", false)
                            .child("Trocar capa")
                            .mt_6()
                            .rounded(px(8.))
                            .bg(rgb(0x1c1c1c))
                            .px_4()
                            .py_2()
                            .text_sm()
                            .on_click(cx.listener(|tela, _, janela, cx| {
                                tela.abrir_editor_skin(ModoEditor::Capa, None, janela, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pr_4()
                    .flex()
                    .flex_col()
                    .gap_8()
                    .children(
                        skin.erro
                            .as_ref()
                            .or(skin.mensagem.as_ref())
                            .map(|mensagem| {
                                let erro = skin.erro.is_some();
                                painel()
                                    .px_4()
                                    .py_3()
                                    .rounded(px(12.))
                                    .text_sm()
                                    .border_color(rgba(if erro { 0xf871714d } else { 0x34d3994d }))
                                    .bg(rgba(if erro { 0xef444419 } else { 0x10b98119 }))
                                    .text_color(rgb(if erro { 0xfecaca } else { 0xa7f3d0 }))
                                    .child(mensagem.clone())
                            }),
                    )
                    .child(
                        div().child(titulo_secao("Skins salvas")).child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_4()
                                .child(self.adicionar_skin(cx))
                                .children(
                                    skin.biblioteca
                                        .iter()
                                        .map(|skin| self.cartao_skin(skin, cx)),
                                ),
                        ),
                    )
                    .child(div().child(titulo_secao("Skins padrão")).child(
                        div().flex().flex_wrap().gap_4().children(
                            SKINS_PADRAO.iter().enumerate().map(|(indice, skin)| {
                                let miniatura = MINIATURAS_PADRAO[indice].clone();
                                painel()
                                    .id(("skin-padrao", indice))
                                    .group("cartao-skin-padrao")
                                    .relative()
                                    .w(px(68.))
                                    .h(px(80.))
                                    .rounded(px(12.))
                                    .bg(rgb(0x121214))
                                    .border_color(rgba(0xffffff0d))
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|estilo| {
                                        estilo.border_color(rgba(0xffffff33)).bg(rgb(0x1a1a1c))
                                    })
                                    .children(miniatura.map(|miniatura| {
                                        div()
                                            .relative()
                                            .w(px(33.))
                                            .h(px(66.))
                                            .child(
                                                img(miniatura.clone()).size_full().grayscale(true),
                                            )
                                            .child(
                                                img(miniatura)
                                                    .absolute()
                                                    .inset_0()
                                                    .size_full()
                                                    .opacity(0.)
                                                    .group_hover("cartao-skin-padrao", |estilo| {
                                                        estilo.opacity(1.)
                                                    }),
                                            )
                                    }))
                                    .child(
                                        div()
                                            .absolute()
                                            .bottom_1()
                                            .left_0()
                                            .right_0()
                                            .text_center()
                                            .text_size(px(10.))
                                            .opacity(0.)
                                            .group_hover("cartao-skin-padrao", |estilo| {
                                                estilo.opacity(1.)
                                            })
                                            .child(skin.name.clone()),
                                    )
                                    .when(
                                        self.skins.operacao.as_deref()
                                            == Some(format!("padrao:{indice}").as_str()),
                                        |cartao| cartao.child(carregamento_cartao()),
                                    )
                                    .on_click(cx.listener(move |tela, _, _, cx| {
                                        tela.aplicar_padrao(indice, cx)
                                    }))
                            }),
                        ),
                    )),
            )
    }

    fn adicionar_skin(&self, cx: &mut Context<Self>) -> impl IntoElement {
        painel()
            .id("adicionar-skin")
            .w(px(84.))
            .h(px(99.))
            .rounded(px(12.))
            .border_2()
            .border_dashed()
            .bg(rgb(0x121214))
            .cursor_pointer()
            .hover(|estilo| estilo.bg(rgb(0x18181b)).border_color(rgba(0xffffff33)))
            .drag_over::<ExternalPaths>(|estilo, _, _, _| {
                estilo.bg(rgba(0x10b9811a)).border_color(rgb(0x10b981))
            })
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .child(
                div()
                    .size(px(40.))
                    .rounded_full()
                    .bg(rgba(0xffffff0d))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgba(0xffffff80))
                    .child(icone("mais", 21.)),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgba(0xffffff80))
                    .text_center()
                    .line_height(px(13.))
                    .child("Adicionar\nskin"),
            )
            .on_drop(cx.listener(|tela, caminhos: &ExternalPaths, janela, cx| {
                if let Some(arquivo) = caminhos.paths().first() {
                    tela.receber_arquivo_skin(arquivo.clone(), janela, cx);
                }
            }))
            .on_click(cx.listener(|tela, _, janela, cx| {
                tela.abrir_editor_skin(ModoEditor::Skin, None, janela, cx)
            }))
    }

    fn cartao_skin(&self, skin: &CartaoSkin, cx: &mut Context<Self>) -> impl IntoElement {
        let registro = &skin.registro;
        let id = registro.id.clone();
        let contexto = id.clone();
        let atual = self
            .skins
            .visual
            .as_ref()
            .is_some_and(|visual| visual.id == id);
        painel()
            .id(SharedString::from(format!("skin-salva-{id}")))
            .w(px(84.))
            .h(px(99.))
            .relative()
            .rounded(px(12.))
            .border_2()
            .overflow_hidden()
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .bg(if atual { rgb(0x14211c) } else { rgb(0x121214) })
            .border_color(if atual {
                rgba(0x10b981b3)
            } else {
                rgba(0xffffff14)
            })
            .hover(|estilo| estilo.border_color(rgba(0xffffff33)))
            .child(
                img(skin.miniatura.clone())
                    .w(px(40.))
                    .h(px(80.))
                    .object_fit(ObjectFit::Contain),
            )
            .when(
                self.skins.operacao.as_deref() == Some(id.as_str()),
                |cartao| cartao.child(carregamento_cartao()),
            )
            .on_click(cx.listener(move |tela, evento: &gpui::ClickEvent, _, cx| {
                if tela.skins.operacao.is_none() {
                    tela.skins.menu = Some((id.clone(), evento.position()));
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |tela, evento: &gpui::MouseDownEvent, _, cx| {
                    if tela.skins.operacao.is_none() {
                        tela.skins.menu = Some((contexto.clone(), evento.position));
                        cx.notify();
                    }
                }),
            )
    }

    pub(in crate::interface) fn sobreposicoes_skins(
        &self,
        tamanho: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .absolute()
            .inset_0()
            .children(self.skins.menu.as_ref().and_then(|(id, posicao)| {
                self.skins
                    .biblioteca
                    .iter()
                    .find(|skin| skin.registro.id == *id)
                    .map(|skin| self.menu_skin(skin, *posicao, tamanho, cx))
            }))
            .children(self.skins.editor.is_some().then(|| {
                crate::interface::animacoes::camada(
                    "entrada-skin",
                    self.editor_skin(tamanho.height, cx),
                    0.,
                    0.,
                )
            }))
    }

    pub(in crate::interface) fn tem_sobreposicao_skin(&self) -> bool {
        self.skins.menu.is_some() || self.skins.editor.is_some()
    }

    fn menu_skin(
        &self,
        skin: &CartaoSkin,
        posicao: gpui::Point<Pixels>,
        tamanho: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let registro = skin.registro.clone();
        let editar = registro.clone();
        let baixar = registro.clone();
        let excluir = registro.clone();
        let atual = self
            .skins
            .visual
            .as_ref()
            .is_some_and(|visual| visual.id == registro.id);
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("fechar-menu-skin")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_click(cx.listener(|tela, _, _, cx| {
                        tela.fechar_skin(cx);
                    })),
            )
            .child(
                painel()
                    .absolute()
                    .left(posicao.x.clamp(px(0.), tamanho.width - px(225.)))
                    .top(posicao.y.clamp(px(0.), tamanho.height - px(208.)))
                    .w(px(220.))
                    .p_2()
                    .rounded(px(9.))
                    .bg(rgb(0x18181b))
                    .occlude()
                    .child(
                        div()
                            .p_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .child(skin.registro.nome.clone()),
                            )
                            .child(div().text_xs().text_color(rgba(0xffffff8c)).child(
                                if skin.registro.variante == Variante::Slim {
                                    "Modelo slim"
                                } else {
                                    "Modelo padrão"
                                },
                            )),
                    )
                    .child(
                        item_menu(
                            "aplicar-skin-salva",
                            if atual { "Atual" } else { "Aplicar" },
                            "checagem",
                        )
                        .text_color(rgb(0x6ee7b7))
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            if !atual {
                                tela.aplicar_salva(registro.clone(), cx);
                            }
                        })),
                    )
                    .child(
                        item_menu("baixar-skin-salva", "Baixar PNG", "download").on_click(
                            cx.listener(move |tela, _, _, cx| {
                                tela.exportar_skin(baixar.clone(), cx)
                            }),
                        ),
                    )
                    .child(
                        item_menu("editar-skin-salva", "Editar", "lapis").on_click(cx.listener(
                            move |tela, _, janela, cx| {
                                tela.abrir_editor_skin(
                                    ModoEditor::Skin,
                                    Some(editar.clone()),
                                    janela,
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        item_menu(
                            "excluir-skin-salva",
                            if atual { "Em uso" } else { "Excluir da lista" },
                            "lixeira",
                        )
                        .text_color(rgba(if atual { 0xffffff5c } else { 0xfca5a5ff }))
                        .on_click(cx.listener(
                            move |tela, _, janela, cx| {
                                if !atual {
                                    tela.confirmar_excluir_skin(excluir.clone(), janela, cx);
                                }
                            },
                        )),
                    ),
            )
    }

    fn editor_skin(&self, altura: Pixels, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.skins.editor.as_ref().expect("Editor aberto");
        let editando = editor.salva.is_some();
        let capa = editor.modo == ModoEditor::Capa;
        let rotulo = if capa {
            "Escolher capa"
        } else if editando {
            "Editar skin salva"
        } else {
            "Editar skin"
        };
        let aplicar = if self.skins.operacao.is_some() {
            "Atualizando…"
        } else if capa {
            "Aplicar capa"
        } else if editando {
            "Salvar alterações"
        } else {
            "Aplicar skin"
        };
        div()
            .absolute()
            .inset_0()
            .occlude()
            .p_4()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x000000cc))
            .child(
                painel()
                    .w_full()
                    .max_w(px(768.))
                    .max_h(altura * 0.88)
                    .relative()
                    .flex()
                    .overflow_hidden()
                    .rounded(px(16.))
                    .bg(rgb(0x111113))
                    .child(
                        div()
                            .w(relative(0.4))
                            .flex_shrink_0()
                            .min_h(px(288.))
                            .bg(rgb(0x131817))
                            .border_r_1()
                            .border_color(rgba(0xffffff14))
                            .relative()
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .child(self.skins.previa_editor.clone()),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .bottom_4()
                                    .left_0()
                                    .right_0()
                                    .text_center()
                                    .text_size(px(9.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgba(0xffffff40))
                                    .child("ARRASTE PARA VISUALIZAR"),
                            ),
                    )
                    .child(rolagem::suave(
                        "rolagem-editor-skin",
                        div()
                            .min_w_0()
                            .flex_1()
                            .max_h(altura * 0.88)
                            .p_6()
                            .flex()
                            .flex_col()
                            .gap_5()
                            .child(
                                div()
                                    .pr_8()
                                    .child(
                                        div()
                                            .text_color(rgba(0x34d399bf))
                                            .text_size(px(9.))
                                            .font_weight(FontWeight::BLACK)
                                            .child("APARÊNCIA"),
                                    )
                                    .child(
                                        div()
                                            .mt_1()
                                            .text_xl()
                                            .font_weight(FontWeight::BOLD)
                                            .child(rotulo),
                                    ),
                            )
                            .when(!capa, |painel| painel.child(self.campos_skin(cx)))
                            .when(capa, |painel| painel.child(self.campos_capa(cx)))
                            .child(
                                acao("aplicar-editor-skin", aplicar, "checagem")
                                    .rounded(px(12.))
                                    .w_full()
                                    .py_3()
                                    .text_sm()
                                    .bg(rgb(0x10b981))
                                    .text_color(rgb(0x07120a))
                                    .on_click(
                                        cx.listener(|tela, _, _, cx| tela.salvar_editor_skin(cx)),
                                    ),
                            )
                            .children(editor.erro.as_ref().map(|erro| {
                                div()
                                    .text_center()
                                    .text_xs()
                                    .text_color(rgb(0xfca5a5))
                                    .child(erro.clone())
                            })),
                    ))
                    .child(
                        div()
                            .id("fechar-editor-skin")
                            .absolute()
                            .right_4()
                            .top_4()
                            .p_2()
                            .cursor_pointer()
                            .text_color(rgba(0xffffff66))
                            .hover(|estilo| estilo.text_color(rgb(0xffffff)))
                            .child(icone("fechar", 19.))
                            .on_click(cx.listener(|tela, _, _, cx| {
                                tela.fechar_skin(cx);
                            })),
                    )
                    .map(|painel| {
                        crate::interface::animacoes::painel(
                            "abrir-skin",
                            painel,
                            px(768.),
                            0.04,
                            12.,
                        )
                    }),
            )
    }

    fn campos_skin(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.skins.editor.as_ref().expect("Editor aberto");
        let textura = editor
            .arquivo
            .as_ref()
            .map_or("Skin atual", |arquivo| arquivo.nome.as_str())
            .to_owned();
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .child(rotulo("Nome da skin"))
                    .child(Input::new(&self.skins.nome)),
            )
            .child(
                div()
                    .child(
                        div()
                            .mb_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgba(0xffffffa6))
                                    .child("Textura"),
                            )
                            .child(
                                acao(
                                    "escolher-png-skin",
                                    if self.skins.arquivo_pendente {
                                        "Carregando…"
                                    } else if editor.arquivo.is_some() {
                                        "Substituir"
                                    } else {
                                        "Escolher PNG"
                                    },
                                    "upload",
                                )
                                .rounded(px(8.))
                                .py_1()
                                .on_click(cx.listener(
                                    |tela, _, janela, cx| tela.selecionar_png(janela, cx),
                                )),
                            ),
                    )
                    .child(
                        painel()
                            .py_2()
                            .px_3()
                            .rounded(px(8.))
                            .text_ellipsis()
                            .bg(rgba(0x00000033))
                            .text_xs()
                            .text_color(rgba(0xffffff80))
                            .child(textura),
                    ),
            )
            .child(
                div().child(rotulo("Braços")).child(
                    div().flex().gap_2().children(
                        [
                            (Variante::Classica, "Normal", "normal-skin"),
                            (Variante::Slim, "Slim", "slim-skin"),
                        ]
                        .into_iter()
                        .map(|(variante, titulo, id)| {
                            opcao(id, editor.variante == variante)
                                .flex_1()
                                .py_2()
                                .child(titulo)
                                .on_click(cx.listener(move |tela, _, _, cx| {
                                    if tela.skins.operacao.is_some() {
                                        return;
                                    }
                                    let Some(editor) = tela.skins.editor.as_mut() else {
                                        return;
                                    };
                                    editor.variante = variante;
                                    editor.erro = None;
                                    tela.atualizar_previa_editor(cx);
                                    cx.notify();
                                }))
                        }),
                    ),
                ),
            )
    }

    fn campos_capa(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.skins.editor.as_ref().expect("Editor aberto");
        let capas = self
            .skins
            .visual
            .as_ref()
            .map_or(&[][..], |visual| &visual.fonte.cosmeticos.capes);
        let selecionada = editor.capa.as_deref();
        div()
            .child(rotulo("Capa"))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        opcao("sem-capa", selecionada.is_none())
                            .w(px(105.))
                            .h(px(64.))
                            .text_center()
                            .child("Sem capa")
                            .on_click(cx.listener(|tela, _, _, cx| tela.selecionar_capa(None, cx))),
                    )
                    .children(capas.iter().map(|capa| {
                        let id = capa.id.clone();
                        let miniatura =
                            self.skins.capas.get(&id).map(|capa| capa.miniatura.clone());
                        opcao(
                            SharedString::from(format!("capa-{id}")),
                            selecionada == Some(id.as_str()),
                        )
                        .relative()
                        .w(px(105.))
                        .h(px(64.))
                        .p_2()
                        .overflow_hidden()
                        .children(miniatura.map(|imagem| {
                            img(imagem)
                                .h(px(52.))
                                .w(px(35.))
                                .object_fit(ObjectFit::Contain)
                        }))
                        .child(
                            div()
                                .absolute()
                                .left_1()
                                .right_1()
                                .bottom_1()
                                .text_center()
                                .text_ellipsis()
                                .text_size(px(8.))
                                .child(if capa.alias.is_empty() {
                                    "Capa".into()
                                } else {
                                    capa.alias.clone()
                                }),
                        )
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            tela.selecionar_capa(Some(id.clone()), cx)
                        }))
                    })),
            )
            .when(capas.is_empty(), |painel| {
                painel.child(
                    div()
                        .mt_2()
                        .text_xs()
                        .text_color(rgba(0xffffff66))
                        .child("Sua conta não possui capas disponíveis."),
                )
            })
    }

    fn selecionar_capa(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if self.skins.operacao.is_some() {
            return;
        }
        if let Some(editor) = &mut self.skins.editor {
            editor.capa = id;
            self.atualizar_previa_editor(cx);
            cx.notify();
        }
    }
}

fn titulo_secao(titulo: &'static str) -> Div {
    div()
        .mb_4()
        .text_lg()
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(0xffffffe6))
        .child(titulo)
}

fn rotulo(titulo: &'static str) -> Div {
    div()
        .mb_2()
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(0xffffffa6))
        .child(titulo)
}

fn opcao(id: impl Into<ElementId>, selecionada: bool) -> Stateful<Div> {
    painel()
        .id(id)
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(rgba(if selecionada { 0x34d39914 } else { 0xffffff08 }))
        .border_color(rgba(if selecionada { 0x34d3994d } else { 0xffffff14 }))
        .text_color(rgba(if selecionada { 0xa7f3d0ff } else { 0xffffff80 }))
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .hover(|estilo| {
            estilo
                .border_color(rgba(0xffffff33))
                .text_color(rgb(0xffffff))
        })
}

fn item_menu(id: &'static str, texto: &'static str, simbolo: &'static str) -> Stateful<Div> {
    acao(id, texto, simbolo)
        .w_full()
        .justify_start()
        .bg(rgb(0x18181b))
        .border_0()
}

fn carregamento_cartao() -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(0x000000a6))
        .text_color(rgb(0x34d399))
        .child(icone("carregando", 20.))
}
