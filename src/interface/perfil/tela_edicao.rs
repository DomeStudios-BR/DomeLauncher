use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, Div, FontWeight, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, StatefulInteractiveElement, Styled, StyledImage,
};
use gpui_component::input::Input;

use super::super::componentes::{acao, icone};
use super::{
    edicao::{AlvoImagem, Edicao},
    imagem_publica, item, painel, secao, Launcher, PerfilSocialLauncherApi,
};

impl Launcher {
    pub(super) fn botoes_midia_perfil(
        &self,
        alvo: AlvoImagem,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let edicao = self.perfil_tela.edicao.as_ref()?;
        let (rotulo, possui_imagem) = match alvo {
            AlvoImagem::Avatar => ("Trocar", edicao.avatar.url.is_some()),
            AlvoImagem::Banner => ("Trocar banner", edicao.banner.url.is_some()),
        };
        let ativo = !edicao.salvando && !edicao.carregando_imagem;
        Some(
            div()
                .absolute()
                .bottom_2()
                .right_2()
                .flex()
                .gap_1()
                .child(
                    acao(rotulo, rotulo, "imagem")
                        .when(ativo, |botao| {
                            botao.on_click(cx.listener(move |tela, _, _, cx| {
                                tela.escolher_imagem_perfil(alvo, cx)
                            }))
                        })
                        .when(!ativo, |botao| botao.opacity(0.5)),
                )
                .when(possui_imagem, |area| {
                    area.child(
                        acao(("remover-midia", alvo as u32), "Remover", "lixeira")
                            .when(ativo, |botao| {
                                botao.on_click(cx.listener(move |tela, _, _, cx| {
                                    tela.remover_imagem_perfil(alvo, cx);
                                }))
                            })
                            .when(!ativo, |botao| botao.opacity(0.5)),
                    )
                }),
        )
    }

