use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, ClipboardItem, Context, Div, InteractiveElement, IntoElement,
    ParentElement, Pixels, Size, StatefulInteractiveElement, Styled,
};
use gpui_component::input::Input;
use serde_json::json;

use super::{Launcher, Publicacao, Recebimento};
use crate::interface::{componentes::icone, rolagem};

impl Launcher {
    pub(in crate::interface) fn modal_compartilhamentos(
        &self,
        tamanho: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let estado = &self.social_dome.compartilhamentos;
        if !estado.aberto {
            return None;
        }
        let ocupado = estado.ocupacao.is_some();
        let margem = px(24.);
        let altura = tamanho.height * 0.85;
        let largura = tamanho.width - margem;
        let lista = div()
            .w(largura.min(px(768.)))
            .max_h(altura)
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .rounded(px(12.))
            .border_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgb(0x17191c))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(div().text_lg().child("Instâncias compartilhadas"))
                    .child(botao(
                        "fechar-compartilhamentos",
                        "Fechar",
                        !ocupado,
                        false,
                        cx,
                        |tela, _, cx| {
                            tela.fechar_compartilhamentos(cx);
                        },
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .rounded(px(4.))
                            .bg(rgba(0x0000004d))
                            .child(
                                Input::new(&self.social_dome.convite_compartilhado)
                                    .appearance(false)
                                    .text_sm(),
                            ),
                    )
                    .child(botao(
                        "aceitar-link",
                        "Aceitar",
                        !ocupado
                            && !self
                                .social_dome
                                .convite_compartilhado
                                .read(cx)
                                .value()
                                .trim()
                                .is_empty(),
                        true,
                        cx,
                        |tela, janela, cx| tela.aceitar_link(janela, cx),
                    )),
            )
            .children(
                estado
                    .erro
                    .clone()
                    .map(|erro| div().text_sm().text_color(rgb(0xf87171)).child(erro)),
            )
            .children(estado.ocupacao.map(|mensagem| {
                let mensagem = estado.progresso.as_ref().map_or_else(
                    || mensagem.to_owned(),
                    |p| {
                        let etapa = if p.etapa == "enviando" {
                            "Enviando"
                        } else {
                            "Baixando"
                        };
                        let enviado = p.bytes as f64 / (1024. * 1024.);
                        match p.total {
                            Some(total) => format!(
                                "{etapa} {enviado:.1} de {:.1} MiB",
                                total as f64 / (1024. * 1024.)
                            ),
                            None => format!("{etapa} {enviado:.1} MiB"),
                        }
                    },
                );
                div().text_sm().text_color(rgb(0x34d399)).child(mensagem)
            }))
            .children(
                estado
                    .mensagem
                    .clone()
                    .map(|mensagem| texto(mensagem, 0xffffff99)),
            )
            .children(estado.link.as_ref().map(|link| {
                let copiar = link.clone();
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .bg(rgba(0x0000004d))
                    .rounded(px(4.))
                    .px_2()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_xs()
                            .child(link.clone()),
                    )
                    .child(botao(
                        "copiar-link",
                        "Copiar",
                        true,
                        true,
                        cx,
                        move |tela, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copiar.clone()));
                            tela.social_dome.compartilhamentos.mensagem =
                                Some("Convite copiado.".into());
                            cx.notify();
                        },
                    ))
            }))
            .child(rolagem::suave(
                "lista-compartilhamentos",
                div()
                    .min_h_0()
                    .when(estado.itens.is_empty(), |lista| {
                        lista.child(
                            texto(
                                "Compartilhe uma instância ou aceite um convite.",
                                0xffffff66,
                            )
                            .text_center()
                            .py_8(),
                        )
                    })
                    .children(
                        estado
                            .itens
                            .iter()
                            .map(|item| self.publicacao_social(item, !ocupado, cx)),
                    ),
            ));
        Some(
            div()
                .id("modal-compartilhamentos")
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x000000a8))
                .flex()
                .items_center()
                .justify_center()
                .child(lista)
                .children(
                    estado
                        .recebimento
                        .as_ref()
                        .map(|revisao| self.tela_recebimento(revisao, tamanho, cx)),
                ),
        )
    }

    fn publicacao_social(
        &self,
        item: &Publicacao,
        habilitado: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let dono = self.social_dome.perfil_no_canal.as_deref() == Some(item.dono.as_str());
        let publicado = item.versao.is_some();
        let id = &item.id;
        let mut acoes = div().flex().flex_wrap().items_center().gap_3();
        if dono {
            let instancia = item
                .instancia_id
                .clone()
                .and_then(|id| self.instancias.iter().find(|instancia| instancia.id == id));
            let origem = instancia.map(|instancia| (instancia.id.clone(), instancia.name.clone()));
            acoes = acoes
                .child(botao(
                    format!("publicar-{id}"),
                    "Revisar e publicar",
                    habilitado && origem.is_some(),
                    true,
                    cx,
                    move |tela, _, cx| {
                        if let Some((id, nome)) = origem.clone() {
                            tela.preparar_publicacao(id, nome, false, cx);
                        }
                    },
                ))
                .child({
                    let id = id.clone();
                    botao(
                        format!("convidar-{id}"),
                        "Gerar convite · 24h / 10 usos",
                        habilitado && publicado,
                        false,
                        cx,
                        move |tela, _, cx| tela.gerar_link(id.clone(), cx),
                    )
                })
                .child(self.botao_acao_publicacao(
                    id,
                    "definir_publica",
                    if item.publica_amigos == Some(true) {
                        "Tornar privada para amigos"
                    } else {
                        "Tornar pública para amigos"
                    },
                    habilitado && publicado,
                    json!({ "id": id, "publicaAmigos": item.publica_amigos != Some(true) }),
                    cx,
                ))
                .child(self.botao_acao_publicacao(
                    id,
                    "encerrar",
                    "Encerrar compartilhamento",
                    habilitado,
                    json!({ "id": id }),
                    cx,
                ));
        } else if item.convite_pendente {
            acoes = acoes
                .child(self.botao_acao_publicacao(
                    id,
                    "aceitar_amigo",
                    "Aceitar convite do amigo",
                    habilitado,
                    json!({ "id": id }),
                    cx,
                ))
                .child(self.botao_acao_publicacao(
                    id,
                    "sair",
                    "Recusar",
                    habilitado,
                    json!({ "id": id }),
                    cx,
                ));
        } else {
            let revisao = item.clone();
            let sair = id.clone();
            acoes = acoes
                .child(botao(
                    format!("receber-{id}"),
                    "Revisar instalação / atualização",
                    habilitado && publicado,
                    true,
                    cx,
                    move |tela, _, cx| tela.revisar_recebimento(revisao.clone(), cx),
                ))
                .child(botao(
                    format!("sair-{id}"),
                    "Desvincular e sair",
                    habilitado,
                    false,
                    cx,
                    move |tela, _, cx| tela.sair_compartilhamento(sair.clone(), cx),
                ));
        }
        let membros = item
            .membros
            .iter()
            .chain(&item.convidados)
            .map(|membro| {
                let nome = item
                    .nomes_membros
                    .get(membro)
                    .map(String::as_str)
                    .unwrap_or("Jogador");
                let rotulo = if item.convidados.contains(membro) {
                    format!("{nome} · Convite pendente")
                } else {
                    nome.to_owned()
                };
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(texto(rotulo, 0xffffff66))
                    .child(self.botao_acao_publicacao(
                        membro,
                        "remover",
                        "Remover",
                        habilitado,
                        json!({ "id": id, "membro": membro }),
                        cx,
                    ))
            })
            .collect::<Vec<_>>();
        let convites = item
            .convites
            .iter()
            .map(|convite| {
                let expira = chrono::DateTime::parse_from_rfc3339(&convite.expira_em)
                    .ok()
                    .map(|data| {
                        data.with_timezone(&chrono::Local)
                            .format("%d/%m/%Y %H:%M")
                            .to_string()
                    })
                    .unwrap_or_else(|| convite.expira_em.clone());
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(texto(
                        format!(
                            "Convite · {}/{} usos · até {expira}",
                            convite.usos, convite.limite_usos
                        ),
                        0xffffff66,
                    ))
                    .child(self.botao_acao_publicacao(
                        &convite.id,
                        "revogar",
                        "Revogar",
                        habilitado,
                        json!({ "id": id, "convite": convite.id }),
                        cx,
                    ))
            })
            .collect::<Vec<_>>();
        div()
            .id(super::super::id("publicacao-social", id))
            .border_t_1()
            .border_color(rgba(0xffffff1a))
            .py_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .child(div().min_w_0().truncate().child(item.nome.clone()))
                    .child(texto(
                        item.versao.as_ref().map_or_else(
                            || "Ainda não publicada".into(),
                            |versao| format!("Versão {}", versao.numero),
                        ),
                        0xffffff66,
                    )),
            )
            .child(acoes)
            .children((dono && publicado).then(|| self.convidar_amigos(item, habilitado, cx)))
            .children(convites)
            .children(membros)
    }

    fn botao_acao_publicacao(
        &self,
        chave: &str,
        acao: &'static str,
        rotulo: &'static str,
        habilitado: bool,
        dados: serde_json::Value,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        botao(
            format!("{acao}-{chave}"),
            rotulo,
            habilitado,
            acao == "aceitar_amigo",
            cx,
            move |tela, _, cx| tela.acao_compartilhamento(acao, dados.clone(), cx),
        )
    }

    fn convidar_amigos(&self, item: &Publicacao, habilitado: bool, cx: &mut Context<Self>) -> Div {
        let id = item.id.clone();
        let aberto = self.social_dome.compartilhamentos.convidando.as_deref() == Some(&id);
        div()
            .child(botao(
                format!("amigos-{id}"),
                "Convidar amigo…",
                habilitado,
                false,
                cx,
                move |tela, _, cx| {
                    tela.social_dome.compartilhamentos.convidando = (!aberto).then(|| id.clone());
                    cx.notify();
                },
            ))
            .when(aberto, |lista| {
                let elegiveis = self
                    .social_dome
                    .amigos
                    .iter()
                    .flat_map(|lista| &lista.amigos)
                    .filter(|amigo| {
                        !item.membros.contains(&amigo.friend_profile_id)
                            && !item.convidados.contains(&amigo.friend_profile_id)
                    });
                lista.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .bg(rgba(0x0000004d))
                        .p_2()
                        .children(elegiveis.map(|amigo| {
                            let dados = json!({ "id": item.id, "membro": amigo.friend_profile_id });
                            botao(
                                format!("convite-{}-{}", item.id, amigo.friend_profile_id),
                                amigo.nome.clone(),
                                habilitado,
                                false,
                                cx,
                                move |tela, _, cx| {
                                    tela.acao_compartilhamento("convidar_amigo", dados.clone(), cx)
                                },
                            )
                        })),
                )
            })
    }

    fn tela_recebimento(
        &self,
        revisao: &Recebimento,
        tamanho: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let diferencas = &revisao.alteracoes;
        let conflitos = !diferencas.conflitos.is_empty();
        let atualizando = diferencas.instancia_id.is_some();
        let marcada = revisao.aceita_conflitos;
        div().id("modal-recebimento-compartilhado").absolute().inset_0().occlude().bg(rgba(0x000000a8))
            .flex().items_center().justify_center()
            .child(div().w((tamanho.width - px(24.)).min(px(576.))).max_h(tamanho.height * 0.8)
                .flex().flex_col().gap_3().rounded(px(12.)).bg(rgb(0x17191c)).p_5()
                .child(div().text_lg().child(format!("{} · versão {}", revisao.nome, revisao.versao.numero)))
                .child(texto(format!("{} · {}", revisao.versao.previa.versao_minecraft,
                    revisao.versao.previa.loader.as_deref().unwrap_or("Vanilla")), 0xffffff80))
                .child(rolagem::suave("revisao-recebimento", div().min_h_0().flex().flex_col().gap_3()
                    .children([
                        ("adicionados", &diferencas.adicionados),
                        ("alterados", &diferencas.alterados),
                        ("removidos", &diferencas.removidos),
                    ].into_iter().map(|(rotulo, caminhos)| div()
                        .child(div().text_sm().child(format!("{} {rotulo}", caminhos.len())))
                        .children(caminhos.iter().map(|caminho| texto(caminho.clone(), 0xffffff80)))))
                    .when(atualizando, |lista| lista.child(texto(
                        "Mundos e opções pessoais serão preservados. Uma cópia de segurança será mantida.", 0xffffff80,
                    )))
                    .when(conflitos, |lista| lista.child(
                        div().id("aceitar-conflitos").cursor_pointer().focusable().tab_stop(true)
                            .flex().items_start().gap_2().text_sm().text_color(rgb(0xfcd34d))
                            .child(div().size(px(16.)).flex_shrink_0().border_1().border_color(rgb(0xfcd34d))
                                .rounded(px(3.)).flex().items_center().justify_center()
                                .when(marcada, |caixa| caixa.bg(rgb(0xfcd34d)).text_color(rgb(0x17191c))
                                    .child(icone("checagem", 12.))))
                            .child(format!("Substituir minhas alterações nestes arquivos: {}", diferencas.conflitos.join(", ")))
                            .on_click(cx.listener(|tela, _, _, cx| {
                                if let Some(revisao) = &mut tela.social_dome.compartilhamentos.recebimento {
                                    revisao.aceita_conflitos = !revisao.aceita_conflitos;
                                }
                                cx.notify();
                            }))
                    ))))
                .child(div().flex().justify_end().gap_3()
                    .child(botao("voltar-recebimento", "Voltar", true, false, cx, |tela, _, cx| {
                        tela.fechar_compartilhamentos(cx);
                    }))
                    .child(botao("instalar-compartilhamento", if atualizando { "Atualizar instância" } else { "Instalar" },
                        !conflitos || marcada, true, cx, |tela, _, cx| tela.receber_compartilhamento(cx)))))
    }
}

fn texto(rotulo: impl Into<gpui::SharedString>, cor: u32) -> Div {
    div().text_xs().text_color(rgba(cor)).child(rotulo.into())
}

fn botao(
    id: impl Into<gpui::SharedString>,
    rotulo: impl Into<gpui::SharedString>,
    habilitado: bool,
    destaque: bool,
    cx: &mut Context<Launcher>,
    clique: impl Fn(&mut Launcher, &mut gpui::Window, &mut Context<Launcher>) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .rounded(px(4.))
        .px_2()
        .py_1()
        .text_sm()
        .text_color(if destaque {
            rgba(0x34d399ff)
        } else {
            rgba(0xffffff99)
        })
        .child(rotulo.into())
        .when(habilitado, |botao| {
            botao
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .hover(|botao| botao.bg(rgba(0xffffff0d)).text_color(rgb(0xffffff)))
                .on_click(cx.listener(move |tela, _, janela, cx| clique(tela, janela, cx)))
        })
        .when(!habilitado, |botao| botao.opacity(0.4))
}
