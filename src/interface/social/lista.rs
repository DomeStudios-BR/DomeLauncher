use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Task,
};
use gpui_component::input::Input;

use super::super::{
    componentes::{acao, icone, painel},
    rolagem,
};
use super::{
    amigos::{imagem_social, iniciais, status_amigo, tempo_relativo},
    api::{self, PerfilBuscaAmizadeLauncherApi, RespostaAmigosLauncherApi},
    api_publica, contagem_nao_lidas, id, Amizade, Launcher, Status,
};

#[derive(Default)]
pub(super) struct ListaSocial {
    aba: Aba,
    online_recolhidos: bool,
    offline_recolhidos: bool,
    busca: Busca,
    tarefa: Option<Task<()>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Aba {
    #[default]
    Amigos,
    Pedidos,
}

#[derive(Default)]
enum Busca {
    #[default]
    Inativa,
    Carregando,
    Encontrado(PerfilBuscaAmizadeLauncherApi),
    Vazia,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grupo {
    Jogando,
    Online,
    Offline,
}

impl ListaSocial {
    pub(super) fn abrir_pedidos(&mut self) {
        self.aba = Aba::Pedidos;
    }
}

impl Launcher {
    pub(super) fn buscar_amigo_social(&mut self, cx: &mut Context<Self>) {
        let painel = &mut self.social_dome;
        painel.lista.tarefa = None;
        painel.lista.busca = Busca::Inativa;
        cx.notify();
        let Some(perfil) = painel.perfil_no_canal.clone() else {
            return;
        };
        let campo = painel.filtro.read(cx).value();
        let handle = campo.trim().trim_start_matches('@').to_ascii_lowercase();
        if !(3..=24).contains(&handle.len())
            || !handle
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_'))
            || painel.amigos.as_ref().is_some_and(|lista| {
                lista.amigos.iter().any(|amigo| {
                    amigo
                        .handle
                        .as_ref()
                        .is_some_and(|atual| atual.eq_ignore_ascii_case(&handle))
                })
            })
        {
            return;
        }

        let servico = painel.servico.clone();
        let runtime = self.runtime.clone();
        painel.lista.tarefa = Some(cx.spawn(async move |tela, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(450))
                .await;
            if tela
                .update(cx, |tela, cx| {
                    tela.social_dome.lista.busca = Busca::Carregando;
                    cx.notify();
                })
                .is_err()
            {
                return;
            }
            let resultado = runtime
                .spawn(async move {
                    api::search_launcher_friend_by_handle(
                        api_publica(),
                        servico.token_para_perfil(&perfil).await?,
                        handle,
                    )
                    .await
                })
                .await;
            let _ = tela.update(cx, |tela, cx| {
                tela.social_dome.lista.busca = match resultado {
                    Ok(Ok(Some(perfil))) => Busca::Encontrado(perfil),
                    _ => Busca::Vazia,
                };
                cx.notify();
            });
        }));
    }

