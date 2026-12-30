use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Div, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::text::TextView;
use uuid::Uuid;

use crate::{
    aplicacao::{conteudo_instalado::ConteudoInstaladoDetalhado, mods_conteudo},
    comandos::progresso_operacao::ProgressoOperacao,
    favoritos::ProjetoFavorito,
    interface::{
        componentes::{icone, Dica},
        projeto::dados::{self, Versao},
        rolagem, Launcher, Pagina,
    },
};

pub(super) struct Troca {
    consulta: Uuid,
    consulta_notas: Uuid,
    minecraft: String,
    projeto: ProjetoFavorito,
    item: ConteudoInstaladoDetalhado,
    versoes: Option<Vec<Versao>>,
    atual: Option<usize>,
    selecionada: usize,
    primeiro_indice: Option<usize>,
    notas: Option<usize>,
    changelog: Option<Result<String, String>>,
    progresso: Option<ProgressoOperacao>,
    trocando: bool,
    erro: Option<String>,
}

const COLUNAS: usize = 3;
const POR_PAGINA: usize = COLUNAS * 2;

impl Troca {
    fn pagina(&self) -> (usize, usize) {
        let total = self
            .versoes
            .as_ref()
            .map_or(0, Vec::len)
            .div_ceil(POR_PAGINA)
            .max(1);
        (
            (self.primeiro_indice.unwrap_or(self.selecionada) / POR_PAGINA).min(total - 1),
            total,
        )
    }
}

fn publicacao(versao: &Versao) -> Option<String> {
    let data = chrono::DateTime::parse_from_rfc3339(versao.date_published.as_deref()?).ok()?;
    Some(
        data.with_timezone(&chrono::Local)
            .format("%d/%m/%Y")
            .to_string(),
    )
}

pub(super) fn projeto_item(
    tipo: &str,
    item: &ConteudoInstaladoDetalhado,
) -> Option<ProjetoFavorito> {
    let identificacao = item.identificacao.as_ref()?;
    let fonte = identificacao.source.as_deref()?;
    let id = identificacao.project_id.clone()?;
    let tipo = match tipo {
        "mods" => "mod",
        "resourcepacks" => "resourcepack",
        "shaders" => "shader",
        _ => return None,
    };
    Some(ProjetoFavorito {
        source: fonte.to_owned(),
        slug: id.clone(),
        id,
        tipo: tipo.into(),
        title: item.name.clone(),
        author: item.author.clone(),
        description: String::new(),
        icon_url: String::new(),
        downloads: None,
    })
}

pub(super) async fn consultar_conteudo_compativel(
    projeto: &ProjetoFavorito,
    instancia: &crate::launcher::Instance,
) -> Result<Vec<Versao>, String> {
    let mut versoes = dados::consultar_versoes(projeto, Some(instancia)).await?;
    versoes.retain(|v| {
        v.game_versions.is_empty()
            || v.game_versions
                .iter()
                .any(|mc| mc.trim() == instancia.version.trim())
    });
    Ok(versoes)
}

impl Launcher {
    pub(super) fn acao_versao_conteudo(
        &self,
        tipo: &'static str,
        indice: usize,
        item: &ConteudoInstaladoDetalhado,
        atualizacao: bool,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let projeto = projeto_item(tipo, item)?;
        let item = item.clone();
        let habilitado = self.operacao.is_none();
        Some(
            div()
                .id(("trocar-versao", indice))
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .border_1()
                .border_color(rgba(0x00000000))
                .text_color(if atualizacao {
                    self.acento().claro()
                } else {
                    rgba(0xffffff80)
                })
                .hover(|estilo| {
                    estilo
                        .border_color(rgba(0xffffff26))
                        .text_color(rgb(0xffffff))
                })
                .tooltip(move |_, app| {
                    app.new(|_| {
                        Dica(if atualizacao {
                            "Atualização disponível. Escolher versão"
                        } else {
                            "Trocar versão"
                        })
                    })
                    .into()
                })
                .child(icone("setasVertical", 13.))
                .when(habilitado, |botao| {
                    botao.on_click(cx.listener(move |tela, _, janela, cx| {
                        tela.abrir_troca_conteudo(projeto.clone(), item.clone(), false, janela, cx);
                    }))
                })
                .when(!habilitado, |botao| botao.opacity(0.45)),
        )
    }

