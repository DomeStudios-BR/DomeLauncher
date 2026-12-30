use std::{path::PathBuf, time::Duration};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, Context, Div, FontWeight, ImageSource, InteractiveElement,
    IntoElement, MouseButton, ObjectFit, ParentElement, Resource, SharedString,
    StatefulInteractiveElement, Styled, StyledImage,
};

use crate::{
    auth, auth_sisu,
    janela_oauth::{self, Provedor},
    launcher::{pasta_dados_launcher, LauncherState},
};

use super::{
    componentes::{acao, botao, icone, painel, texto_minecraft},
    Launcher, Pagina,
};

#[derive(Default)]
pub(super) struct Login {
    modal: bool,
    geracao: u64,
    requisicao: Option<tokio::task::AbortHandle>,
    concluido: bool,
    erro: Option<String>,
    menu_contas: bool,
}

impl Login {
    pub fn modal_aberto(&self) -> bool {
        self.modal
    }
}

fn marcador() -> PathBuf {
    pasta_dados_launcher().join("onboarding-gpui")
}

pub(super) fn exibir_onboarding(tem_dados: bool) -> bool {
    match std::fs::read_to_string(marcador()).as_deref() {
        Ok("1") => false,
        Ok("forcado") => true,
        _ if tem_dados => {
            let _ = std::fs::write(marcador(), "1");
            false
        }
        _ => true,
    }
}

impl Launcher {
    pub(super) fn login_em_andamento(&self) -> bool {
        self.login.requisicao.is_some()
    }

    pub(super) fn abrir_login(&mut self, cx: &mut Context<Self>) {
        if self.contas_sendo_removidas() {
            return;
        }
        self.login.modal = true;
        self.login.menu_contas = false;
        cx.notify();
    }

    pub(super) fn fechar_login(&mut self, cx: &mut Context<Self>) {
        if let Some(requisicao) = self.login.requisicao.take() {
            requisicao.abort();
            self.login.geracao += 1;
        }
        self.login.modal = false;
        self.login.erro = None;
        self.login.concluido = false;
        cx.notify();
    }

