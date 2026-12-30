use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, ClipboardItem, Context, Div, FontWeight, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, PromptLevel, StatefulInteractiveElement, Styled,
    StyledImage, Window,
};
use gpui_component::menu::{ContextMenuExt, PopupMenuItem};

use super::super::componentes::icone;
use super::{
    contagem_nao_lidas, id, indicador_status, AmigoLauncherApi, Amizade, Launcher, Status,
};

impl Launcher {
    pub(super) fn linha_amigo(
        &self,
        amigo: &AmigoLauncherApi,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let perfil = amigo.friend_profile_id.clone();
        let conversa = amigo.clone();
        let total = self
            .social_dome
            .nao_lidas
            .get(&perfil)
            .copied()
            .unwrap_or(0);
        let selecionado = self
            .social_dome
            .conversa
            .as_ref()
            .is_some_and(|conversa| conversa.amigo.friend_profile_id == perfil);
        let estado = status_amigo(amigo);
        let jogando = amigo
            .atividade_atual
            .as_ref()
            .filter(|atividade| estado != Status::Invisivel && atividade.tipo != "launcher");
        let texto = match estado {
            Status::Invisivel => {
                format!("Visto {}", tempo_relativo(amigo.ultimo_seen_em.as_deref()))
            }
            _ => status_e_handle(amigo),
        };
        let tela = cx.weak_entity();
        let menu_amigo = amigo.clone();

        div().id(id("linha-amigo", &perfil)).child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .border_1()
                .border_color(rgba(0xffffff12))
                .bg(rgba(0xffffff05))
                .when(selecionado, |linha| {
                    linha.border_color(rgba(0x34d39940)).bg(rgba(0x34d3990d))
                })
                .child(
                    div()
                        .id(id("perfil-amigo", &perfil))
                        .ml_2p5()
                        .cursor_pointer()
                        .focusable()
                        .tab_stop(true)
                        .child(avatar_amigo(
                            amigo,
                            if jogando.is_some() { 28. } else { 32. },
                        ))
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            tela.abrir_perfil(Some(perfil.clone()), cx);
                        })),
                )
                .child(
                    div()
                        .id(id("chat-amigo", &amigo.friend_profile_id))
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .py_2()
                        .pr_2p5()
                        .cursor_pointer()
                        .focusable()
                        .tab_stop(true)
                        .hover(|botao| botao.bg(rgba(0xffffff07)))
                        .children(jogando.map(|atividade| imagem_atividade(atividade, 40.)))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .flex()
                                        .gap_1()
                                        .items_center()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgba(0xffffffd9))
                                        .child(div().truncate().child(super::nomes::nome_social(
                                            &amigo.nome,
                                            cx,
                                            FontWeight::SEMIBOLD,
                                            rgba(0xffffffd9),
                                        )))
                                        .children(amigo.emblema_destaque.as_ref().and_then(
                                            |emblema| imagem_social(Some(&emblema.imagem_url), 16.),
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.))
                                        .line_height(px(13.))
                                        .truncate()
                                        .text_color(rgb(estado.cor()))
                                        .child(texto),
                                )
                                .children(jogando.map(|atividade| {
                                    div()
                                        .text_size(px(10.))
                                        .truncate()
                                        .text_color(rgba(0x6ee7b7cc))
                                        .child(nome_atividade(atividade).to_owned())
                                })),
                        )
                        .children((total != 0).then(|| contagem_nao_lidas(total)))
                        .on_click(cx.listener(move |tela, _, janela, cx| {
                            tela.abrir_conversa(conversa.clone(), janela, cx);
                        })),
                )
                .context_menu(move |menu, _, _| {
                    let conversar = menu_amigo.clone();
                    let perfil = menu_amigo.friend_profile_id.clone();
                    let remover = menu_amigo.clone();
                    let handle = menu_amigo.handle.clone();
                    let abrir_chat = tela.clone();
                    let abrir_perfil = tela.clone();
                    let remover_amizade = tela.clone();
                    menu.item(PopupMenuItem::label(menu_amigo.nome.clone()))
                        .item(
                            PopupMenuItem::new("Conversar").on_click(move |_, janela, cx| {
                                let _ = abrir_chat.update(cx, |tela, cx| {
                                    tela.abrir_conversa(conversar.clone(), janela, cx);
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::new("Abrir perfil").on_click(move |_, _, cx| {
                                let _ = abrir_perfil.update(cx, |tela, cx| {
                                    tela.abrir_perfil(Some(perfil.clone()), cx);
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::new("Copiar @handle")
                                .disabled(handle.is_none())
                                .on_click(move |_, _, cx| {
                                    if let Some(handle) = &handle {
                                        cx.write_to_clipboard(ClipboardItem::new_string(format!(
                                            "@{handle}"
                                        )));
                                    }
                                }),
                        )
                        .item(PopupMenuItem::separator())
                        .item(PopupMenuItem::new("Remover amizade").on_click(
                            move |_, janela, cx| {
                                let _ = remover_amizade.update(cx, |tela, cx| {
                                    tela.confirmar_remocao_amigo(remover.clone(), janela, cx);
                                });
                            },
                        ))
                }),
        )
    }

    pub(super) fn confirmar_remocao_amigo(
        &mut self,
        amigo: AmigoLauncherApi,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let resposta = janela.prompt(
            PromptLevel::Warning,
            &format!("Remover {} da sua lista de amigos?", amigo.nome),
            None,
            &["Cancelar", "Remover amizade"],
            cx,
        );
        let geracao = self.social_dome.geracao;
        cx.spawn(async move |tela, cx| {
            if resposta.await == Ok(1) {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.social_dome.geracao == geracao {
                        tela.alterar_amizade(Amizade::Remover(amigo.friend_profile_id), cx);
                    }
                });
            }
        })
        .detach();
    }
}

pub(super) fn avatar_amigo(amigo: &AmigoLauncherApi, lado: f32) -> Div {
    let imagem = imagem_social(amigo.avatar_url.as_deref(), lado);
    div()
        .relative()
        .size(px(lado))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(9.))
        .font_weight(FontWeight::BLACK)
        .text_color(rgba(0xffffff8c))
        .when(imagem.is_none(), |d| d.child(iniciais(&amigo.nome)))
        .children(imagem)
        .child(
            div()
                .absolute()
                .right(px(-4.))
                .bottom(px(-4.))
                .size(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(rgb(0x151515))
                .child(indicador_status(status_amigo(amigo))),
        )
}

pub(in crate::interface) fn imagem_social(fonte: Option<&str>, lado: f32) -> Option<gpui::Img> {
    let url = url::Url::parse(fonte?).ok()?;
    if url.scheme() != "https" {
        return None;
    }
    Some(
        img(super::miniaturas::fonte(url.to_string()))
            .size(px(lado))
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain),
    )
}

pub(super) fn imagem_atividade(
    atividade: &super::api::AtividadeSocialLauncherApi,
    lado: f32,
) -> Div {
    let imagem = imagem_social(atividade.icone_url.as_deref(), lado);
    div()
        .size(px(lado))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgba(0xffffff55))
        .when(imagem.is_none(), |d| d.child(icone("gamepad", lado * 0.6)))
        .children(imagem)
}

pub(super) fn nome_atividade(atividade: &super::api::AtividadeSocialLauncherApi) -> &str {
    atividade
        .modpack_nome
        .as_deref()
        .or(atividade.instancia_nome.as_deref())
        .unwrap_or("Minecraft")
}

pub(super) fn status_e_handle(amigo: &AmigoLauncherApi) -> String {
    let status = match status_amigo(amigo) {
        Status::Disponivel => "Online",
        Status::Ausente => "Ausente",
        Status::Invisivel => "Offline",
    };
    match &amigo.handle {
        Some(handle) => format!("{status} · @{handle}"),
        None => status.into(),
    }
}

pub(super) fn status_amigo(amigo: &AmigoLauncherApi) -> Status {
    match amigo.status.as_deref() {
        Some("online") => Status::Disponivel,
        Some("ausente") => Status::Ausente,
        Some("offline") => Status::Invisivel,
        _ if amigo.online => Status::Disponivel,
        _ => Status::Invisivel,
    }
}

pub(super) fn tempo_relativo(data: Option<&str>) -> String {
    let minutos = data
        .and_then(|data| chrono::DateTime::parse_from_rfc3339(data).ok())
        .map_or(0, |data| {
            chrono::Utc::now().signed_duration_since(data).num_minutes()
        });
    match minutos {
        ..=0 => "agora".into(),
        1..=59 => format!("há {minutos} min"),
        60..=1439 => format!("há {}h", minutos / 60),
        1440..=2879 => "há 1 dia".into(),
        _ => format!("há {} dias", minutos / 1440),
    }
}

pub(super) fn iniciais(nome: &str) -> String {
    nome.split_whitespace()
        .filter_map(|parte| parte.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}