    pub(super) fn atalho_changelog(
        &self,
        tipo: &'static str,
        indice: usize,
        item: &ConteudoInstaladoDetalhado,
        versao: &str,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let projeto = projeto_item(tipo, item)?;
        let item = item.clone();
        Some(
            div()
                .id(("changelog-conteudo", indice))
                .flex_shrink_0()
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .hover(|texto| texto.underline())
                .child(versao.to_owned())
                .on_click(cx.listener(move |tela, _, janela, cx| {
                    if tela.operacao.is_none() {
                        tela.abrir_troca_conteudo(projeto.clone(), item.clone(), true, janela, cx);
                    }
                })),
        )
    }

    pub(super) fn nome_conteudo_com_projeto(
        &self,
        tipo: &'static str,
        indice: usize,
        item: &ConteudoInstaladoDetalhado,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let projeto = projeto_item(tipo, item);
        let versao = item
            .identificacao
            .as_ref()
            .and_then(|item| item.version_id.clone());
        div()
            .id(("projeto-conteudo", indice))
            .truncate()
            .child(item.name.clone())
            .when_some(projeto, |nome, projeto| {
                nome.cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .hover(|nome| nome.text_color(rgb(0x6ee7b7)))
                    .on_click(cx.listener(move |tela, _, _, cx| {
                        tela.abrir_projeto_com_versao(projeto.clone(), versao.clone(), cx);
                    }))
            })
    }