    pub(super) fn lista_amigos(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let painel_social = &self.social_dome;
        let amigos = painel_social.amigos.as_ref();
        let total = amigos.map_or(0, |lista| lista.amigos.len());
        let pedidos = amigos.map_or(0, |lista| lista.pendentes_recebidas.len())
            + painel_social.transferencias.total_pendentes();
        let ativa = painel_social.lista.aba;
        painel()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(rgb(0x151515))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .p_1()
                    .border_b_1()
                    .border_color(rgba(0xffffff12))
                    .children(
                        [
                            (Aba::Amigos, "Amigos", "pessoas"),
                            (Aba::Pedidos, "Pedidos", "email"),
                        ]
                        .into_iter()
                        .map(|(aba, rotulo, imagem)| {
                            div()
                                .id(rotulo)
                                .flex_1()
                                .h(px(35.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .border_1()
                                .border_color(rgba(0xffffff00))
                                .cursor_pointer()
                                .focusable()
                                .tab_stop(true)
                                .text_size(px(10.))
                                .font_weight(FontWeight::BLACK)
                                .text_color(rgba(0xffffff59))
                                .hover(|botao| botao.text_color(rgba(0xffffff99)))
                                .when(aba == ativa, |botao| {
                                    botao
                                        .border_color(rgba(0xffffff1f))
                                        .bg(rgba(0xffffff0d))
                                        .text_color(rgba(0xffffffd9))
                                })
                                .child(icone(imagem, 11.))
                                .child(rotulo.to_uppercase())
                                .when(aba == Aba::Amigos, |botao| {
                                    botao.child(
                                        div()
                                            .text_size(px(9.))
                                            .opacity(0.5)
                                            .child(total.to_string()),
                                    )
                                })
                                .when(aba == Aba::Pedidos && pedidos > 0, |botao| {
                                    botao.child(contagem_nao_lidas(pedidos as u32))
                                })
                                .on_click(cx.listener(move |tela, _, _, cx| {
                                    tela.social_dome.lista.aba = aba;
                                    cx.notify();
                                }))
                        }),
                    ),
            )
            .child(crate::interface::animacoes::aba(
                ("aba-social", ativa as usize),
                div().flex_1().min_h_0().flex().flex_col().child(
                    if painel_social.perfil.is_none() {
                        texto_central("Entre com a Microsoft para usar o social.")
                            .into_any_element()
                    } else if ativa == Aba::Amigos {
                        self.render_amigos(amigos, cx).into_any_element()
                    } else {
                        self.render_pedidos(amigos, cx).into_any_element()
                    },
                ),
            ))
    }

    pub(super) fn amigos_filtrados(
        &self,
        cx: &Context<Self>,
    ) -> impl Iterator<Item = &api::AmigoLauncherApi> {
        let filtro = self
            .social_dome
            .filtro
            .read(cx)
            .value()
            .trim()
            .trim_start_matches('@')
            .to_lowercase();
        self.social_dome
            .amigos
            .as_ref()
            .into_iter()
            .flat_map(|lista| &lista.amigos)
            .filter(move |amigo| {
                filtro.is_empty()
                    || amigo.nome.to_lowercase().contains(&filtro)
                    || amigo
                        .handle
                        .as_ref()
                        .is_some_and(|handle| handle.to_lowercase().contains(&filtro))
            })
    }

    fn render_amigos(
        &self,
        amigos: Option<&RespostaAmigosLauncherApi>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let painel = &self.social_dome;
        let exibidos = self.amigos_filtrados(cx);
        let mut grupos = [Vec::new(), Vec::new(), Vec::new()];
        for amigo in exibidos {
            let grupo = if status_amigo(amigo) == Status::Invisivel {
                Grupo::Offline
            } else if amigo
                .atividade_atual
                .as_ref()
                .is_some_and(|atividade| atividade.tipo != "launcher")
            {
                Grupo::Jogando
            } else {
                Grupo::Online
            };
            grupos[grupo as usize].push(amigo);
        }

        let resultado = match &painel.lista.busca {
            Busca::Carregando => Some(texto_central("Buscando perfil...").into_any_element()),
            Busca::Encontrado(perfil)
                if !grupos
                    .iter()
                    .flatten()
                    .any(|amigo| amigo.friend_profile_id == perfil.perfil_id) =>
            {
                Some(
                    self.perfil_encontrado(perfil, amigos, cx)
                        .into_any_element(),
                )
            }
            Busca::Vazia if grupos.iter().all(Vec::is_empty) => {
                Some(texto_central("Nenhum usuário encontrado.").into_any_element())
            }
            _ => None,
        };

        div()
            .min_h_0()
            .flex_1()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .child(
                div()
                    .flex()
                    .h(px(36.))
                    .flex_shrink_0()
                    .items_center()
                    .gap_1()
                    .px_3()
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgb(0x101010))
                    .text_color(rgba(0xffffff4d))
                    .child(icone("pesquisar", 11.))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&painel.filtro)
                                .appearance(false)
                                .text_size(px(10.)),
                        ),
                    ),
            )
            .children(resultado)
            .child(rolagem::suave(
                "lista-amigos",
                div()
                    .min_h_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .pr_1()
                    .when(amigos.is_none() && painel.consultando, |lista| {
                        lista.child(texto_central("Carregando..."))
                    })
                    .when(
                        !painel.consultando
                            && painel.erro.is_none()
                            && painel
                                .filtro
                                .read(cx)
                                .value()
                                .trim()
                                .trim_start_matches('@')
                                .is_empty()
                            && grupos.iter().all(Vec::is_empty),
                        |lista| lista.child(texto_central("Nenhum amigo.")),
                    )
                    .children(
                        [Grupo::Jogando, Grupo::Online, Grupo::Offline]
                            .into_iter()
                            .zip(grupos)
                            .filter(|(_, amigos)| !amigos.is_empty())
                            .map(|(grupo, amigos)| {
                                let (rotulo, fechado) = match grupo {
                                    Grupo::Jogando => ("EM JOGO", false),
                                    Grupo::Online => ("ONLINE", painel.lista.online_recolhidos),
                                    Grupo::Offline => ("OFFLINE", painel.lista.offline_recolhidos),
                                };
                                let titulo = div()
                                    .px_1()
                                    .h(px(16.))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_size(px(8.))
                                    .font_weight(FontWeight::BLACK)
                                    .text_color(rgba(0xffffff40))
                                    .when(grupo == Grupo::Jogando, |titulo| {
                                        titulo.text_color(rgba(0x6ee7b7a6))
                                    });
                                let titulo = if grupo == Grupo::Jogando {
                                    titulo.child(rotulo).into_any_element()
                                } else {
                                    titulo
                                        .id(rotulo)
                                        .cursor_pointer()
                                        .focusable()
                                        .tab_stop(true)
                                        .hover(|titulo| titulo.text_color(rgba(0xffffff80)))
                                        .child(icone(
                                            if fechado {
                                                "chevronDireita"
                                            } else {
                                                "chevronBaixo"
                                            },
                                            7.,
                                        ))
                                        .child(rotulo)
                                        .on_click(cx.listener(move |tela, _, _, cx| {
                                            let lista = &mut tela.social_dome.lista;
                                            match grupo {
                                                Grupo::Online => {
                                                    lista.online_recolhidos =
                                                        !lista.online_recolhidos
                                                }
                                                Grupo::Offline => {
                                                    lista.offline_recolhidos =
                                                        !lista.offline_recolhidos
                                                }
                                                Grupo::Jogando => {}
                                            }
                                            cx.notify();
                                        }))
                                        .into_any_element()
                                };
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_shrink_0()
                                    .gap_1p5()
                                    .child(titulo)
                                    .when(!fechado, |lista| {
                                        lista.children(
                                            amigos
                                                .into_iter()
                                                .map(|amigo| self.linha_amigo(amigo, cx)),
                                        )
                                    })
                            }),
                    ),
            ))
    }

    fn perfil_encontrado(
        &self,
        perfil: &PerfilBuscaAmizadeLauncherApi,
        amigos: Option<&RespostaAmigosLauncherApi>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let acao_perfil =
            amigos.and_then(|lista| Amizade::para_perfil(lista, &perfil.perfil_id, &perfil.handle));
        let enviado = amigos.is_some() && acao_perfil.is_none();
        let aceitar = matches!(acao_perfil, Some(Amizade::Responder(..)));
        let pode_enviar = acao_perfil.is_some()
            && !self.social_dome.operacao_social_em_andamento()
            && !self.social_dome.consultando;
        let id = perfil.perfil_id.clone();
        let avatar = imagem_social(perfil.avatar_url.as_deref(), 32.);
        painel()
            .flex()
            .items_center()
            .gap_2p5()
            .p_2p5()
            .child(
                div()
                    .id("abrir-perfil-encontrado")
                    .cursor_pointer()
                    .on_click(cx.listener(move |t, _, _, cx| t.abrir_perfil(Some(id.clone()), cx)))
                    .size(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(9.))
                    .font_weight(FontWeight::BLACK)
                    .text_color(rgba(0xffffff8c))
                    .when(avatar.is_none(), |d| d.child(iniciais(&perfil.nome)))
                    .children(avatar),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(11.))
                            .truncate()
                            .child(perfil.nome.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(rgba(0xffffff59))
                            .child(format!("@{}", perfil.handle)),
                    ),
            )
            .child(
                acao(
                    "adicionar-amigo",
                    if enviado {
                        "Enviado"
                    } else if aceitar {
                        "Aceitar"
                    } else {
                        "Adicionar"
                    },
                    if aceitar { "checagem" } else { "mais" },
                )
                .px_2()
                .py_1p5()
                .text_size(px(9.))
                .when(pode_enviar, |botao| {
                    botao
                        .border_color(rgba(0x34d39940))
                        .bg(rgba(0x34d39912))
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            if let Some(acao) = &acao_perfil {
                                tela.alterar_amizade(acao.clone(), cx);
                            }
                        }))
                })
                .when(!pode_enviar, |botao| {
                    botao.cursor_not_allowed().opacity(0.45)
                }),
            )
    }

    fn render_pedidos(
        &self,
        amigos: Option<&RespostaAmigosLauncherApi>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let recebidos = amigos
            .into_iter()
            .flat_map(|lista| &lista.pendentes_recebidas);
        let enviados = amigos
            .into_iter()
            .flat_map(|lista| &lista.pendentes_enviadas);
        rolagem::suave(
            "pedidos-amizade",
            div()
                .min_h_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .when(
                    !self.tem_transferencias()
                        && amigos.is_none_or(|lista| {
                            lista.pendentes_recebidas.is_empty()
                                && lista.pendentes_enviadas.is_empty()
                        }),
                    |lista| lista.child(texto_central("Nenhum pedido.")),
                )
                .children(
                    self.social_dome
                        .transferencias
                        .mensagem
                        .as_ref()
                        .map(|mensagem| {
                            div()
                                .text_size(px(9.))
                                .text_color(rgba(0xffffff8c))
                                .child(mensagem.clone())
                        }),
                )
                .children(self.pedidos_transferencia(cx))
                .children(recebidos.map(|pedido| {
                    let handle = pedido
                        .de_handle
                        .as_ref()
                        .map(|handle| format!("@{handle} · "))
                        .unwrap_or_default();
                    painel()
                        .p_2p5()
                        .flex_shrink_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(avatar_pedido(&pedido.de_nome, pedido.avatar_url.as_deref()))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(11.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(pedido.de_nome.clone()),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(9.))
                                                .text_color(rgba(0xffffff4d))
                                                .child(format!(
                                                    "{handle}{}",
                                                    tempo_relativo(Some(&pedido.criado_em))
                                                )),
                                        ),
                                ),
                        )
                        .child(
                            div().flex().gap_1p5().mt_2().children(
                                [
                                    ("Recusar", "recusar", "fechar"),
                                    ("Aceitar", "aceitar", "checagem"),
                                ]
                                .into_iter()
                                .map(
                                    |(rotulo, decisao, imagem)| {
                                        let pedido_id = pedido.id.clone();
                                        acao(id(decisao, &pedido.id), rotulo, imagem)
                                            .flex_1()
                                            .py_1p5()
                                            .text_size(px(9.))
                                            .on_click(cx.listener(move |tela, _, _, cx| {
                                                tela.alterar_amizade(
                                                    Amizade::Responder(pedido_id.clone(), decisao),
                                                    cx,
                                                )
                                            }))
                                    },
                                ),
                            ),
                        )
                }))
                .children(enviados.map(|pedido| {
                    let cancelar = pedido.id.clone();
                    painel()
                        .p_2p5()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(avatar_pedido(
                            &pedido.para_nome,
                            pedido.avatar_url.as_deref(),
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.))
                                .child(pedido.para_nome.clone()),
                        )
                        .child(
                            acao(id("cancelar", &pedido.id), "Cancelar", "fechar")
                                .py_1p5()
                                .text_size(px(9.))
                                .on_click(cx.listener(move |tela, _, _, cx| {
                                    tela.alterar_amizade(Amizade::Cancelar(cancelar.clone()), cx)
                                })),
                        )
                })),
        )
    }
}

fn texto_central(texto: &'static str) -> Div {
    div()
        .py_2()
        .text_center()
        .text_size(px(10.))
        .text_color(rgba(0xffffff4d))
        .child(texto)
}

fn avatar_pedido(nome: &str, url: Option<&str>) -> Div {
    let avatar = imagem_social(url, 30.);
    div()
        .size(px(30.))
        .rounded(px(6.))
        .overflow_hidden()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(0xffffff12))
        .text_size(px(11.))
        .when(avatar.is_none(), |d| d.child(iniciais(nome)))
        .children(avatar)
}
