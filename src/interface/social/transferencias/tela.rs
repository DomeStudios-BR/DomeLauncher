use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, Div, FontWeight, IntoElement, ParentElement, Pixels,
    StatefulInteractiveElement, Styled,
};

use super::super::super::componentes::{acao, icone, painel};
use super::super::{id, AmigoLauncherApi};
use super::{Andamento, Direcao, Launcher, Pedido, Situacao};

impl Launcher {
    pub(in crate::interface::social) fn solicitar_instancia_botao(
        &self,
        amigo: &AmigoLauncherApi,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let atividade = amigo.atividade_atual.as_ref()?;
        if atividade.publica_amigos == Some(true) && atividade.compartilhamento_id.is_some() {
            let id_publicacao = atividade.compartilhamento_id.clone().unwrap_or_default();
            let nome = atividade
                .instancia_nome
                .clone()
                .unwrap_or_else(|| "Instância compartilhada".into());
            return Some(
                acao(
                    id(
                        "instalar-compartilhamento-publico",
                        &amigo.friend_profile_id,
                    ),
                    "Baixar",
                    "download",
                )
                .px_2()
                .py_1()
                .text_size(px(9.))
                .border_color(rgba(0x34d39933))
                .bg(rgba(0x34d39912))
                .text_color(rgba(0xa7f3d0dd))
                .on_click(cx.listener(move |tela, _, _, cx| {
                    cx.stop_propagation();
                    tela.revisar_compartilhamento_publico(id_publicacao.clone(), nome.clone(), cx);
                })),
            );
        }
        if atividade.tipo != "instancia_personalizada" || atividade.publica_amigos == Some(true) {
            return None;
        }
        let amigo = amigo.clone();
        let transferencias = &self.social_dome.transferencias;
        let pendente = transferencias
            .solicitando
            .contains(&amigo.friend_profile_id)
            || transferencias.pedidos.iter().any(|pedido| {
                pedido.direcao == Direcao::Recebimento
                    && pedido.friend_profile_id == amigo.friend_profile_id
                    && pedido.instancia_id.as_ref() == atividade.instancia_id.as_ref()
                    && !pedido.status.terminal()
            });
        Some(
            acao(
                id("solicitar-instancia", &amigo.friend_profile_id),
                if pendente { "Solicitado" } else { "Solicitar" },
                "download",
            )
            .px_2()
            .py_1()
            .text_size(px(9.))
            .border_color(rgba(0x34d39933))
            .bg(rgba(0x34d39912))
            .text_color(rgba(0xa7f3d0dd))
            .when(!pendente, |b| {
                b.on_click(cx.listener(move |tela, _, _, cx| {
                    cx.stop_propagation();
                    tela.solicitar_transferencia(amigo.clone(), cx);
                }))
            })
            .when(pendente, |b| b.opacity(0.5).cursor_not_allowed()),
        )
    }

    pub(in crate::interface::social) fn tem_transferencias(&self) -> bool {
        !self.social_dome.transferencias.pedidos.is_empty()
    }

    pub(in crate::interface::social) fn pedidos_transferencia(
        &self,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        self.social_dome
            .transferencias
            .pedidos
            .iter()
            .map(|pedido| self.pedido_transferencia(pedido, cx))
            .collect()
    }

