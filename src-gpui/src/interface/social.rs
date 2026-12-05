use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Div, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};

use crate::{
    comandos::social_launcher::{
        self as api, AmigoLauncherApi, MensagemChatLauncherApi, PerfilSocialLauncherApi,
        RespostaAmigosLauncherApi,
    },
    dome_social::{api_publica, ServicoSocial},
    launcher::MinecraftAccount,
};

use super::{
    botao_social,
    componentes::{acao, icone, painel},
    rolagem, Launcher, Pagina,
};

pub(super) struct PainelSocial {
    pub servico: ServicoSocial,
    pub perfil: Option<PerfilSocialLauncherApi>,
    amigos: Option<RespostaAmigosLauncherApi>,
    filtro: Entity<InputState>,
    mensagem: Entity<InputState>,
    pub(super) erro: Option<String>,
    consultando: bool,
    operando: bool,
    pub(super) conectando: bool,
    conversa: Option<Conversa>,
}

struct Conversa {
    amigo: AmigoLauncherApi,
    mensagens: Vec<MensagemChatLauncherApi>,
    enviando: bool,
    erro: Option<String>,
}

enum Amizade {
    Enviar(String),
    Responder(String, &'static str),
    Cancelar(String),
    Remover(String),
}

impl PainelSocial {
    pub fn novo(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        let filtro =
            cx.new(|cx| InputState::new(janela, cx).placeholder("Buscar amigo pelo @handle"));
        cx.subscribe(&filtro, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let mensagem =
            cx.new(|cx| InputState::new(janela, cx).placeholder("Digite uma mensagem..."));
        cx.subscribe_in(&mensagem, janela, |tela, _, evento, janela, cx| {
            if matches!(evento, InputEvent::PressEnter { secondary: false }) {
                tela.enviar_mensagem(janela, cx);
            }
        })
        .detach();
        Self {
            servico: ServicoSocial::default(),
            perfil: None,
            amigos: None,
            filtro,
            mensagem,
            erro: None,
            consultando: false,
            operando: false,
            conectando: false,
            conversa: None,
        }
    }
}

impl Launcher {
    pub(super) fn carregar_sessao_social(&mut self, cx: &mut Context<Self>) {
        let servico = self.social_dome.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.perfil_salvo().await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| match resultado {
                Ok(Some(perfil)) if tela.social_dome.perfil.is_none() => {
                    tela.receber_perfil_social(perfil, cx)
                }
                Err(erro) if tela.social_dome.perfil.is_none() => {
                    tela.social_dome.erro = Some(erro);
                    cx.notify();
                }
                _ => {}
            });
        })
        .detach();