    pub(super) fn iniciar_login(&mut self, cx: &mut Context<Self>) {
        if self.contas_sendo_removidas() {
            return;
        }
        let Some(estado) = self.estado.clone() else {
            return;
        };
        if self.login.requisicao.is_some() {
            return;
        }

        self.login.geracao += 1;
        let geracao = self.login.geracao;
        self.login.erro = None;
        self.login.concluido = false;
        let requisicao = self.runtime.spawn(async move {
            auth_sisu::login_microsoft_sisu(&estado, |url, retorno| {
                janela_oauth::autenticar(Provedor::Microsoft, url, retorno)
            })
            .await
        });
        self.login.requisicao = Some(requisicao.abort_handle());
        cx.spawn(async move |tela, cx| {
            let resultado = requisicao
                .await
                .map_err(|_| "O login foi cancelado.".to_owned())
                .and_then(|resultado| resultado);
            let confirmou = tela
                .update(cx, |tela, cx| {
                    if tela.login.geracao != geracao {
                        return false;
                    }
                    tela.login.requisicao = None;
                    match resultado {
                        Ok(conta) => {
                            tela.conta = Some(conta.name.clone());
                            tela.atualizar_skins(false, cx);
                            tela.login.concluido = true;
                            tela.autenticar_social(conta, cx);
                        }
                        Err(erro) => tela.login.erro = Some(erro),
                    }
                    cx.notify();
                    tela.login.concluido
                })
                .unwrap_or(false);
            if confirmou {
                cx.background_executor()
                    .timer(Duration::from_millis(1500))
                    .await;
                let _ = tela.update(cx, |tela, cx| {
                    if tela.login.geracao == geracao && tela.login.concluido {
                        tela.fechar_login(cx);
                    }
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn concluir_onboarding(&mut self, cx: &mut Context<Self>) -> bool {
        if let Err(erro) = std::fs::write(marcador(), "1") {
            self.login.erro = Some(format!(
                "Não foi possível guardar o estado da tela inicial. {erro}"
            ));
            cx.notify();
            return false;
        }
        self.onboarding = false;
        cx.notify();
        true
    }

    pub(super) fn reexibir_onboarding(&mut self, cx: &mut Context<Self>) {
        if let Err(erro) = std::fs::write(marcador(), "forcado") {
            self.mostrar_erro(
                format!("Não foi possível reexibir a tela inicial. {erro}"),
                cx,
            );
            return;
        }
        self.onboarding = true;
        cx.notify();
    }

    pub(super) fn modal_login(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let carregando = self.login.requisicao.is_some();
        let acento = self.acento();
        let (titulo, descricao, simbolo) = if carregando {
            (
                "Autenticando...",
                "Complete o login na janela que se abriu.",
                "carregando",
            )
        } else if self.login.concluido {
            ("Login Realizado!", "Preparando o launcher...", "checagem")
        } else {
            (
                "Entrar com Microsoft",
                "Use sua conta Microsoft oficial para acessar os servidores e suas skins.",
                "email",
            )
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .child(
                div()
                    .id("fundo-login")
                    .absolute()
                    .inset_0()
                    .bg(rgba(0x00000099))
                    .on_click(cx.listener(|tela, _, _, cx| tela.fechar_login(cx))),
            )
            .child(
                painel()
                    .relative()
                    .occlude()
                    .w_full()
                    .max_w(px(448.))
                    .p_8()
                    .rounded(px(16.))
                    .bg(rgb(0x121214))
                    .flex()
                    .flex_col()
                    .items_center()
                    .text_center()
                    .gap_6()
                    .child(
                        div()
                            .id("fechar-login")
                            .absolute()
                            .right_6()
                            .top_6()
                            .cursor_pointer()
                            .text_color(rgba(0xffffff55))
                            .hover(|estilo| estilo.text_color(rgb(0xffffff)))
                            .child(icone("fechar", 24.))
                            .on_click(cx.listener(|tela, _, _, cx| tela.fechar_login(cx))),
                    )
                    .child(
                        painel()
                            .size(px(64.))
                            .rounded(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(self.acento().claro())
                            .child(icone(simbolo, 32.)),
                    )
                    .child(
                        div()
                            .child(
                                div()
                                    .mb_2()
                                    .text_2xl()
                                    .font_weight(FontWeight::BOLD)
                                    .child(titulo),
                            )
                            .child(
                                div()
                                    .max_w(px(336.))
                                    .text_sm()
                                    .text_color(rgba(0xffffff99))
                                    .child(descricao),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .pt_2()
                            .when(!carregando && !self.login.concluido, |corpo| {
                                corpo.child(
                                    div()
                                        .id("iniciar-login")
                                        .w_full()
                                        .cursor_pointer()
                                        .rounded(px(12.))
                                        .py_4()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap_3()
                                        .font_weight(FontWeight::BLACK)
                                        .bg(rgb(0xffffff))
                                        .text_color(rgb(0x0a0a0b))
                                        .hover(move |estilo| estilo.bg(acento.claro()))
                                        .child(logo_microsoft())
                                        .child("INICIAR LOGIN")
                                        .on_click(
                                            cx.listener(|tela, _, _, cx| tela.iniciar_login(cx)),
                                        ),
                                )
                            })
                            .children(
                                self.login
                                    .erro
                                    .as_ref()
                                    .map(|erro| mensagem_erro(erro.clone())),
                            )
                            .child(rodape("Autenticação Segura")),
                    )
                    .map(|painel| {
                        crate::interface::animacoes::painel(
                            "abrir-login",
                            painel,
                            px(448.),
                            0.05,
                            0.,
                        )
                    }),
            )
    }

    pub(super) fn painel_onboarding(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let carregando = self.login.requisicao.is_some();
        let titulo = self.conta.as_ref().map_or_else(
            || "Seu Minecraft começa aqui".to_owned(),
            |nome| format!("Tudo pronto, {nome}"),
        );
        div().absolute().inset_0().occlude().bg(rgb(0x090909)).p_6().flex().items_center().justify_center()
            .child(painel().w_full().max_w(px(672.)).p_8().bg(rgb(0x111111)).flex().justify_center()
                .child(div().flex().flex_col().items_center().text_center().w_full().max_w(px(512.))
                    .child(img(ImageSource::Resource(Resource::Embedded("dome.png".into())))
                        .size(px(80.)).mb_5().object_fit(ObjectFit::Contain))
                    .child(div().mb_2().text_size(px(10.)).text_color(self.acento().texto()).font_weight(FontWeight::BLACK)
                        .child("DOME LAUNCHER"))
                    .child(texto_minecraft(titulo, 30.))
                    .child(div().mt_3().max_w(px(448.)).text_sm().line_height(px(24.)).text_color(rgba(0xffffffcc))
                        .child(if self.conta.is_some() {
                            "Sua conta Microsoft já criou seu perfil Dome e ativou os recursos sociais."
                        } else {
                            "Uma única entrada conecta o Minecraft, cria seu perfil Dome e libera a experiência social."
                        }))
                    .child(div().mt_8().w_full().flex().flex_col().gap_3()
                        .map(|botoes| {
                            if self.conta.is_none() {
                                botoes.child(acao("onboarding-login", if carregando { "Autenticando..." } else { "Entrar com Microsoft" }, "login")
                                    .py_4().bg(self.acento().claro()).text_color(rgb(0x07120a))
                                    .on_click(cx.listener(|tela, _, _, cx| tela.iniciar_login(cx))))
                                    .child(acao("onboarding-visitante", "Explorar antes de entrar", "globo")
                                        .on_click(cx.listener(|tela, _, _, cx| { tela.concluir_onboarding(cx); })))
                            } else {
                                botoes.child(div().flex().gap_3()
                                    .child(acao("onboarding-criar", "Criar primeira instância", "mais").flex_1().py_4()
                                        .bg(self.acento().claro()).text_color(rgb(0x07120a))
                                        .on_click(cx.listener(|tela, _, janela, cx| {
                                            if tela.concluir_onboarding(cx) { tela.abrir_criacao(janela, cx); }
                                        })))
                                    .child(acao("onboarding-importar", "Importar existente", "download").flex_1().py_4()
                                        .on_click(cx.listener(|tela, _, _, cx| {
                                            if tela.concluir_onboarding(cx) { tela.importar(cx); }
                                        }))))
                                    .child(acao("onboarding-concluir", "Ir para o launcher", "checagem").bg(rgb(0x111111))
                                        .on_click(cx.listener(|tela, _, _, cx| { tela.concluir_onboarding(cx); })))
                            }
                        }))
                    .children(self.login.erro.as_ref().map(|erro| mensagem_erro(erro.clone())))
                    .child(rodape("Credenciais protegidas neste dispositivo"))))
    }

    pub(super) fn botao_conta(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tem_conta = self.conta.is_some();
        let contas = self
            .estado
            .as_ref()
            .map(auth::list_minecraft_accounts)
            .unwrap_or_default();
        let botao = botao(
            if tem_conta {
                "Abrir perfil da comunidade"
            } else {
                "Entrar com Microsoft"
            },
            "pessoa",
            matches!(self.pagina, Pagina::Perfil(_)),
            self.acento(),
        )
        .on_click(cx.listener(move |tela, _, _, cx| {
            tela.login.menu_contas = false;
            if tem_conta {
                tela.abrir_perfil(None, cx);
            } else {
                tela.abrir_login(cx);
            }
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|tela, _, _, cx| {
                tela.login.menu_contas = !tela.login.menu_contas;
                cx.notify();
            }),
        );
        div()
            .relative()
            .child(botao)
            .when(self.login.menu_contas, |elemento| {
                elemento.child(
                    painel()
                        .absolute()
                        .left(px(52.))
                        .bottom_0()
                        .w(px(288.))
                        .rounded(px(16.))
                        .bg(rgb(0x101010))
                        .p_2()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child("Contas Minecraft")
                                .child(
                                    acao("adicionar-conta", "Adicionar", "mais").on_click(
                                        cx.listener(|tela, _, _, cx| tela.abrir_login(cx)),
                                    ),
                                ),
                        )
                        .children(contas.into_iter().map(|conta| {
                            let uuid = conta.uuid.clone();
                            let id = SharedString::from(format!("conta-{}", conta.uuid));
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .p_2()
                                .bg(rgb(0x161616))
                                .child(div().min_w_0().flex_1().text_ellipsis().child(conta.name))
                                .child(acao(id, "Usar conta", "checagem").on_click(cx.listener(
                                    move |tela, _, _, cx| {
                                        let uuid = uuid.clone();
                                        tela.operar_conta(
                                            move |estado| {
                                                auth::switch_minecraft_account(estado, uuid)
                                                    .map(|_| ())
                                            },
                                            cx,
                                        );
                                    },
                                )))
                        }))
                        .when(tem_conta, |menu| {
                            menu.child(acao("sair-microsoft", "Sair", "login").on_click(
                                cx.listener(|tela, _, _, cx| tela.operar_conta(auth::logout, cx)),
                            ))
                        }),
                )
            })
    }

    fn operar_conta(
        &mut self,
        operar: impl FnOnce(&LauncherState) -> Result<(), String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        if self.login.requisicao.is_some() {
            return;
        }
        self.login.menu_contas = false;
        let tarefa = self.runtime.spawn_blocking(move || {
            operar(&estado)?;
            Ok::<_, String>(auth::check_auth_status(&estado).map(|conta| conta.name))
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                match resultado {
                    Ok(conta) => {
                        tela.conta = conta;
                        tela.atualizar_skins(false, cx);
                    }
                    Err(erro) => tela.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

fn mensagem_erro(erro: String) -> Div {
    div()
        .p_3()
        .rounded(px(8.))
        .border_1()
        .border_color(rgba(0xef444433))
        .bg(rgba(0xef44441a))
        .text_xs()
        .text_color(rgb(0xfca5a5))
        .child(erro)
}

fn rodape(rotulo: &'static str) -> Div {
    div()
        .pt_4()
        .flex()
        .gap_2()
        .items_center()
        .justify_center()
        .font_weight(FontWeight::BOLD)
        .text_size(px(10.))
        .text_color(rgba(0xffffff66))
        .child(icone("escudo", 12.))
        .child(rotulo)
}

fn logo_microsoft() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(1.))
        .children([[0xf25022, 0x7fba00], [0x00a4ef, 0xffb900]].map(|cores| {
            div()
                .flex()
                .gap(px(1.))
                .children(cores.map(|cor| div().size(px(9.)).bg(rgb(cor))))
        }))
}
