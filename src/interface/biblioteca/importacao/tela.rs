use super::*;
use crate::interface::rolagem;
use gpui::{Div, MouseButton, Pixels};

fn launcher(nome: &str) -> &str {
    match nome {
        "prism" => "Prism Launcher",
        "modrinth" => "Modrinth",
        "curseforge" => "CurseForge",
        _ => nome,
    }
}

fn barra(porcentagem: u8) -> Div {
    div().h(px(5.)).w_full().bg(rgb(0x333333)).child(
        div()
            .h_full()
            .w(gpui::relative(f32::from(porcentagem) / 100.))
            .bg(rgb(0x10b981)),
    )
}

fn descricao(titulo: &str, subtitulo: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .flex_1()
        .gap_1()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_ellipsis()
                .child(titulo.to_owned()),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgba(0xffffff8c))
                .text_ellipsis()
                .child(subtitulo.to_owned()),
        )
}

impl Launcher {
    pub(in crate::interface) fn modal_importacao(
        &self,
        altura: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let imp = &self.importacao;
        let (titulo, largura, corpo) = match imp.modal {
            Modal::Fechado => return None,
            Modal::Escolha => ("IMPORTAR", 448., self.escolha_importacao(cx)),
            Modal::Externas => (
                "IMPORTAR DE OUTRO LAUNCHER",
                672.,
                self.lista_externa(altura, cx),
            ),
        };
        let cabecalho = div()
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(rgba(0xffffff1a))
            .px_4()
            .py_3()
            .child(div().font_weight(FontWeight::BOLD).child(titulo))
            .child(
                div()
                    .id("fechar-importacao")
                    .p_1p5()
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgba(0xffffff0d))
                    .cursor_pointer()
                    .child(icone("fechar", 14.))
                    .on_click(cx.listener(|t, _, _, cx| {
                        t.fechar_importacao(cx);
                    })),
            );
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .justify_center()
                .items_center()
                .bg(rgba(0x000000bf))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|t, _, _, cx| {
                        t.fechar_importacao(cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .w(px(largura))
                        .max_h(altura - px(32.))
                        .flex()
                        .flex_col()
                        .text_xs()
                        .border_1()
                        .border_color(rgba(0xffffff26))
                        .bg(rgb(0x171717))
                        .shadow_xl()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(cabecalho)
                        .child(corpo),
                ),
        )
    }

    fn escolha_importacao(&self, cx: &mut Context<Self>) -> Div {
        let imp = &self.importacao;
        let livre = imp.arquivo.is_none() && !imp.dialogo;
        div()
            .flex()
            .flex_col()
            .p_4()
            .gap_2()
            .children(
                [
                    (
                        true,
                        "Importar arquivo",
                        ".dome, .dome.zip ou ZIP do CurseForge",
                        "upload",
                    ),
                    (
                        false,
                        "Importar de outro launcher",
                        "Prism Launcher, Modrinth e CurseForge",
                        "pasta",
                    ),
                ]
                .map(|(arquivo, nome, legenda, figura)| {
                    div()
                        .id(nome)
                        .flex()
                        .items_center()
                        .gap_3()
                        .p_3()
                        .border_1()
                        .border_color(rgba(0xffffff1a))
                        .bg(rgb(0x1e1e1e))
                        .child(
                            div()
                                .size_8()
                                .flex()
                                .items_center()
                                .justify_center()
                                .border_1()
                                .bg(rgba(0xffffff0d))
                                .border_color(rgba(0xffffff1a))
                                .when(arquivo, |d| {
                                    d.bg(self.acento().fundo(26))
                                        .border_color(self.acento().fundo(51))
                                        .text_color(self.acento().normal())
                                })
                                .child(icone(figura, 16.)),
                        )
                        .child(descricao(nome, legenda))
                        .child(icone("setaDireita", 14.))
                        .when(!livre, |d| d.opacity(0.4))
                        .when(livre, |d| {
                            d.cursor_pointer()
                                .hover(|s| s.bg(rgba(0x34d3990d)).border_color(rgba(0x34d39966)))
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    if arquivo {
                                        t.escolher_caminho(false, cx)
                                    } else {
                                        t.buscar_externas(cx)
                                    }
                                }))
                        })
                }),
            )
            .when_some(imp.arquivo.as_ref(), |d, p| {
                d.child(p.etapa.clone()).child(barra(p.porcentagem))
            })
            .when_some(imp.erro.clone(), |d, e| {
                d.child(rolagem::suave(
                    "erro-arquivo",
                    div().max_h(px(144.)).text_color(rgb(0xfca5a5)).child(e),
                ))
            })
    }

    fn lista_externa(&self, altura: Pixels, cx: &mut Context<Self>) -> Div {
        let imp = &self.importacao;
        let livre = !imp.buscando && !imp.dialogo;
        let pode = livre && !imp.selecao.is_empty() && self.operacao.is_none();
        let pastas = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgb(0x111111))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(descricao(
                        "Buscar em outra pasta",
                        "Selecione a pasta do launcher ou dos perfis.",
                    ))
                    .child(
                        acao("apontar-pasta", "Apontar pasta", "pasta").when(livre, |d| {
                            d.on_click(cx.listener(|t, _, _, cx| t.escolher_caminho(true, cx)))
                        }),
                    ),
            )
            .children(imp.pastas.iter().enumerate().map(|(n, pasta)| {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().text_ellipsis().child(pasta.clone()))
                    .child(
                        div()
                            .id(("remover-pasta", n))
                            .cursor_pointer()
                            .child(icone("fechar", 12.))
                            .when(livre, |d| {
                                d.on_click(cx.listener(move |t, _, _, cx| {
                                    t.importacao.pastas.remove(n);
                                    t.buscar_externas(cx);
                                }))
                            }),
                    )
            }));
        let mut corpo = div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .max_h(altura - px(162.))
            .child(pastas)
            .when_some(imp.erro.clone(), |d, e| {
                d.child(div().text_color(rgb(0xfca5a5)).child(e))
            });
        if imp.buscando {
            corpo = corpo.child("Buscando instâncias...")
        } else if imp.opcoes.is_empty() {
            corpo = corpo.child("Nenhuma instância externa foi encontrada no computador.")
        } else {
            corpo = corpo
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            acao(
                                "marcar-todas",
                                if imp.todas() {
                                    "Desmarcar todas"
                                } else {
                                    "Marcar todas"
                                },
                                None,
                            )
                            .on_click(cx.listener(|t, _, _, cx| {
                                if t.importacao.todas() {
                                    t.importacao.selecao.clear()
                                } else {
                                    t.importacao.marcar_todas()
                                }
                                cx.notify()
                            })),
                        )
                        .child(format!(
                            "{}/{} selecionadas",
                            imp.selecao.len(),
                            imp.opcoes.len()
                        )),
                )
                .children(imp.opcoes.iter().enumerate().map(|(n, i)| {
                    let id = i.id_externo.clone();
                    let marcada = imp.selecao.contains(&id);
                    let versao = format!(
                        "MC {} • {} {}",
                        i.versao_minecraft,
                        i.loader_type.as_deref().unwrap_or("Vanilla"),
                        i.loader_version.as_deref().unwrap_or_default()
                    );
                    div()
                        .id(("externa", n))
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .py(px(10.))
                        .cursor_pointer()
                        .border_1()
                        .border_color(rgba(0xffffff1a))
                        .bg(rgb(0x1e1e1e))
                        .when(marcada, |d| {
                            d.bg(self.acento().fundo(26))
                                .border_color(self.acento().fundo(102))
                        })
                        .child(
                            div()
                                .size_4()
                                .border_1()
                                .border_color(rgba(0xffffff40))
                                .flex()
                                .justify_center()
                                .items_center()
                                .when(marcada, |d| {
                                    d.bg(self.acento().normal())
                                        .text_color(rgb(0x111111))
                                        .child(icone("checagem", 12.))
                                }),
                        )
                        .child(descricao(&i.nome, &versao))
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .bg(rgba(0xffffff0d))
                                .text_size(px(10.))
                                .child(launcher(&i.launcher).to_uppercase()),
                        )
                        .on_click(cx.listener(move |t, _, _, cx| {
                            t.importacao.alternar(&id);
                            cx.notify()
                        }))
                }));
        }
        let rodape = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .px_4()
            .py_3()
            .bg(rgb(0x111111))
            .border_t_1()
            .border_color(rgba(0xffffff1a))
            .child(acao("rebuscar", "Rebuscar", "recarregar").when(livre, |d| {
                d.on_click(cx.listener(|t, _, _, cx| t.buscar_externas(cx)))
            }))
            .child(
                acao("importar-selecionadas", "IMPORTAR SELECIONADAS", "download")
                    .when(!pode, |d| d.opacity(0.4))
                    .when(pode, |d| {
                        d.bg(self.acento().normal())
                            .text_color(rgb(0))
                            .on_click(cx.listener(|t, _, _, cx| t.importar_selecionadas(cx)))
                    }),
            );
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .child(rolagem::suave("importacao-externa", corpo))
            .child(rodape)
    }

    pub(in crate::interface::biblioteca) fn andamento_importacao(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let imp = &self.importacao;
        if let Some((mensagem, erro)) = &imp.resultado {
            let cor = if erro.is_some() { 0xfbbf24 } else { 0x34d399 };
            return Some(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .border_1()
                    .rounded(px(12.))
                    .border_color(rgba((cor << 8) | 64))
                    .bg(rgba((cor << 8) | 20))
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .child(mensagem.clone())
                            .when_some(erro.clone(), |d, e| {
                                d.child(div().mt_1().text_color(rgba(0xffffffb3)).child(e))
                            }),
                    )
                    .child(
                        div()
                            .id("fechar-resultado")
                            .cursor_pointer()
                            .p_1()
                            .child(icone("fechar", 14.))
                            .on_click(cx.listener(|t, _, _, cx| {
                                t.importacao.resultado = None;
                                cx.notify()
                            })),
                    ),
            );
        }
        if imp.fila.is_empty() {
            return None;
        }
        let lista = self.preferencias_biblioteca.lista;
        let titulo = div()
            .flex()
            .items_center()
            .gap_2()
            .px_1()
            .text_size(px(11.))
            .font_weight(FontWeight::BOLD)
            .text_color(rgba(0xffffff77))
            .child(icone("carregando", 12.))
            .child("IMPORTANDO")
            .child(imp.fila.len().to_string());
        let cartoes = div()
            .flex()
            .gap_2()
            .when(lista, |d| d.flex_col())
            .when(!lista, |d| d.flex_wrap())
            .children(
                imp.fila
                    .iter()
                    .map(|(i, p)| self.cartao_importacao(i, p, lista)),
            );
        Some(div().flex().flex_col().gap_2().child(titulo).child(cartoes))
    }

    fn cartao_importacao(&self, i: &Externa, p: &Progresso, lista: bool) -> Div {
        let (etapa, figura) = match p.etapa.as_str() {
            "preparando" => ("Preparando a instância".into(), "caixa"),
            "copiando" => (
                format!("{} de {} arquivos", p.arquivos_copiados, p.total_arquivos),
                "caixa",
            ),
            "concluida" => (
                format!("{} arquivos migrados", p.total_arquivos),
                "checagem",
            ),
            "falha" => ("Falha".into(), "fechar"),
            _ => ("Aguardando a vez".into(), "caixa"),
        };
        let cor = if p.etapa == "falha" {
            rgb(0xfca5a5)
        } else {
            self.acento().claro()
        };
        let simbolo = div()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(if lista { 40. } else { 56. }))
            .rounded(px(12.))
            .border_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgba(0x00000040))
            .text_color(if figura == "caixa" {
                rgba(0xffffff59)
            } else {
                cor
            })
            .child(icone(figura, if lista { 18. } else { 24. }));
        let porcentagem = div()
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(10.))
            .text_color(cor)
            .child(div().min_w_0().flex_1().text_ellipsis().child(etapa))
            .child(format!("{}%", p.porcentagem));
        let versao = format!(
            "{} {}",
            i.loader_type.as_deref().unwrap_or("Vanilla"),
            i.versao_minecraft
        );
        div()
            .flex()
            .px_4()
            .gap_3()
            .bg(rgba(0xffffff08))
            .border_1()
            .border_color(self.acento().fundo(38))
            .when(lista, |d| {
                d.py_3().items_center().min_h(px(76.)).rounded(px(12.))
            })
            .when(!lista, |d| {
                d.flex_col()
                    .py_4()
                    .w(px(124.))
                    .min_h(px(174.))
                    .rounded(px(16.))
            })
            .child(simbolo)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap_1()
                    .when(lista, |d| d.flex_1())
                    .child(descricao(&i.nome, &versao))
                    .child(porcentagem)
                    .child(barra(p.porcentagem)),
            )
    }
}
