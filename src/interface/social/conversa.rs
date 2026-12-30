use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, Corner, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Pixels, StatefulInteractiveElement, Styled,
};
use gpui_component::{
    button::{Button, ButtonVariants},
    input::Input,
    menu::{DropdownMenu, PopupMenuItem},
};

use super::super::{botao_social, componentes::icone, rolagem};
use super::{
    amigos::{avatar_amigo, imagem_atividade, nome_atividade, status_e_handle, tempo_relativo},
    Launcher,
};

impl Launcher {
    pub(in crate::interface) fn fechar_conversa(&mut self, cx: &mut Context<Self>) -> bool {
        if self.social_dome.conversa.take().is_some() {
            cx.notify();
            return true;
        }
        false
    }

    pub(in crate::interface) fn chat_social(
        &self,
        direita: Pixels,
        altura: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let conversa = self.social_dome.conversa.as_ref()?;
        let perfil_id = self.social_dome.perfil_no_canal.as_deref();
        let amigo = &conversa.amigo;
        let perfil = amigo.friend_profile_id.clone();
        let remover = amigo.clone();
        let tela = cx.weak_entity();
        let atividade = amigo
            .atividade_atual
            .as_ref()
            .filter(|atividade| atividade.tipo != "launcher");
        let pode_enviar =
            !conversa.enviando && !self.social_dome.mensagem.read(cx).value().trim().is_empty();

        Some(
            div()
                .id(("conversa-social", conversa.numero))
                .occlude()
                .absolute()
                .bottom_0()
                .right(direita)
                .w(px(360.))
                .h((altura * 0.7).clamp(px(380.), px(600.)).min(altura))
                .flex()
                .flex_col()
                .border_x_1()
                .border_t_1()
                .border_color(rgba(0xffffff1a))
                .bg(rgb(0x101011))
                .shadow_lg()
                .child(
                    div()
                        .h(px(56.))
                        .px_3()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .border_b_1()
                        .border_color(rgba(0xffffff14))
                        .child(
                            div()
                                .id("perfil-amigo-conversa")
                                .cursor_pointer()
                                .child(avatar_amigo(amigo, 32.))
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    t.fechar_conversa(cx);
                                    t.abrir_perfil(Some(perfil.clone()), cx);
                                })),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgba(0xffffffe6))
                                        .child(super::nomes::nome_social(
                                            &amigo.nome,
                                            cx,
                                            FontWeight::BOLD,
                                            rgba(0xffffffe6),
                                        )),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(9.))
                                        .text_color(rgba(0xffffff59))
                                        .child(status_e_handle(amigo)),
                                ),
                        )
                        .child(
                            Button::new("opcoes-conversa")
                                .ghost()
                                .size(px(28.))
                                .child(icone("maisVertical", 13.))
                                .dropdown_menu_with_anchor(Corner::TopRight, move |menu, _, _| {
                                    let remover = remover.clone();
                                    let tela = tela.clone();
                                    menu.item(PopupMenuItem::new("Remover amizade").on_click(
                                        move |_, janela, cx| {
                                            let _ = tela.update(cx, |tela, cx| {
                                                tela.confirmar_remocao_amigo(
                                                    remover.clone(),
                                                    janela,
                                                    cx,
                                                );
                                            });
                                        },
                                    ))
                                }),
                        )
                        .child(
                            botao_social("Fechar conversa", "fechar")
                                .size(px(28.))
                                .on_click(cx.listener(|tela, _, _, cx| {
                                    tela.fechar_conversa(cx);
                                })),
                        ),
                )
                .children(atividade.map(|atividade| {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .flex_shrink_0()
                        .border_b_1()
                        .border_color(rgba(0xffffff12))
                        .child(imagem_atividade(atividade, 28.))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .text_size(px(10.))
                                .text_color(rgba(0xffffffa6))
                                .child(div().truncate().child(nome_atividade(atividade).to_owned()))
                                .children(atividade.versao_minecraft.as_ref().map(|versao| {
                                    let loader = atividade.loader.as_deref().unwrap_or("");
                                    let ambiente = if loader.is_empty() {
                                        format!("Minecraft {versao}")
                                    } else {
                                        format!("Minecraft {versao} · {loader}")
                                    };
                                    div()
                                        .truncate()
                                        .text_size(px(9.))
                                        .text_color(rgba(0xffffff40))
                                        .child(ambiente.to_uppercase())
                                })),
                        )
                        .children(self.solicitar_instancia_botao(amigo, cx))
                        .children(self.instalar_atividade_botao(amigo, cx))
                }))
                .children(self.estado_instalacao_atividade())
                .children(
                    self.social_dome
                        .transferencias
                        .mensagem
                        .as_ref()
                        .map(|mensagem| {
                            div()
                                .px_3()
                                .py_2()
                                .text_size(px(9.))
                                .text_color(rgba(0xd1fae599))
                                .child(mensagem.clone())
                        }),
                )
                .child(
                    rolagem::suave(
                        ("mensagens-chat", conversa.numero),
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .px_3()
                            .py_4()
                            .bg(rgb(0x0d0d0e))
                            .when(conversa.mensagens.is_empty(), |lista| {
                                lista.child(
                                    div()
                                        .py_8()
                                        .text_center()
                                        .text_size(px(10.))
                                        .text_color(rgba(0xffffff40))
                                        .child(if conversa.carregando {
                                            "Carregando conversa..."
                                        } else {
                                            "Nenhuma mensagem ainda."
                                        }),
                                )
                            })
                            .children(conversa.mensagens.iter().map(|mensagem| {
                                let propria = perfil_id == Some(mensagem.de_perfil_id.as_str());
                                div()
                                    .flex()
                                    .flex_shrink_0()
                                    .when(propria, |linha| linha.justify_end())
                                    .child(
                                        div()
                                            .max_w(px(260.))
                                            .border_1()
                                            .border_color(rgba(0xffffff12))
                                            .bg(rgba(0xffffff0a))
                                            .px_2p5()
                                            .py_2()
                                            .text_size(px(11.))
                                            .line_height(px(16.))
                                            .text_color(rgba(0xffffffbf))
                                            .when(propria, |cartao| {
                                                cartao
                                                    .border_color(rgba(0x6ee7b71f))
                                                    .bg(rgba(0x6ee7b712))
                                                    .text_color(rgba(0xecfdf5e6))
                                            })
                                            .child(mensagem.conteudo.clone())
                                            .child(
                                                div()
                                                    .text_right()
                                                    .text_size(px(8.))
                                                    .line_height(px(12.))
                                                    .text_color(rgba(0xffffff40))
                                                    .child(tempo_relativo(Some(
                                                        &mensagem.criado_em,
                                                    ))),
                                            ),
                                    )
                            })),
                    )
                    .acompanhar_fim(conversa.mensagens.len()),
                )
                .child(
                    div()
                        .p_2p5()
                        .flex_shrink_0()
                        .border_t_1()
                        .border_color(rgba(0xffffff14))
                        .bg(rgb(0x111112))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .p_1()
                                .border_1()
                                .border_color(rgba(0xffffff1a))
                                .bg(rgba(0x00000033))
                                .child(
                                    div().flex_1().min_w_0().child(
                                        Input::new(&self.social_dome.mensagem)
                                            .appearance(false)
                                            .text_size(px(11.)),
                                    ),
                                )
                                .child(
                                    botao_social("Enviar mensagem", "setaDireita")
                                        .size(px(32.))
                                        .when(pode_enviar, |botao| {
                                            botao
                                                .bg(rgba(0x34d3991f))
                                                .text_color(rgb(0x6ee7b7))
                                                .on_click(cx.listener(|tela, _, janela, cx| {
                                                    tela.enviar_mensagem(janela, cx);
                                                }))
                                        })
                                        .when(!pode_enviar, |botao| {
                                            botao.cursor_not_allowed().text_color(rgba(0xffffff26))
                                        }),
                                ),
                        )
                        .children(conversa.erro.as_ref().map(|erro| {
                            div()
                                .mt_1p5()
                                .px_1()
                                .text_size(px(9.))
                                .text_color(rgba(0xfecacab3))
                                .child(erro.clone())
                        })),
                ),
        )
    }
}