    fn pedido_transferencia(&self, pedido: &Pedido, cx: &mut Context<Self>) -> Div {
        let transferencias = &self.social_dome.transferencias;
        let id_pedido = pedido.pedido_id.as_str();
        let nome_amigo = self
            .social_dome
            .amigos
            .as_ref()
            .and_then(|amigos| {
                amigos
                    .amigos
                    .iter()
                    .find(|amigo| amigo.friend_profile_id == pedido.friend_profile_id)
            })
            .map(|amigo| amigo.nome.as_str())
            .unwrap_or("Amigo");
        let andamento = transferencias.andamento.get(id_pedido);
        let processando = transferencias.acoes.contains(id_pedido);
        let pode_revisar = !processando
            && !transferencias.preparando_revisao.contains(id_pedido)
            && !matches!(andamento, Some(Andamento::EmCurso { .. }))
            && (pedido.pendente_envio()
                || (pedido.direcao == Direcao::Envio
                    && pedido.status == Situacao::AguardandoUpload
                    && pedido.token_upload.is_some()));
        let botao_rever = pedido.clone();
        let botao_receber = pedido.clone();
        let recusar = id_pedido.to_owned();
        let cancelar = id_pedido.to_owned();
        let estado = match andamento {
            Some(Andamento::Erro(erro)) => erro.as_str(),
            Some(Andamento::Concluido) if pedido.direcao == Direcao::Envio => {
                "Pacote enviado. Aguardando a importação."
            }
            Some(Andamento::Concluido) => "Instância instalada na biblioteca.",
            Some(Andamento::EmCurso { .. }) => "Transferindo instância...",
            None => pedido.status.rotulo(),
        };
        painel()
            .p_2p5()
            .flex_shrink_0()
            .bg(rgba(0x34d39907))
            .border_color(rgba(0x34d39926))
            .child(
                div()
                    .flex()
                    .gap_2p5()
                    .items_start()
                    .child(
                        div()
                            .size(px(32.))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .items_center()
                            .text_color(rgba(0x6ee7b7b3))
                            .child(icone("download", 14.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(nome_amigo.to_owned()),
                            )
                            .child(
                                div()
                                    .mt_0p5()
                                    .text_size(px(8.))
                                    .font_weight(FontWeight::BLACK)
                                    .text_color(rgba(0x6ee7b78c))
                                    .child("TRANSFERÊNCIA DE INSTÂNCIA"),
                            )
                            .child(
                                div()
                                    .mt_1()
                                    .truncate()
                                    .text_size(px(10.))
                                    .text_color(rgba(0xffffff80))
                                    .child(pedido.nome().to_owned()),
                            ),
                    ),
            )
            .when(!pedido.pendente_envio() || andamento.is_some(), |cartao| {
                cartao.child(
                    div()
                        .mt_1()
                        .text_size(px(9.))
                        .text_color(rgba(0xffffff8c))
                        .child(estado.to_owned()),
                )
            })
            .when(!pedido.status.terminal() && !processando, |cartao| {
                cartao.child(
                    div()
                        .mt_2()
                        .flex()
                        .gap_1p5()
                        .flex_wrap()
                        .when(pedido.pendente_envio(), |linha| {
                            linha.child(
                                acao(id("recusar-transferencia", id_pedido), "Recusar", "fechar")
                                    .flex_1()
                                    .py_1p5()
                                    .text_size(px(8.))
                                    .on_click(cx.listener(move |tela, _, _, cx| {
                                        tela.responder_transferencia(recusar.clone(), None, cx)
                                    })),
                            )
                        })
                        .when(!pedido.pendente_envio(), |linha| {
                            linha.child(
                                acao(
                                    id("cancelar-transferencia", id_pedido),
                                    "Cancelar",
                                    "fechar",
                                )
                                .py_1p5()
                                .text_size(px(8.))
                                .on_click(cx.listener(
                                    move |tela, _, _, cx| {
                                        tela.cancelar_transferencia(cancelar.clone(), cx)
                                    },
                                )),
                            )
                        })
                        .when(pode_revisar, |linha| {
                            linha.child(
                                acao(
                                    id("revisar-transferencia", id_pedido),
                                    if pedido.pendente_envio() {
                                        "Revisar e aceitar"
                                    } else {
                                        "Revisar envio"
                                    },
                                    "checagem",
                                )
                                .flex_1()
                                .py_1p5()
                                .text_size(px(8.))
                                .bg(rgba(0x34d39910))
                                .border_color(rgba(0x34d39933))
                                .text_color(rgb(0xa7f3d0))
                                .on_click(cx.listener(
                                    move |tela, _, _, cx| {
                                        tela.revisar_transferencia(botao_rever.clone(), cx)
                                    },
                                )),
                            )
                        })
                        .when(
                            pedido.status == Situacao::ProntoDownload
                                && matches!(andamento, Some(Andamento::Erro(_))),
                            |linha| {
                                linha.child(
                                    acao(
                                        id("repetir-transferencia", id_pedido),
                                        "Tentar novamente",
                                        "recarregar",
                                    )
                                    .py_1p5()
                                    .text_size(px(8.))
                                    .on_click(cx.listener(
                                        move |tela, _, _, cx| {
                                            tela.receber_transferencia(botao_receber.clone(), cx)
                                        },
                                    )),
                                )
                            },
                        ),
                )
            })
    }

    pub(in crate::interface) fn progresso_social_global(
        &self,
        recuo: Pixels,
    ) -> Option<impl IntoElement> {
        let transferencias = &self.social_dome.transferencias;
        let (pedido, andamento) = transferencias.pedidos.iter().find_map(|pedido| {
            if pedido.direcao != Direcao::Recebimento || pedido.status.terminal() {
                return None;
            }
            let andamento = transferencias.andamento.get(&pedido.pedido_id);
            (andamento.is_some() || pedido.status == Situacao::AguardandoUpload)
                .then_some((pedido, andamento))
        })?;
        let (mensagem, percentual) = match andamento {
            Some(Andamento::Erro(erro)) => (erro.clone(), None),
            Some(Andamento::Concluido) => ("Instância instalada na biblioteca.".into(), Some(100.)),
            Some(Andamento::EmCurso {
                progresso: Some(p), ..
            }) => {
                let contabilizado = p
                    .total
                    .filter(|t| *t > 0)
                    .map(|total| (100. * p.bytes as f64 / total as f64).clamp(0., 100.) as f32);
                let texto = if p.etapa == "recebendo" && p.total.is_none_or(|total| p.bytes < total)
                {
                    "Baixando a instância..."
                } else {
                    "Instalando a instância..."
                };
                (texto.into(), contabilizado)
            }
            Some(Andamento::EmCurso { .. }) => {
                ("Baixando e instalando a instância...".into(), None)
            }
            None => ("O amigo está preparando o pacote...".into(), None),
        };
        Some(
            painel()
                .absolute()
                .bottom(px(96.))
                .right(recuo)
                .w(px(310.))
                .p_3()
                .bg(rgb(0x17191c))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .truncate()
                        .child(pedido.nome().to_owned()),
                )
                .child(
                    div()
                        .mt_2()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .text_xs()
                        .child(mensagem)
                        .children(percentual.map(|valor| div().child(format!("{valor:.0}%")))),
                )
                .children(percentual.map(|valor| {
                    div().mt_2().h(px(4.)).bg(rgba(0xffffff1a)).child(
                        div()
                            .h_full()
                            .w(gpui::relative(valor / 100.))
                            .bg(rgb(0x34d399)),
                    )
                })),
        )
    }
}
