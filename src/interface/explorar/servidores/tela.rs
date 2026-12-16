use std::{sync::Arc, time::Duration};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, Animation, AnimationExt, Context, Div, ElementId, Focusable,
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ObjectFit, ParentElement, Pixels,
    SharedString, Stateful, StatefulInteractiveElement, Styled, StyledImage,
};
use gpui_component::{input::Input, select::Select, Icon};

use super::{Fonte, Seletor, Servidor};
use crate::interface::{
    componentes::{icone, painel},
    Launcher,
};

impl Launcher {
    pub(in crate::interface::explorar) fn render_servidores(
        &self,
        largura: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let estado = &self.explorar.servidores;
        let colunas = if largura >= px(1536.) {
            3
        } else if largura >= px(1024.) {
            2
        } else {
            1
        };
        let resultado = match &estado.resultado {
            None => div().child(
                grade((0..6).map(|_| cartao_esqueleto()).collect(), colunas).with_animation(
                    "servidores-carregando",
                    Animation::new(Duration::from_secs(2)).repeat(),
                    |grade, progresso| {
                        grade.opacity(1. - 0.35 * (progresso * std::f32::consts::PI).sin())
                    },
                ),
            ),
            Some(Err(erro)) => painel()
                .bg(rgb(0x171717))
                .p_4()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(erro.clone())
                .child(
                    botao("servidores-tentar", "Tentar novamente", None)
                        .on_click(cx.listener(|tela, _, _, cx| tela.consultar_servidores(cx))),
                ),
            Some(Ok(resultado)) => div()
                .flex()
                .flex_col()
                .gap_6()
                .when(resultado.falha_parcial, |lista| {
                    lista.child(
                        div().flex().child(
                            botao(
                                "servidores-tentar",
                                "Uma das fontes está indisponível. Tentar novamente",
                                None,
                            )
                            .whitespace_normal()
                            .on_click(cx.listener(|tela, _, _, cx| tela.consultar_servidores(cx))),
                        ),
                    )
                })
                .when(resultado.servidores.is_empty(), |lista| {
                    lista.child(
                        painel()
                            .bg(rgb(0x171717))
                            .p_6()
                            .text_center()
                            .text_sm()
                            .text_color(rgba(0xffffff99))
                            .child("Nenhum servidor encontrado."),
                    )
                })
                .child(grade(
                    resultado
                        .servidores
                        .iter()
                        .map(|s| self.cartao_servidor(s, cx))
                        .collect(),
                    colunas,
                ))
                .when(
                    estado.consulta.pagina > 0 || resultado.total_paginas > 1,
                    |lista| lista.child(self.paginacao_servidores(resultado.total_paginas, cx)),
                ),
        };

        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .border_1()
                            .border_color(rgba(0xffffff1a))
                            .bg(rgba(0xffffff0d))
                            .h(px(54.))
                            .flex()
                            .items_center()
                            .px_0p5()
                            .child(
                                Input::new(&estado.busca).appearance(false).w_full().prefix(
                                    div()
                                        .mr_2()
                                        .text_color(rgba(0xffffff33))
                                        .child(icone("pesquisar", 20.)),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(self.abas_explorar(cx))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .flex_none()
                                    .max_w_full()
                                    .items_center()
                                    .gap_2()
                                    .child(filtro(&estado.fonte, 157.))
                                    .when(estado.consulta.fonte != Fonte::Dome, |filtros| {
                                        filtros
                                            .child(filtro(&estado.tipo, 150.))
                                            .child(filtro(&estado.ordenacao, 169.))
                                    }),
                            ),
                    ),
            )
            .child(resultado)
    }

    fn paginacao_servidores(&self, total: usize, cx: &mut Context<Self>) -> Div {
        let pagina = self.explorar.servidores.consulta.pagina;
        div()
            .flex()
            .justify_center()
            .items_center()
            .gap_3()
            .child(
                botao("servidores-anterior", "Anterior", None)
                    .when(pagina == 0, |b| b.opacity(0.4))
                    .when(pagina > 0, |b| {
                        b.on_click(cx.listener(|tela, _, _, cx| {
                            tela.explorar.servidores.consulta.pagina -= 1;
                            tela.consultar_servidores(cx);
                        }))
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgba(0xffffff99))
                    .child(format!("Página {}", pagina + 1)),
            )
            .child(
                botao("servidores-proxima", "Próxima", None)
                    .when(pagina + 1 >= total, |b| b.opacity(0.4))
                    .when(pagina + 1 < total, |b| {
                        b.on_click(cx.listener(|tela, _, _, cx| {
                            tela.explorar.servidores.consulta.pagina += 1;
                            tela.consultar_servidores(cx);
                        }))
                    }),
            )
    }

    fn cartao_servidor(&self, servidor: &Servidor, cx: &mut Context<Self>) -> Stateful<Div> {
        let estado = &self.explorar.servidores;
        let cor = self.acento();
        let chave = servidor.chave();
        let servidor = Arc::new(servidor.clone());
        let aviso = estado
            .aviso
            .as_ref()
            .filter(|(id, _)| *id == chave && estado.modal.is_none());
        let preparando = estado
            .preparacao
            .as_ref()
            .is_some_and(|p| p.servidor.chave() == chave);
        let bloqueado = servidor.exige_modpack() && estado.preparacao.is_some();
        let icone_remoto = estado.icones.get(&chave).cloned();

        let conteudo = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .min_w_0()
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
                            .text_color(rgba(0xffffff66))
                            .map(|p| match icone_remoto {
                                Some(imagem) => {
                                    p.child(img(imagem).size_full().object_fit(ObjectFit::Cover))
                                }
                                None => p.child(icone("globo", 24.)),
                            }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .map(|p| {
                                if servidor.dome {
                                    p.child(
                                        div()
                                            .text_lg()
                                            .line_height(px(24.))
                                            .font_weight(FontWeight::BOLD)
                                            .truncate()
                                            .child(servidor.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .line_height(px(16.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0x7dd3fc))
                                            .child("Dome"),
                                    )
                                } else {
                                    let alvo = servidor.clone();
                                    p.child(
                                        div()
                                            .id("link-modrinth")
                                            .flex()
                                            .min_w_0()
                                            .items_center()
                                            .gap_2()
                                            .text_size(px(13.))
                                            .line_height(px(20.))
                                            .font_weight(FontWeight::BOLD)
                                            .cursor_pointer()
                                            .focusable()
                                            .tab_stop(true)
                                            .hover(|b| b.text_color(cor.claro()))
                                            .on_click(cx.listener(move |tela, _, _, cx| {
                                                tela.abrir_servidor_no_modrinth(&alvo, cx)
                                            }))
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .truncate()
                                                    .child(servidor.name.clone()),
                                            )
                                            .child(icone("linkExterno", 14.)),
                                    )
                                }
                            })
                            .children(servidor.endereco().map(|endereco| {
                                div()
                                    .truncate()
                                    .text_xs()
                                    .line_height(px(16.))
                                    .text_color(rgba(0xffffff80))
                                    .child(endereco.to_owned())
                            }))
                            .child(div().mt_1().text_xs().line_height(px(16.)).map(|linha| {
                                if let Some(jogadores) =
                                    servidor.jogadores().filter(|j| j.players_online.is_some())
                                {
                                    let online =
                                        decimal(jogadores.players_online.unwrap_or_default());
                                    let total = jogadores
                                        .players_max
                                        .map(|maximo| format!(" / {}", decimal(maximo)))
                                        .unwrap_or_default();
                                    linha
                                        .text_color(cor.texto())
                                        .child(format!("{online}{total} jogadores"))
                                } else {
                                    linha
                                        .text_color(rgba(0xffffff80))
                                        .child("Status indisponível")
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .line_height(px(23.))
                    .text_color(rgba(0xffffff99))
                    .line_clamp(3)
                    .child(servidor.summary.clone()),
            )
            .children(servidor.modpack().map(|(projeto, versao)| {
                div()
                    .id("abrir-modpack-servidor")
                    .flex_none()
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .text_size(px(13.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(cor.texto())
                    .hover(|b| b.underline())
                    .child(format!("Modpack: {}", projeto.title))
                    .on_click(cx.listener(move |tela, _, _, cx| {
                        tela.abrir_projeto_com_versao(projeto.clone(), versao.clone(), cx);
                    }))
            }));

        div()
            .id(SharedString::from(chave))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .p_5()
            .border_1()
            .border_color(rgba(0xffffff0d))
            .bg(rgba(0xffffff0d))
            .hover(|p| p.border_color(rgba(0xffffff33)))
            .child(conteudo)
            .when(servidor.endereco().is_some(), |cartao| {
                let copia = servidor.clone();
                let adicionar = servidor.clone();
                let jogar = servidor.clone();
                cartao.child(
                    div()
                        .flex_shrink_0()
                        .pt_4()
                        .border_t_1()
                        .border_color(rgba(0xffffff0d))
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(botao("copiar-ip", "Copiar IP", Some("copia")).on_click(
                            cx.listener(move |tela, _, _, cx| tela.copiar_ip_servidor(&copia, cx)),
                        ))
                        .child(
                            botao("adicionar-servidor", "Adicionar", Some("mais")).on_click(
                                cx.listener(move |tela, _, janela, cx| {
                                    tela.escolher_instancia_servidor(
                                        adicionar.clone(),
                                        false,
                                        janela,
                                        cx,
                                    );
                                }),
                            ),
                        )
                        .child(
                            botao_base(
                                "jogar-servidor",
                                if preparando { "Preparando..." } else { "Jogar" },
                                Some("tocar"),
                            )
                            .border_color(cor.normal())
                            .bg(cor.normal())
                            .text_color(rgb(0x000000))
                            .hover(|b| b.bg(cor.claro()).text_color(rgb(0x000000)))
                            .when(bloqueado, |b| b.opacity(0.5))
                            .when(!bloqueado, |b| {
                                b.on_click(cx.listener(move |tela, _, janela, cx| {
                                    if jogar.exige_modpack() {
                                        tela.jogar_servidor_com_modpack(jogar.clone(), cx);
                                    } else {
                                        tela.escolher_instancia_servidor(
                                            jogar.clone(),
                                            true,
                                            janela,
                                            cx,
                                        );
                                    }
                                }))
                            }),
                        ),
                )
            })
            .children(aviso.map(|(_, mensagem)| {
                div()
                    .text_xs()
                    .text_color(rgba(0xffffffbf))
                    .child(match mensagem {
                        Ok(s) | Err(s) => s.clone(),
                    })
            }))
    }

    pub(in crate::interface) fn modal_servidor_catalogo(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let modal = self.explorar.servidores.modal.as_ref()?;
        let acao = if modal.jogar { "Jogar" } else { "Adicionar" };
        let titulo = if modal.jogar { "Jogar em" } else { acao };
        let mut indisponivel = if self.instancias.is_empty() {
            "Crie uma instância primeiro.".to_owned()
        } else {
            "Nenhuma instância tem uma versão compatível.".to_owned()
        };
        if let Some(versao) = modal.servidor.versao_recomendada() {
            indisponivel.push_str(&format!(" Versão recomendada: {versao}."));
        }
        let habilitado = modal.selecionada.is_some() && !modal.gravando;
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x000000a6))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    painel()
                        .id("modal-servidor")
                        .w(px(420.))
                        .max_w_full()
                        .p_5()
                        .bg(rgb(0x171717))
                        .flex()
                        .flex_col()
                        .gap_4()
                        .on_key_down(cx.listener(|tela, evento: &KeyDownEvent, janela, cx| {
                            if evento.keystroke.key != "tab" {
                                return;
                            }
                            let Some(modal) = tela.explorar.servidores.modal.as_ref() else {
                                return;
                            };
                            cx.stop_propagation();
                            if modal.gravando {
                                return;
                            }
                            let seletor = modal.instancia.read(cx).focus_handle(cx);
                            let focos = [
                                modal.tem_destinos.then_some(&seletor),
                                Some(&modal.foco_cancelar),
                                modal.selecionada.as_ref().map(|_| &modal.foco_confirmar),
                            ]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>();
                            let atual = focos.iter().position(|foco| foco.is_focused(janela));
                            let voltar = evento.keystroke.modifiers.shift;
                            let proximo = atual.map_or_else(
                                || if voltar { focos.len() - 1 } else { 0 },
                                |i| {
                                    if voltar {
                                        (i + focos.len() - 1) % focos.len()
                                    } else {
                                        (i + 1) % focos.len()
                                    }
                                },
                            );
                            focos[proximo].focus(janela);
                        }))
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .child(format!("{titulo} {}", modal.servidor.name)),
                        )
                        .when(modal.tem_destinos, |p| {
                            p.child(
                                div().h(px(36.)).child(
                                    seletor(&modal.instancia)
                                        .w_full()
                                        .h(px(36.))
                                        .placeholder("Selecione uma instância")
                                        .disabled(modal.gravando),
                                ),
                            )
                        })
                        .when(!modal.tem_destinos, |p| {
                            p.child(
                                div()
                                    .text_sm()
                                    .text_color(rgba(0xffffffa6))
                                    .child(indisponivel),
                            )
                        })
                        .children(modal.erro.as_ref().map(|erro| {
                            div()
                                .text_sm()
                                .text_color(rgb(0xfca5a5))
                                .child(erro.clone())
                        }))
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    botao("cancelar-servidor", "Cancelar", None)
                                        .track_focus(&modal.foco_cancelar)
                                        .when(!modal.gravando, |b| {
                                            b.on_click(cx.listener(|tela, _, janela, cx| {
                                                tela.fechar_modal_servidor(janela, cx);
                                            }))
                                        })
                                        .when(modal.gravando, |b| b.opacity(0.4)),
                                )
                                .child(
                                    botao(
                                        "confirmar-servidor",
                                        if modal.gravando { "Aguarde..." } else { acao },
                                        None,
                                    )
                                    .track_focus(&modal.foco_confirmar)
                                    .when(habilitado, |b| {
                                        b.on_click(cx.listener(|tela, _, janela, cx| {
                                            tela.confirmar_instancia_servidor(janela, cx)
                                        }))
                                    })
                                    .when(!habilitado, |b| b.opacity(0.4)),
                                ),
                        ),
                ),
        )
    }

    pub(in crate::interface) fn progresso_modpack_servidor(
        &self,
        recuo: Pixels,
    ) -> Option<impl IntoElement> {
        let preparacao = self.explorar.servidores.preparacao.as_ref()?;
        let progresso = preparacao.progresso.as_ref()?;
        Some(
            painel()
                .absolute()
                .bottom(px(24.))
                .right(recuo)
                .w(px(310.))
                .p_3()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .truncate()
                        .child(preparacao.nome.clone()),
                )
                .child(
                    div()
                        .mt_2()
                        .flex()
                        .justify_between()
                        .gap_1()
                        .text_xs()
                        .child(progresso.etapa.clone())
                        .child(format!("{}%", progresso.porcentagem)),
                )
                .child(
                    div().mt_2().h(px(4.)).bg(rgba(0xffffff1a)).child(
                        div()
                            .h_full()
                            .w(gpui::relative(f32::from(progresso.porcentagem) / 100.))
                            .bg(self.acento().claro()),
                    ),
                ),
        )
    }
}