    pub(super) fn barra_edicao_perfil(&self, cx: &mut Context<Self>) -> Option<Div> {
        let edicao = self.perfil_tela.edicao.as_ref()?;
        Some(
            painel()
                .p_3()
                .flex()
                .gap_3()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .child("Editando perfil"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if self.perfil_tela.erro_edicao.is_some() {
                                    rgba(0xfca5a5ff)
                                } else {
                                    rgba(0xffffff80)
                                })
                                .child(
                                    self.perfil_tela
                                        .erro_edicao
                                        .as_deref()
                                        .unwrap_or(
                                            "Escolha até 4 emblemas. O primeiro é o destaque.",
                                        )
                                        .to_owned(),
                                ),
                        ),
                )
                .child(acao("descartar-apresentacao", "Cancelar", "fechar").when(
                    !edicao.salvando,
                    |botao| {
                        botao.on_click(cx.listener(|tela, _, _, cx| {
                            tela.fechar_edicao_perfil(cx);
                        }))
                    },
                ))
                .child(
                    acao(
                        "salvar-apresentacao",
                        if edicao.salvando {
                            "Salvando..."
                        } else {
                            "Salvar alterações"
                        },
                        "checagem",
                    )
                    .bg(self.acento().normal())
                    .text_color(rgb(0x141414))
                    .when(
                        !edicao.salvando && !edicao.carregando_imagem,
                        |botao| {
                            botao.on_click(
                                cx.listener(|tela, _, _, cx| tela.salvar_apresentacao_perfil(cx)),
                            )
                        },
                    ),
                ),
        )
    }

    pub(super) fn bio_perfil(
        &self,
        dados: &PerfilSocialLauncherApi,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if let Some(edicao) = &self.perfil_tela.edicao {
            let total = self.perfil_tela.bio.read(cx).value().chars().count();
            div()
                .mt_2()
                .child(Input::new(&self.perfil_tela.bio).disabled(edicao.salvando))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgba(0xffffff66))
                        .child(format!("{total} / 140")),
                )
        } else {
            div()
                .mt_2()
                .text_sm()
                .text_color(rgba(0xffffffb3))
                .child(dados.bio.clone())
        }
    }

    pub(super) fn emblemas_perfil(
        &self,
        dados: &PerfilSocialLauncherApi,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(edicao) = &self.perfil_tela.edicao else {
            return div().flex().gap_2().children(
                dados
                    .emblemas_exibidos
                    .iter()
                    .enumerate()
                    .take(4)
                    .map(|(i, emblema)| {
                        div()
                            .size(px(34.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_1()
                            .border_color(if i == 0 {
                                self.acento().normal()
                            } else {
                                rgba(0xffffff19)
                            })
                            .children(
                                imagem_publica(&emblema.imagem_url)
                                    .map(|img| img.size(px(24.)).object_fit(ObjectFit::Contain)),
                            )
                            .when(imagem_publica(&emblema.imagem_url).is_none(), |emblema| {
                                emblema.child(icone("estrela", 16.))
                            })
                    }),
            );
        };
        let mut emblemas: Vec<_> = dados.emblemas.iter().collect();
        emblemas.sort_by_key(|e| {
            edicao
                .emblemas
                .iter()
                .position(|id| id == &e.emblema_id)
                .unwrap_or(usize::MAX)
        });
        div()
            .flex()
            .gap_1()
            .flex_wrap()
            .when(emblemas.is_empty(), |area| {
                area.text_xs().child("Nenhum emblema conquistado.")
            })
            .children(emblemas.into_iter().map(|emblema| {
                let id = emblema.emblema_id.clone();
                let ordem = edicao.emblemas.iter().position(|atual| atual == &id);
                let total = edicao.emblemas.len();
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!("emblema-{id}")))
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(rgba(0xffffff26))
                            .text_size(px(10.))
                            .cursor_pointer()
                            .focusable()
                            .tab_stop(true)
                            .when(ordem.is_some(), |bloco| {
                                bloco.border_color(self.acento().normal())
                            })
                            .children(
                                imagem_publica(&emblema.imagem_url)
                                    .map(|img| img.size(px(18.)).object_fit(ObjectFit::Contain)),
                            )
                            .child(emblema.nome.clone())
                            .children(ordem.map(|i| div().child((i + 1).to_string())))
                            .on_click(cx.listener(move |tela, _, _, cx| {
                                if let Some(edicao) = tela
                                    .perfil_tela
                                    .edicao
                                    .as_mut()
                                    .filter(|edicao| !edicao.salvando)
                                {
                                    Edicao::alternar(&mut edicao.emblemas, &id, 4);
                                    cx.notify();
                                }
                            })),
                    )
                    .children(ordem.map(|i| {
                        div().flex().gap_1().children(
                            [
                                (i.checked_sub(1), "chevronEsquerda"),
                                (Some(0), "estrela"),
                                ((i + 1 < total).then_some(i + 1), "chevronDireita"),
                            ]
                            .into_iter()
                            .enumerate()
                            .filter_map(
                                |(acao, (destino, simbolo))| {
                                    let destino = destino.filter(|d| *d != i)?;
                                    Some(
                                        div()
                                            .id(("ordem-emblema", i * 3 + acao))
                                            .px_1()
                                            .py_1()
                                            .cursor_pointer()
                                            .child(icone(simbolo, 9.))
                                            .on_click(cx.listener(move |tela, _, _, cx| {
                                                if let Some(edicao) =
                                                    tela.perfil_tela.edicao.as_mut().filter(|e| {
                                                        !e.salvando
                                                            && e.emblemas.len() > i.max(destino)
                                                    })
                                                {
                                                    let id = edicao.emblemas.remove(i);
                                                    edicao.emblemas.insert(destino, id);
                                                    cx.notify();
                                                }
                                            })),
                                    )
                                },
                            ),
                        )
                    }))
            }))
    }

    pub(super) fn instancias_perfil_editaveis(
        &self,
        dados: &PerfilSocialLauncherApi,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(edicao) = &self.perfil_tela.edicao else {
            return secao("Instâncias").children(dados.instancias_favoritas.iter().map(|i| {
                item(i.nome.clone(), format!("{} · {}", i.carregador, i.versao)).children(
                    i.icone_url
                        .as_deref()
                        .and_then(imagem_publica)
                        .map(|img| img.size(px(38.)).object_fit(ObjectFit::Contain)),
                )
            }));
        };
        let opcoes = dados
            .instancias_favoritas
            .iter()
            .map(|i| (&i.id, &i.nome))
            .chain(
                self.instancias
                    .iter()
                    .filter(|i| !dados.instancias_favoritas.iter().any(|p| p.id == i.id))
                    .map(|i| (&i.id, &i.name)),
            );
        secao("Instâncias favoritas")
            .child(div().text_xs().child("Escolha até 3 instâncias"))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(opcoes.map(|(id, nome)| {
                        opcao(
                            "instancia-perfil",
                            id,
                            nome,
                            edicao.instancias.iter().position(|i| i == id),
                        )
                        .on_click(cx.listener({
                            let id = id.clone();
                            move |tela, _, _, cx| {
                                if let Some(edicao) =
                                    tela.perfil_tela.edicao.as_mut().filter(|e| !e.salvando)
                                {
                                    Edicao::alternar(&mut edicao.instancias, &id, 3);
                                    cx.notify();
                                }
                            }
                        }))
                    })),
            )
    }
}

pub(super) fn opcao(acao: &str, id: &str, nome: &str, ordem: Option<usize>) -> gpui::Stateful<Div> {
    div()
        .id(gpui::SharedString::from(format!("{acao}-{id}")))
        .flex()
        .px_3()
        .py_2()
        .gap_2()
        .items_center()
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .border_1()
        .border_color(rgba(0xffffff22))
        .text_xs()
        .when(ordem.is_some(), |d| {
            d.bg(rgba(0x34d39919)).border_color(rgb(0x34d399))
        })
        .child(div().truncate().child(nome.to_owned()))
        .child(ordem.map_or_else(|| "+".into(), |i| (i + 1).to_string()))
}