    pub(super) fn abrir_troca_conteudo(
        &mut self,
        projeto: ProjetoFavorito,
        item: ConteudoInstaladoDetalhado,
        mostrar_notas: bool,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Pagina::Instancia(id) = &self.pagina else {
            return;
        };
        let Some(instancia) = self.instancias.iter().find(|i| i.id == *id).cloned() else {
            return;
        };
        let Some(detalhe) = &mut self.detalhe else {
            return;
        };
        let consulta = Uuid::new_v4();
        detalhe.troca = Some(Troca {
            consulta,
            consulta_notas: Uuid::nil(),
            minecraft: instancia.version.clone(),
            projeto: projeto.clone(),
            item,
            versoes: None,
            atual: None,
            selecionada: 0,
            primeiro_indice: None,
            notas: mostrar_notas.then_some(0),
            changelog: None,
            progresso: None,
            trocando: false,
            erro: None,
        });
        self.foco.focus(janela);
        let tarefa = self
            .runtime
            .spawn(async move { consultar_conteudo_compativel(&projeto, &instancia).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let Some(troca) = tela.troca_mut(consulta) else {
                    return;
                };
                match resultado {
                    Ok(versoes) => {
                        let identificacao = troca.item.identificacao.as_ref();
                        let arquivo = troca.item.file_name.trim_end_matches(".disabled");
                        troca.atual = match identificacao.and_then(|i| i.version_id.as_deref()) {
                            Some(id) => versoes.iter().position(|v| v.id == id),
                            None => versoes
                                .iter()
                                .position(|v| v.files.iter().any(|a| a.filename == arquivo))
                                .or_else(|| {
                                    versoes
                                        .iter()
                                        .position(|v| v.version_number == troca.item.version)
                                }),
                        };
                        troca.selecionada = troca.atual.unwrap_or(0);
                        if versoes.is_empty() {
                            troca.erro = Some(
                                "Nenhuma versão compatível foi encontrada para esta instância."
                                    .into(),
                            );
                        }
                        troca.versoes = Some(versoes);
                        if mostrar_notas && troca.notas.is_some() {
                            if let Some(atual) = troca.atual {
                                tela.mostrar_notas_conteudo(consulta, atual, cx);
                            } else {
                                troca.changelog = Some(Err("Não foi possível identificar a versão instalada para consultar o changelog.".into()));
                            }
                        }
                    }
                    Err(erro) => {
                        troca.versoes = Some(Vec::new());
                        troca.changelog = Some(Err(erro.clone()));
                        troca.erro = Some(erro);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn troca_mut(&mut self, consulta: Uuid) -> Option<&mut Troca> {
        self.detalhe
            .as_mut()?
            .troca
            .as_mut()
            .filter(|troca| troca.consulta == consulta)
    }

    pub(in crate::interface) fn fechar_troca_conteudo(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(detalhe) = &mut self.detalhe else {
            return false;
        };
        match &detalhe.troca {
            None => false,
            Some(troca) if troca.trocando => true,
            Some(_) => {
                detalhe.troca = None;
                cx.notify();
                true
            }
        }
    }

    fn mostrar_notas_conteudo(&mut self, consulta: Uuid, indice: usize, cx: &mut Context<Self>) {
        let Some(troca) = self.troca_mut(consulta) else {
            return;
        };
        let Some(versao) = troca.versoes.as_ref().and_then(|v| v.get(indice)).cloned() else {
            return;
        };
        let notas = Uuid::new_v4();
        troca.notas = Some(indice);
        troca.consulta_notas = notas;
        troca.changelog = None;
        let projeto = troca.projeto.clone();
        let tarefa = self
            .runtime
            .spawn(async move { dados::consultar_changelog(&projeto, versao).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                if let Some(troca) = tela
                    .troca_mut(consulta)
                    .filter(|t| t.consulta_notas == notas)
                {
                    troca.changelog = Some(resultado);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn aplicar_troca_conteudo(&mut self, consulta: Uuid, cx: &mut Context<Self>) {
        let (Some(estado), Pagina::Instancia(id)) = (self.estado.clone(), self.pagina.clone())
        else {
            return;
        };
        if self.operacao.is_some() {
            return;
        }
        let Some(detalhe) = self.detalhe.as_mut() else {
            return;
        };
        let super::Aba::Conteudo(tipo) = detalhe.aba else {
            return;
        };
        let Some(troca) = detalhe
            .troca
            .as_mut()
            .filter(|t| t.consulta == consulta && !t.trocando)
        else {
            return;
        };
        let Some(versao) = troca
            .versoes
            .as_ref()
            .and_then(|v| v.get(troca.selecionada))
        else {
            return;
        };
        let (projeto, arquivo, versao_id) = (
            troca.projeto.clone(),
            troca.item.file_name.clone(),
            versao.id.clone(),
        );
        let anterior = troca
            .item
            .identificacao
            .as_ref()
            .and_then(|i| i.version_id.clone());
        troca.trocando = true;
        troca.erro = None;
        self.operacao = Some("troca-conteudo".into());
        let (canal, mut progresso) = tokio::sync::mpsc::unbounded_channel();
        let id_instancia = id.clone();
        let tarefa = self.runtime.spawn(async move {
            mods_conteudo::trocar_versao_conteudo(
                &estado,
                id_instancia,
                arquivo,
                projeto,
                versao_id,
                anterior,
                Some(canal),
            )
            .await
        });
        cx.spawn(async move |tela, cx| {
            while let Some(progresso) = progresso.recv().await {
                if tela
                    .update(cx, |tela, cx| {
                        if let Some(troca) = tela.troca_mut(consulta) {
                            troca.progresso = Some(progresso);
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                match resultado {
                    Ok(_) => tela.invalidar_categoria_conteudo(&id, tipo, cx),
                    Err(erro) => {
                        if let Some(troca) = tela.troca_mut(consulta) {
                            troca.trocando = false;
                            troca.progresso = None;
                            troca.erro = Some(erro);
                        } else {
                            tela.mostrar_erro(erro, cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::interface) fn modal_troca_conteudo(
        &self,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let troca = self.detalhe.as_ref()?.troca.as_ref()?;
        let (consulta, selecionada) = (troca.consulta, troca.selecionada);
        let tamanho = janela.viewport_size();
        let notas = troca.notas.is_some();
        let (pagina, total) = troca.pagina();
        let area = div().min_h_0().flex_1().p_3().pb_5();
        let corpo = if troca.versoes.is_none() {
            area.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .py(px(56.))
                    .text_xs()
                    .text_color(rgba(0xffffff73))
                    .child(
                        div()
                            .text_color(self.acento().claro())
                            .child(icone("carregando", 16.)),
                    )
                    .child("Buscando versões compatíveis..."),
            )
        } else if let Some(indice) = troca.notas {
            area.child(self.notas_instaladas(troca, indice, janela, cx))
        } else {
            area.child(self.grade_versoes_conteudo(troca, cx)).children(
                troca
                    .erro
                    .clone()
                    .map(|erro| div().mt_3().text_xs().text_color(rgb(0xfca5a5)).child(erro)),
            )
        };
        let chave = gpui::SharedString::from(format!(
            "versoes-conteudo-{consulta}-{pagina}-{:?}",
            troca.notas
        ));
        let pode_aplicar =
            self.operacao.is_none() && troca.versoes.as_ref().is_some_and(|v| !v.is_empty());
        let rotulo = troca
            .progresso
            .as_ref()
            .map(|p| format!("Trocando versão… {}%", p.porcentagem))
            .unwrap_or_else(|| {
                if troca.trocando {
                    "Trocando versão…"
                } else {
                    "Trocar versão"
                }
                .into()
            });
        Some(
            div()
                .id("modal-troca-conteudo")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x000000bf))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|tela, _, _, cx| {
                        tela.fechar_troca_conteudo(cx);
                    }),
                )
                .child(
                    div()
                        .id("painel-troca-conteudo")
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .w((tamanho.width - px(32.)).min(px(1024.)))
                        .h((tamanho.height - px(32.)).min(px(512.)))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(rgba(0xffffff26))
                        .bg(rgb(0x151516))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .items_start()
                                .px_5()
                                .py_4()
                                .border_b_1()
                                .border_color(rgba(0xffffff14))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(16.))
                                                .font_weight(FontWeight::BLACK)
                                                .child(format!(
                                                    "{} {}",
                                                    if notas {
                                                        "Changelog de"
                                                    } else {
                                                        "Trocar versão de"
                                                    },
                                                    troca.item.name
                                                )),
                                        )
                                        .child(div().flex().gap_2().children(
                                            ["release", "beta", "alpha"].map(estabilidade),
                                        )),
                                )
                                .child(
                                    div()
                                        .id("fechar-troca-icone")
                                        .rounded_lg()
                                        .text_color(rgba(0xffffff66))
                                        .hover(|d| d.bg(rgba(0xffffff14)).text_color(rgb(0xffffff)))
                                        .p_2()
                                        .cursor_pointer()
                                        .child(icone("fechar", 15.))
                                        .on_click(cx.listener(|tela, _, _, cx| {
                                            tela.fechar_troca_conteudo(cx);
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .px_5()
                                .py_2()
                                .border_b_1()
                                .border_color(rgba(0xffffff14))
                                .child(botao("aba-versoes", "Versões", true, !notas).on_click(
                                    cx.listener(move |tela, _, _, cx| {
                                        if let Some(troca) = tela.troca_mut(consulta) {
                                            troca.notas = None;
                                            cx.notify();
                                        }
                                    }),
                                ))
                                .child(botao("aba-notas", "Changelog", true, notas).on_click(
                                    cx.listener(move |tela, _, _, cx| {
                                        tela.mostrar_notas_conteudo(consulta, selecionada, cx);
                                    }),
                                )),
                        )
                        .when(!notas && total > 1, |d| {
                            d.child(self.paginacao_conteudo(troca, cx))
                        })
                        .child(rolagem::suave(chave, corpo).com_indicador(self.acento().fundo(153)))
                        .when(!notas, |painel| {
                            painel.child(
                                div()
                                    .relative()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .border_t_1()
                                    .border_color(rgba(0xffffff14))
                                    .px_5()
                                    .py_3()
                                    .child(
                                        botao("aplicar-versao", rotulo, pode_aplicar, true).when(
                                            pode_aplicar,
                                            |botao| {
                                                botao.on_click(cx.listener(
                                                    move |tela, _, _, cx| {
                                                        tela.aplicar_troca_conteudo(consulta, cx);
                                                    },
                                                ))
                                            },
                                        ),
                                    )
                                    .child(
                                        botao("cancelar-troca", "Cancelar", !troca.trocando, false)
                                            .absolute()
                                            .right_5()
                                            .on_click(cx.listener(|tela, _, _, cx| {
                                                tela.fechar_troca_conteudo(cx);
                                            })),
                                    ),
                            )
                        }),
                ),
        )
    }

    fn notas_instaladas(
        &self,
        troca: &Troca,
        indice: usize,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let consulta = troca.consulta;
        let Some(v) = troca.versoes.as_ref().and_then(|v| v.get(indice)) else {
            return div()
                .text_sm()
                .text_color(rgb(0xfecaca))
                .child(troca.erro.clone().unwrap_or_default());
        };
        let mut area = div().min_w_0();
        if troca.atual.is_some() || troca.consulta_notas != Uuid::nil() {
            area = area
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::BLACK)
                        .child(v.version_number.clone()),
                )
                .child(
                    div()
                        .mt_2()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_4()
                        .text_xs()
                        .text_color(rgba(0xffffff80))
                        .when_some(publicacao(v), |d, data| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(icone("calendario", 12.))
                                    .child(data),
                            )
                        })
                        .when(!v.game_versions.is_empty(), |d| {
                            d.child(format!("Minecraft {}", v.game_versions.join(", ")))
                        })
                        .when(!v.loaders.is_empty(), |d| d.child(v.loaders.join(", "))),
                )
                .children(v.files.iter().map(|f| {
                    div()
                        .mt_2()
                        .text_xs()
                        .text_color(rgba(0xffffff66))
                        .child(f.filename.clone())
                }));
        }
        area.child(match &troca.changelog {
            Some(Ok(html)) if !html.trim().is_empty() => div()
                .mt_4()
                .min_w_0()
                .rounded_xl()
                .border_1()
                .border_color(rgba(0xffffff1a))
                .bg(rgba(0x00000033))
                .p_4()
                .child(TextView::html(
                    gpui::SharedString::from(format!("notas-{}", v.id)),
                    html.clone(),
                    janela,
                    cx,
                )),
            Some(Ok(_)) => div()
                .mt_4()
                .text_sm()
                .text_color(rgba(0xffffff8c))
                .child("O autor não publicou um changelog para esta versão."),
            Some(Err(erro)) => div()
                .mt_4()
                .text_sm()
                .text_color(rgb(0xfecaca))
                .child(if troca.consulta_notas.is_nil() {
                    erro.clone()
                } else {
                    "Não foi possível carregar o changelog desta versão.".into()
                })
                .when(!troca.consulta_notas.is_nil(), |d| {
                    d.child(
                        div().mt_2().flex().child(
                            botao("repetir-notas", "Tentar novamente", true, false)
                                .border_1()
                                .border_color(rgba(0xffffff26))
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    t.mostrar_notas_conteudo(consulta, indice, cx)
                                })),
                        ),
                    )
                }),
            None => div()
                .mt_4()
                .flex()
                .gap_2()
                .items_center()
                .text_sm()
                .text_color(rgba(0xffffff80))
                .child(icone("carregando", 14.))
                .child("Carregando changelog..."),
        })
    }

    fn paginacao_conteudo(&self, troca: &Troca, cx: &mut Context<Self>) -> Div {
        let (pagina, total) = troca.pagina();
        let consulta = troca.consulta;
        div()
            .flex_shrink_0()
            .px_3()
            .pt_3()
            .pb_2()
            .flex()
            .justify_end()
            .items_center()
            .gap_2()
            .children(
                [
                    ("Página anterior", pagina.checked_sub(1), "chevronEsquerda"),
                    (
                        "Próxima página",
                        (pagina + 1 < total).then_some(pagina + 1),
                        "chevronDireita",
                    ),
                ]
                .into_iter()
                .enumerate()
                .flat_map(|(indice, (rotulo, destino, imagem))| {
                    let seta = botao(("pagina-versoes", indice), "", destino.is_some(), false)
                        .p_0()
                        .size(px(28.))
                        .border_1()
                        .border_color(rgba(0xffffff1a))
                        .bg(rgba(0xffffff0d))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icone(imagem, 14.))
                        .tooltip(move |_, app| app.new(|_| Dica(rotulo)).into())
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            if let (Some(pagina), Some(troca)) = (destino, tela.troca_mut(consulta))
                            {
                                troca.primeiro_indice = Some(pagina * POR_PAGINA);
                                cx.notify();
                            }
                        }));
                    [
                        (indice == 1).then(|| {
                            div()
                                .text_xs()
                                .w(px(40.))
                                .text_center()
                                .text_color(rgba(0xffffff99))
                                .child(format!("{}/{total}", pagina + 1))
                                .into_any_element()
                        }),
                        Some(seta.into_any_element()),
                    ]
                    .into_iter()
                    .flatten()
                }),
            )
    }
    fn grade_versoes_conteudo(&self, troca: &Troca, cx: &mut Context<Self>) -> Div {
        let versoes = troca.versoes.as_deref().unwrap_or_default();
        let inicio = troca.pagina().0 * POR_PAGINA;
        div().flex().flex_col().gap_2().children(
            versoes
                .iter()
                .skip(inicio)
                .take(POR_PAGINA)
                .collect::<Vec<_>>()
                .chunks(COLUNAS)
                .enumerate()
                .map(|(linha, versoes)| {
                    div()
                        .flex()
                        .gap_2()
                        .children(versoes.iter().enumerate().map(|(coluna, versao)| {
                            self.cartao_versao_conteudo(
                                troca,
                                inicio + linha * COLUNAS + coluna,
                                versao,
                                cx,
                            )
                        }))
                        .children((versoes.len()..COLUNAS).map(|_| div().flex_1().min_w_0()))
                }),
        )
    }

    fn cartao_versao_conteudo(
        &self,
        troca: &Troca,
        indice: usize,
        versao: &Versao,

        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let consulta = troca.consulta;
        let selecionada = troca.selecionada == indice;
        let arquivo = versao
            .arquivo(&troca.projeto.tipo)
            .map(|a| a.filename.as_str())
            .unwrap_or_default();
        let data = publicacao(versao)
            .map(|d| format!(" · {d}"))
            .unwrap_or_default();
        div()
            .id(("versao-conteudo", indice))
            .flex_1()
            .min_w_0()
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .flex()
            .items_start()
            .gap_2()
            .px_2()
            .py_1()
            .rounded(px(8.))
            .border_1()
            .border_color(rgba(0xffffff0f))
            .bg(rgba(0xffffff05))
            .when(selecionada, |d| {
                d.bg(self.acento().fundo(20))
                    .border_color(self.acento().fundo(89))
            })
            .when(!selecionada, |d| {
                d.hover(|elemento| elemento.bg(rgba(0xffffff0d)))
            })
            .child(
                div()
                    .mt_1()
                    .size(px(12.))
                    .flex_shrink_0()
                    .rounded_full()
                    .border_1()
                    .border_color(rgba(0xffffff66))
                    .when(selecionada, |radio| radio.bg(self.acento().claro())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .items_start()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                div()
                                    .id("notas-da-versao")
                                    .line_clamp(2)
                                    .min_w_0()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .underline()
                                    .hover(|texto| texto.text_color(rgb(0x6ee7b7)))
                                    .cursor_pointer()
                                    .focusable()
                                    .tab_stop(true)
                                    .child(versao.version_number.clone())
                                    .on_click(cx.listener(move |tela, _, _, cx| {
                                        cx.stop_propagation();
                                        tela.mostrar_notas_conteudo(consulta, indice, cx);
                                    })),
                            )
                            .child(estabilidade(
                                versao.version_type.as_deref().unwrap_or("release"),
                            ))
                            .when(indice == 0, |linha| {
                                linha.child(selo("Mais recente", 0x6ee7b7ff, 0x34d3991a))
                            })
                            .when(troca.atual == Some(indice), |linha| {
                                linha.child(selo("Atual", 0xffffff80, 0xffffff14))
                            }),
                    )
                    .children(
                        [
                            format!(
                                "MC: {}",
                                if versao.game_versions.is_empty() {
                                    troca.minecraft.clone()
                                } else {
                                    versao.game_versions.join(", ")
                                }
                            ),
                            format!(
                                "Loader: {}",
                                if versao.loaders.is_empty() {
                                    "não informado".into()
                                } else {
                                    versao.loaders.join(", ")
                                }
                            ),
                        ]
                        .map(|rotulo| {
                            div()
                                .text_size(px(10.))
                                .line_height(px(12.))
                                .rounded_sm()
                                .border_1()
                                .border_color(rgba(0xffffff1a))
                                .px_1p5()
                                .py_0p5()
                                .bg(rgba(0x00000033))
                                .text_color(rgba(0xffffff99))
                                .child(rotulo)
                        }),
                    )
                    .child(
                        div()
                            .max_w_full()
                            .truncate()
                            .text_size(px(10.))
                            .text_color(rgba(0xffffff59))
                            .child(format!("{arquivo}{data}")),
                    ),
            )
            .on_click(cx.listener(move |tela, _, _, cx| {
                if let Some(troca) = tela.troca_mut(consulta).filter(|t| !t.trocando) {
                    troca.selecionada = indice;
                    cx.notify();
                }
            }))
    }
}

fn estabilidade(tipo: &str) -> Div {
    match tipo {
        "alpha" => selo("Alpha", 0xfca5a5ff, 0xf8717114)
            .border_1()
            .border_color(rgba(0xf8717133)),
        "beta" => selo("Beta", 0xfcd34dff, 0xfbbf2414)
            .border_1()
            .border_color(rgba(0xfbbf2433)),
        _ => selo("Estável", 0x6ee7b7ff, 0x34d39914)
            .border_1()
            .border_color(rgba(0x34d39933)),
    }
}

fn selo(texto: &str, cor: u32, fundo: u32) -> Div {
    div()
        .px_1()
        .py_0p5()
        .text_size(px(8.))
        .font_weight(FontWeight::BLACK)
        .text_color(rgba(cor))
        .bg(rgba(fundo))
        .child(texto.to_uppercase())
}

fn botao(
    id: impl Into<gpui::ElementId>,
    rotulo: impl Into<gpui::SharedString>,
    ativo: bool,
    selecionado: bool,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .rounded(px(4.))
        .px_3()
        .py_1p5()
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(if selecionado {
            rgb(0x0b1710)
        } else {
            rgb(0xb4b4b4)
        })
        .when(selecionado, |botao| botao.bg(rgb(0x34d399)))
        .when(ativo, |botao| {
            botao
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .hover(|botao| botao.opacity(0.8))
        })
        .when(!ativo, |botao| botao.opacity(0.35))
        .child(rotulo.into())
}