fn filtro<T: Clone + PartialEq + 'static>(estado: &Seletor<T>, largura: f32) -> Div {
    div()
        .flex_none()
        .w(px(largura))
        .h(px(35.))
        .child(seletor(estado).w_full())
}

fn seletor<T: Clone + PartialEq + 'static>(estado: &Seletor<T>) -> Select<Vec<super::Opcao<T>>> {
    Select::new(estado)
        .appearance(false)
        .icon(Icon::empty().path("chevronBaixo"))
        .h(px(35.))
        .px_3()
        .border_1()
        .border_color(rgba(0xffffff1a))
        .bg(rgb(0x171717))
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(0xffffffbf))
}

fn botao(
    id: impl Into<ElementId>,
    texto: impl Into<SharedString>,
    figura: Option<&'static str>,
) -> Stateful<Div> {
    botao_base(id, texto, figura).hover(|b| b.bg(rgba(0xffffff1a)).text_color(rgb(0xffffff)))
}

fn botao_base(
    id: impl Into<ElementId>,
    texto: impl Into<SharedString>,
    figura: Option<&'static str>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .px_3()
        .py_2()
        .border_1()
        .border_color(rgba(0xffffff1a))
        .bg(rgba(0xffffff0d))
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(0xffffffb3))
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .children(figura.map(|figura| icone(figura, 14.)))
        .child(texto.into())
}