        cx.spawn(async move |tela, cx| loop {
            cx.background_executor().timer(Duration::from_secs(8)).await;
            let Ok(()) = tela.update(cx, |tela, cx| {
                if tela.social_dome.perfil.is_some() {
                    tela.carregar_amigos(cx);
                    tela.carregar_conversa(cx);
                }
            }) else {
                break;
            };
        })
        .detach();
    }

    pub(super) fn autenticar_social(&mut self, conta: MinecraftAccount, cx: &mut Context<Self>) {
        if self.social_dome.conectando {
            return;
        }
        self.social_dome.erro = None;
        self.social_dome.conectando = true;
        let servico = self.social_dome.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.autenticar(conta).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.social_dome.conectando = false;
                match resultado {
                    Ok(perfil) => tela.receber_perfil_social(perfil, cx),
                    Err(erro) => tela.social_dome.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn receber_perfil_social(&mut self, perfil: PerfilSocialLauncherApi, cx: &mut Context<Self>) {
        self.social_dome.perfil = Some(perfil);
        self.atualizar_sessao_projetos(cx);
        self.carregar_favoritos(cx);
        self.social_dome.erro = None;
        self.carregar_amigos(cx);
        if self.pagina == Pagina::Perfil(None) {
            self.carregar_perfil(cx);
        }
        cx.notify();
    }

    pub(super) fn iniciar_social(&mut self, cx: &mut Context<Self>) {
        if let Some(conta) = self
            .estado
            .as_ref()
            .and_then(crate::auth::check_auth_status)
        {
            self.autenticar_social(conta, cx);
        } else {
            self.iniciar_login(cx);
        }
    }

    pub(super) fn abrir_perfil(&mut self, perfil_id: Option<String>, cx: &mut Context<Self>) {
        self.social = false;
        self.navegar(Pagina::Perfil(perfil_id), cx);
    }

    fn carregar_amigos(&mut self, cx: &mut Context<Self>) {
        if self.social_dome.consultando {
            return;
        }
        self.social_dome.consultando = true;
        let servico = self.social_dome.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            api::get_launcher_friends(api_publica(), servico.token().await?).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.social_dome.consultando = false;
                match resultado {
                    Ok(amigos) => tela.social_dome.amigos = Some(amigos),
                    Err(erro) if tela.social_dome.amigos.is_none() => {
                        tela.social_dome.erro = Some(erro)
                    }
                    Err(_) => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn alterar_amizade(&mut self, acao: Amizade, cx: &mut Context<Self>) {
        if self.social_dome.operando {
            return;
        }
        self.social_dome.operando = true;
        self.social_dome.erro = None;
        let servico = self.social_dome.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            let token = servico.token().await?;
            let base = api_publica();
            match acao {
                Amizade::Enviar(handle) => api::send_launcher_friend_request_by_handle(
                    base,
                    token,
                    api::PayloadSolicitarAmizadeHandleLauncherApi { handle },
                )
                .await
                .map(|_| ()),
                Amizade::Responder(id, decisao) => {
                    api::respond_launcher_friend_request(base, token, id, decisao.into()).await
                }
                Amizade::Cancelar(id) => api::cancel_launcher_friend_request(base, token, id).await,
                Amizade::Remover(id) => api::remove_launcher_friend(base, token, id).await,
            }
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.social_dome.operando = false;
                match resultado {
                    Ok(()) => tela.carregar_amigos(cx),
                    Err(erro) => tela.social_dome.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn abrir_conversa(
        &mut self,
        amigo: AmigoLauncherApi,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .social_dome
            .conversa
            .as_ref()
            .is_some_and(|conversa| conversa.amigo.friend_profile_id == amigo.friend_profile_id)
        {
            self.social_dome.conversa = None;
        } else {
            self.social_dome
                .mensagem
                .update(cx, |campo, cx| campo.set_value("", janela, cx));
            self.social_dome.conversa = Some(Conversa {
                amigo,
                mensagens: Vec::new(),
                enviando: false,
                erro: None,
            });
            self.carregar_conversa(cx);
        }
        cx.notify();
    }

    fn carregar_conversa(&mut self, cx: &mut Context<Self>) {
        let Some(conversa) = self.social_dome.conversa.as_ref() else {
            return;
        };
        let amigo = conversa.amigo.friend_profile_id.clone();
        let destino = amigo.clone();
        let servico = self.social_dome.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            api::get_launcher_chat_messages(
                api_publica(),
                servico.token().await?,
                destino,
                Some(80),
            )
            .await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                if let Some(conversa) = tela
                    .social_dome
                    .conversa
                    .as_mut()
                    .filter(|conversa| conversa.amigo.friend_profile_id == amigo)
                {
                    match resultado {
                        Ok(resposta) => {
                            for mensagem in resposta.mensagens {
                                acrescentar_mensagem(&mut conversa.mensagens, mensagem);
                            }
                        }
                        Err(erro) if conversa.mensagens.is_empty() => conversa.erro = Some(erro),
                        Err(_) => {}
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn enviar_mensagem(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(conversa) = &mut self.social_dome.conversa else {
            return;
        };
        let conteudo = self.social_dome.mensagem.read(cx).value().trim().to_owned();
        if conversa.enviando || conteudo.is_empty() {
            return;
        }

        conversa.enviando = true;
        conversa.erro = None;
        let amigo = conversa.amigo.friend_profile_id.clone();
        let payload = api::PayloadEnviarMensagemChatLauncherApi {
            para_perfil_id: amigo.clone(),
            conteudo: conteudo.clone(),
        };
        let servico = self.social_dome.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            api::send_launcher_chat_message(api_publica(), servico.token().await?, payload).await
        });
        cx.spawn_in(janela, async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = cx.update(|janela, cx| {
                tela.update(cx, |tela, cx| {
                    if let Some(conversa) = tela
                        .social_dome
                        .conversa
                        .as_mut()
                        .filter(|conversa| conversa.amigo.friend_profile_id == amigo)
                    {
                        conversa.enviando = false;
                        match resultado {
                            Ok(mensagem) => {
                                acrescentar_mensagem(&mut conversa.mensagens, mensagem);
                                if tela.social_dome.mensagem.read(cx).value().trim() == conteudo {
                                    tela.social_dome
                                        .mensagem
                                        .update(cx, |campo, cx| campo.set_value("", janela, cx));
                                }
                            }
                            Err(erro) => conversa.erro = Some(erro),
                        }
                        cx.notify();
                    }
                })
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn vincular_discord(&mut self, cx: &mut Context<Self>) {
        if self.social_dome.operando {
            return;
        }
        self.social_dome.operando = true;
        let servico = self.social_dome.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.conectar_discord().await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.social_dome.operando = false;
                match resultado {
                    Ok(perfil) => tela.receber_perfil_social(perfil, cx),
                    Err(erro) => tela.mostrar_erro(erro, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn painel_social(&self, pequeno: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let recolhido = !pequeno && self.social_recuado;
        let painel = div()
            .w(px(if recolhido { 72. } else { 340. }))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(0x101010))
            .border_l_1()
            .border_color(rgba(0xffffff14))
            .p(px(14.))
            .flex()
            .flex_col()
            .gap_3()
            .when(pequeno, |painel| {
                painel.absolute().right_0().top_0().bottom_0().occlude()
            });
        let abrir = botao_social("Abrir painel social", "chevronEsquerda").on_click(cx.listener(
            |tela, _, _, cx| {
                tela.social_recuado = false;
                cx.notify();
            },
        ));
        if recolhido {
            return painel
                .items_center()
                .child(
                    botao_social("Entrar no social", "pessoa").on_click(cx.listener(
                        |tela, _, _, cx| {
                            tela.social_recuado = false;
                            cx.notify();
                        },
                    )),
                )
                .child(div().flex_1())
                .child(abrir);
        }
        painel
            .child(self.identidade_social(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when(self.social_dome.perfil.is_some(), |painel| {
                        painel.size_full().child(
                            if let Some(conversa) = &self.social_dome.conversa {
                                self.chat(conversa, cx).into_any_element()
                            } else {
                                self.lista_amigos(cx).into_any_element()
                            },
                        )
                    }),
            )
            .children(self.social_dome.erro.clone().map(erro_social))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .border_t_1()
                    .border_color(rgba(0xffffff12))
                    .pt_3()
                    .child(
                        botao_social(
                            if pequeno {
                                "Fechar Social"
                            } else {
                                "Recolher painel social"
                            },
                            "chevronDireita",
                        )
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            if pequeno {
                                tela.social = false;
                            } else {
                                tela.social_recuado = true;
                            }
                            cx.notify();
                        })),
                    ),
            )
    }

    fn identidade_social(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cartao = painel().p_3().bg(rgb(0x151515));
        if let Some(perfil) = &self.social_dome.perfil {
            return cartao
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .size(px(42.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgb(0x202020))
                        .child(icone("pessoa", 23.)),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_ellipsis()
                                .child(perfil.nome_social.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgba(0xffffff7f))
                                .child(format!("@{}", perfil.handle)),
                        ),
                )
                .child(
                    acao("perfil-social", "Perfil", "pessoa")
                        .on_click(cx.listener(|tela, _, _, cx| tela.abrir_perfil(None, cx))),
                );
        }
        let carregando = self.social_dome.conectando || self.login_em_andamento();
        cartao
            .child(
                acao(
                    "login-social",
                    if carregando {
                        "Autenticando..."
                    } else {
                        "INICIAR LOGIN"
                    },
                    "login",
                )
                .w_full()
                .rounded(px(12.))
                .py_3()
                .bg(rgb(0xffffff))
                .text_color(rgb(0x101010))
                .on_click(cx.listener(|tela, _, _, cx| tela.iniciar_social(cx))),
            )
            .child(
                div()
                    .mt_2()
                    .text_xs()
                    .text_color(rgba(0xffffff8c))
                    .child("Entre com a Microsoft para ativar seu perfil e os recursos sociais."),
            )
    }

    fn lista_amigos(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let filtro = self
            .social_dome
            .filtro
            .read(cx)
            .value()
            .trim()
            .trim_start_matches('@')
            .to_lowercase();
        let amigos = self.social_dome.amigos.as_ref();
        let total = amigos.map_or(0, |amigos| amigos.amigos.len());
        let pode_adicionar = !filtro.is_empty() && !self.social_dome.operando;
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .child(format!("AMIGOS  {total}")),
                    )
                    .child(
                        acao("recarregar-amigos", "Atualizar", "recarregar")
                            .on_click(cx.listener(|tela, _, _, cx| tela.carregar_amigos(cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.social_dome.filtro)),
                    )
                    .when(pode_adicionar, |barra| {
                        barra.child(acao("adicionar-amigo", "Adicionar", "mais").on_click(
                            cx.listener({
                                let filtro = filtro.clone();
                                move |tela, _, _, cx| {
                                    tela.alterar_amizade(Amizade::Enviar(filtro.clone()), cx)
                                }
                            }),
                        ))
                    }),
            )
            .child(rolagem::suave(
                "lista-amigos",
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when(amigos.is_none() && self.social_dome.consultando, |lista| {
                        lista.child("Carregando...")
                    })
                    .when(
                        amigos.is_some() && total == 0 && filtro.is_empty(),
                        |lista| lista.child(div().text_xs().child("Nenhum amigo encontrado.")),
                    )
                    .children(amigos.into_iter().flat_map(|amigos| {
                        [true, false].map(|online| {
                            let itens: Vec<_> = amigos
                                .amigos
                                .iter()
                                .filter(|amigo| amigo.online == online)
                                .filter(|amigo| {
                                    filtro.is_empty()
                                        || amigo.nome.to_lowercase().contains(&filtro)
                                        || amigo.handle.as_ref().is_some_and(|handle| {
                                            handle.to_lowercase().contains(&filtro)
                                        })
                                })
                                .collect();
                            div().when(!itens.is_empty(), |bloco| {
                                bloco
                                    .child(
                                        div()
                                            .my_2()
                                            .font_weight(FontWeight::BOLD)
                                            .text_size(px(10.))
                                            .text_color(rgba(0xffffff8c))
                                            .child(format!(
                                                "{}  {}",
                                                if online { "ONLINE" } else { "OFFLINE" },
                                                itens.len()
                                            )),
                                    )
                                    .children(
                                        itens.into_iter().map(|amigo| self.linha_amigo(amigo, cx)),
                                    )
                            })
                        })
                    }))
                    .children(
                        amigos
                            .into_iter()
                            .flat_map(|amigos| amigos.pendentes_recebidas.iter())
                            .map(|pedido| {
                                let aceitar = pedido.id.clone();
                                let recusar = pedido.id.clone();
                                painel()
                                    .p_2()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(format!("{} enviou uma solicitação", pedido.de_nome))
                                    .child(
                                        div()
                                            .flex()
                                            .gap_2()
                                            .child(
                                                acao(
                                                    id("aceitar", &pedido.id),
                                                    "Aceitar",
                                                    "checagem",
                                                )
                                                .on_click(cx.listener(move |tela, _, _, cx| {
                                                    tela.alterar_amizade(
                                                        Amizade::Responder(
                                                            aceitar.clone(),
                                                            "aceitar",
                                                        ),
                                                        cx,
                                                    )
                                                })),
                                            )
                                            .child(
                                                acao(
                                                    id("recusar", &pedido.id),
                                                    "Recusar",
                                                    "fechar",
                                                )
                                                .on_click(cx.listener(move |tela, _, _, cx| {
                                                    tela.alterar_amizade(
                                                        Amizade::Responder(
                                                            recusar.clone(),
                                                            "recusar",
                                                        ),
                                                        cx,
                                                    )
                                                })),
                                            ),
                                    )
                            }),
                    )
                    .children(
                        amigos
                            .into_iter()
                            .flat_map(|amigos| amigos.pendentes_enviadas.iter())
                            .map(|pedido| {
                                let cancelar = pedido.id.clone();
                                painel()
                                    .p_2()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(pedido.para_nome.clone())
                                    .child(
                                        acao(id("cancelar", &pedido.id), "Cancelar", "fechar")
                                            .on_click(cx.listener(move |tela, _, _, cx| {
                                                tela.alterar_amizade(
                                                    Amizade::Cancelar(cancelar.clone()),
                                                    cx,
                                                )
                                            })),
                                    )
                            }),
                    ),
            ))
    }

    fn linha_amigo(&self, amigo: &AmigoLauncherApi, cx: &mut Context<Self>) -> impl IntoElement {
        let perfil = amigo.friend_profile_id.clone();
        let perfil_remover = perfil.clone();
        let conversa = amigo.clone();
        painel()
            .p_2()
            .flex()
            .items_center()
            .gap_2()
            .child(div().size(px(8.)).rounded_full().bg(rgb(if amigo.online {
                0x34d399
            } else {
                0x616161
            })))
            .child(
                div()
                    .id(id("perfil-amigo", &perfil))
                    .min_w_0()
                    .flex_1()
                    .text_xs()
                    .text_ellipsis()
                    .cursor_pointer()
                    .child(amigo.nome.clone())
                    .on_click(cx.listener(move |tela, _, _, cx| {
                        tela.abrir_perfil(Some(perfil.clone()), cx)
                    })),
            )
            .child(
                acao(id("chat-amigo", &amigo.friend_profile_id), "Chat", "email").on_click(
                    cx.listener(move |tela, _, janela, cx| {
                        tela.abrir_conversa(conversa.clone(), janela, cx)
                    }),
                ),
            )
            .child(
                acao(
                    id("remover-amigo", &amigo.friend_profile_id),
                    "Remover",
                    "lixeira",
                )
                .on_click(cx.listener(move |tela, _, _, cx| {
                    tela.alterar_amizade(Amizade::Remover(perfil_remover.clone()), cx)
                })),
            )
    }

    fn chat(&self, conversa: &Conversa, cx: &mut Context<Self>) -> impl IntoElement {
        let perfil_id = self
            .social_dome
            .perfil
            .as_ref()
            .map(|perfil| perfil.perfil_id.as_str());
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child(conversa.amigo.nome.clone()),
                    )
                    .child(
                        acao("fechar-chat", "Fechar", "fechar").on_click(cx.listener(
                            |tela, _, _, cx| {
                                tela.social_dome.conversa = None;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(rolagem::suave(
                "mensagens-chat",
                div().flex_1().min_h_0().flex().flex_col().gap_2().children(
                    conversa.mensagens.iter().map(|mensagem| {
                        let propria = perfil_id == Some(mensagem.de_perfil_id.as_str());
                        div()
                            .flex()
                            .when(propria, |linha| linha.justify_end())
                            .child(
                                painel()
                                    .max_w(px(245.))
                                    .p_2()
                                    .text_xs()
                                    .when(propria, |cartao| cartao.bg(rgb(0x143227)))
                                    .child(mensagem.conteudo.clone()),
                            )
                    }),
                ),
            ))
            .children(conversa.erro.clone().map(erro_social))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.social_dome.mensagem)),
                    )
                    .child(
                        acao(
                            "enviar-chat",
                            if conversa.enviando {
                                "Enviando…"
                            } else {
                                "Enviar"
                            },
                            "setaDireita",
                        )
                        .on_click(
                            cx.listener(|tela, _, janela, cx| tela.enviar_mensagem(janela, cx)),
                        ),
                    ),
            )
    }
}

fn id(acao: &str, destino: &str) -> SharedString {
    format!("{acao}-{destino}").into()
}

fn erro_social(erro: String) -> Div {
    div().text_xs().text_color(rgb(0xfca5a5)).child(erro)
}

fn acrescentar_mensagem(
    mensagens: &mut Vec<MensagemChatLauncherApi>,
    mensagem: MensagemChatLauncherApi,
) {
    if mensagens
        .iter()
        .all(|existente| existente.id != mensagem.id)
    {
        mensagens.push(mensagem);
        mensagens.sort_by(|a, b| a.criado_em.cmp(&b.criado_em));
    }
}