fn grade<T: IntoElement>(cartoes: Vec<T>, colunas: usize) -> Div {
    let mut cartoes = cartoes
        .into_iter()
        .map(|cartao| div().flex_1().min_w_0().flex().child(cartao));
    div()
        .flex()
        .flex_col()
        .gap_6()
        .children(std::iter::from_fn(|| {
            let linha = cartoes.by_ref().take(colunas).collect::<Vec<_>>();
            if linha.is_empty() {
                return None;
            }
            let faltam = colunas - linha.len();
            Some(
                div()
                    .flex()
                    .gap_6()
                    .children(linha)
                    .children((0..faltam).map(|_| div().flex_1().min_w_0())),
            )
        }))
}

fn cartao_esqueleto() -> Div {
    let bloco = || div().bg(rgba(0xffffff0f));
    div()
        .flex_1()
        .min_w_0()
        .min_h(px(218.))
        .rounded_3xl()
        .p_5()
        .flex()
        .flex_col()
        .gap_4()
        .border_1()
        .border_color(rgba(0xffffff0d))
        .bg(rgba(0xffffff06))
        .child(
            div()
                .flex()
                .gap_4()
                .child(bloco().size(px(64.)).rounded_2xl())
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .py_1()
                        .child(bloco().w(gpui::relative(0.6)).h_5())
                        .child(bloco().w(gpui::relative(0.4)).h_3())
                        .child(bloco().w(px(64.)).h_4().rounded_full()),
                ),
        )
        .child(bloco().w_full().h_3())
        .child(bloco().w(gpui::relative(0.83)).h_3())
        .child(
            div()
                .mt_auto()
                .pt_4()
                .border_t_1()
                .border_color(rgba(0xffffff0d))
                .flex()
                .justify_between()
                .items_center()
                .child(bloco().w(px(96.)).h_3())
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(bloco().size(px(32.)).rounded_xl())
                        .child(bloco().w(px(80.)).h_8().rounded_xl()),
                ),
        )
}

fn decimal(valor: u64) -> String {
    let texto = valor.to_string();
    let mut com_milhar = String::new();
    for (indice, digito) in texto.chars().enumerate() {
        if indice > 0 && (texto.len() - indice).is_multiple_of(3) {
            com_milhar.push('.');
        }
        com_milhar.push(digito);
    }
    com_milhar
}
