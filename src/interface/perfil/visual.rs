use super::*;
use gpui::{linear_color_stop, linear_gradient, relative, Stateful};

pub(super) fn pixel(texto: &'static str, tamanho: f32) -> Div {
    div()
        .font_family("Minecraft Seven")
        .text_size(px(tamanho))
        .line_height(px(tamanho * 1.5))
        .child(texto)
}

pub(super) fn sombras() -> Div {
    let gradiente = |angulo, cor| {
        linear_gradient(
            angulo,
            linear_color_stop(rgba(cor), 0.),
            linear_color_stop(rgba(0), 1.),
        )
    };
    div()
        .absolute()
        .inset_0()
        .child(
            div()
                .absolute()
                .bottom_0()
                .w_full()
                .h(relative(0.45))
                .bg(gradiente(0., 0x0b0b0bff)),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .w_full()
                .h(relative(0.55))
                .bg(gradiente(180., 0x00000033)),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .h_full()
                .w(relative(0.28))
                .bg(gradiente(90., 0x050505e6)),
        )
        .child(
            div()
                .absolute()
                .right_0()
                .h_full()
                .w(relative(0.28))
                .bg(gradiente(270., 0x05050573)),
        )
}

pub(super) fn carregando() -> Div {
    let bloco = || {
        div().bg(linear_gradient(
            90.,
            linear_color_stop(rgb(0x111111), 0.2),
            linear_color_stop(rgb(0x1c1c1c), 0.7),
        ))
    };
    div()
        .w_full()
        .bg(rgb(0x080808))
        .child(bloco().h(px(310.)))
        .child(
            div()
                .relative()
                .mx(px(30.))
                .mt(px(-54.))
                .mb(px(28.))
                .flex()
                .items_center()
                .gap(px(24.))
                .child(
                    bloco()
                        .size(px(132.))
                        .border(px(6.))
                        .border_color(rgb(0x080808)),
                )
                .child(
                    div()
                        .w(px(440.))
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(bloco().w(relative(0.55)).h(px(28.)))
                        .child(bloco().h(px(14.)))
                        .child(bloco().w(relative(0.72)).h(px(14.))),
                ),
        )
        .child(bloco().h(px(58.)))
        .children((0..2).map(|_| bloco().mx(px(30.)).mt(px(28.)).h(px(190.))))
}

pub(super) fn botao(id: &'static str, rotulo: &'static str) -> Stateful<Div> {
    base_botao(id, rotulo).hover(|s| {
        s.bg(rgb(0x222222))
            .border_color(rgb(0x454545))
            .text_color(rgb(0xffffff))
    })
}
fn base_botao(id: &'static str, rotulo: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .h(px(38.))
        .px(px(16.))
        .border_1()
        .border_color(rgb(0x303030))
        .bg(rgb(0x181818))
        .text_color(rgb(0xc0c0bc))
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .cursor_pointer()
        .focusable()
        .tab_stop(true)
        .when(id == "editar-perfil", |b| {
            b.child(super::super::componentes::icone("lapis", 15.))
        })
        .child(rotulo)
}
pub(super) fn cartao() -> Div {
    div()
        .border_1()
        .border_color(rgb(0x282828))
        .bg(rgb(0x101010))
        .flex()
        .flex_col()
        .gap(px(18.))
        .p(px(22.))
}
pub(super) fn titulo(rotulo: &'static str, nome: &'static str) -> Div {
    div()
        .child(pixel(rotulo, 10.).text_color(rgb(0x70706e)))
        .child(
            div()
                .mt(px(2.))
                .text_size(px(17.))
                .line_height(px(25.5))
                .font_weight(FontWeight::BOLD)
                .child(nome),
        )
}
pub(super) fn vazio(nome: &'static str, descricao: &'static str) -> Div {
    div()
        .min_h(px(110.))
        .p(px(24.))
        .border_1()
        .border_color(rgb(0x303030))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .text_center()
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::BOLD)
                .child(nome),
        )
        .when(!descricao.is_empty(), |d| {
            d.child(div().text_color(rgb(0x70706e)).child(descricao))
        })
}
pub(super) fn foto(url: Option<&str>, nome: &str) -> Div {
    let area = div()
        .size(px(34.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(0x191919))
        .border_1()
        .border_color(rgb(0x303030));
    if let Some(imagem) = url.and_then(imagem_publica) {
        area.child(imagem.size_full().object_fit(ObjectFit::Contain))
    } else {
        area.child(nome.chars().take(1).collect::<String>())
    }
}
impl Launcher {
    pub(super) fn primario_perfil(&self, id: &'static str, nome: &'static str) -> Stateful<Div> {
        let acento = self.acento();
        let mut fundo = acento.normal();
        if fundo == rgb(0x10b981) {
            fundo = rgb(0x047857)
        } else {
            fundo.r *= 0.65;
            fundo.g *= 0.65;
            fundo.b *= 0.65;
        }
        base_botao(id, nome)
            .bg(fundo)
            .border_color(acento.claro())
            .text_color(rgb(0xffffff))
            .hover(move |s| s.bg(acento.normal()).border_color(acento.claro()))
    }
    pub(super) fn amizade_perfil(
        &self,
        dados: &PerfilSocialLauncherApi,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        use super::super::social::Amizade;
        let lista = self.social_dome.amigos.as_ref();
        if let Some(amigo) = lista
            .and_then(|l| {
                l.amigos
                    .iter()
                    .find(|a| a.friend_profile_id == dados.perfil_id)
            })
            .cloned()
        {
            return self
                .primario_perfil("mensagem-perfil", "Mandar mensagem")
                .on_click(cx.listener(move |t, _, j, cx| {
                    t.social = true;
                    t.abrir_conversa(amigo.clone(), j, cx);
                    cx.notify()
                }));
        }
        if self.social_dome.perfil_no_canal.is_none() {
            return botao("conectar-social-perfil", "Conectar conta")
                .on_click(cx.listener(|t, _, _, cx| t.iniciar_social(cx)));
        }
        let Some(lista) = lista else {
            if self.social_dome.consultando {
                return botao("carregando-amigos-perfil", "Carregando...").cursor_default();
            }
            return botao("recarregar-amigos-perfil", "Recarregar amigos")
                .on_click(cx.listener(|t, _, _, cx| t.carregar_amigos(cx)));
        };
        let Some(acao) = Amizade::para_perfil(lista, &dados.perfil_id, &dados.handle) else {
            return botao("pendente-perfil", "Solicitação enviada")
                .opacity(0.75)
                .cursor_default();
        };
        if self.social_dome.operacao_social_em_andamento() || self.social_dome.consultando {
            return botao("aguarde-perfil", "Aguarde...")
                .cursor_default()
                .opacity(0.75);
        }
        let texto = if matches!(acao, Amizade::Responder(..)) {
            "Aceitar pedido"
        } else {
            "Adicionar amigo"
        };
        self.primario_perfil("adicionar-perfil", texto)
            .on_click(cx.listener(move |t, _, _, cx| t.amizade_pelo_perfil(acao.clone(), cx)))
    }
    pub(super) fn lateral_perfil(
        &self,
        dados: &PerfilSocialLauncherApi,
        largura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> Div {
        let amigos = if self.pagina == Pagina::Perfil(None) {
            self.social_dome
                .amigos
                .as_ref()
                .map_or(&dados.amigos, |l| &l.amigos)
        } else {
            &dados.amigos
        };
        let cabecalho = |nome| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(13.))
                .font_weight(FontWeight::BOLD)
                .child(nome)
        };
        div()
            .w(largura)
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(22.))
            .child(
                cartao()
                    .p(px(18.))
                    .gap(px(15.))
                    .child(
                        cabecalho("Amigos").justify_between().child(
                            div()
                                .text_size(px(11.))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(rgb(0x676765))
                                .child(amigos.len().to_string()),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .when(amigos.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_color(rgb(0x777777))
                                        .text_size(px(11.))
                                        .child("Nenhum amigo para mostrar."),
                                )
                            })
                            .children(amigos.iter().take(8).enumerate().map(|(i, a)| {
                                let id = a.friend_profile_id.clone();
                                let jogo = a
                                    .atividade_atual
                                    .as_ref()
                                    .filter(|j| j.tipo != "launcher")
                                    .and_then(|j| {
                                        j.modpack_nome.clone().or_else(|| j.instancia_nome.clone())
                                    });
                                let acento = self.acento();
                                div()
                                    .id(("amigo-perfil", i))
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .cursor_pointer()
                                    .hover(move |s| s.text_color(acento.texto()))
                                    .on_click(cx.listener(move |t, _, _, cx| {
                                        let proprio = t
                                            .social_dome
                                            .perfil
                                            .as_ref()
                                            .is_some_and(|p| p.perfil_id == id);
                                        t.abrir_perfil((!proprio).then(|| id.clone()), cx)
                                    }))
                                    .child(foto(a.avatar_url.as_deref(), &a.nome))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.))
                                                    .child(
                                                        div()
                                                            .truncate()
                                                            .font_weight(FontWeight::BOLD)
                                                            .child(a.nome.clone()),
                                                    )
                                                    .when(
                                                        a.online
                                                            && a.status.as_deref()
                                                                != Some("ausente"),
                                                        |d| {
                                                            d.child(
                                                                div()
                                                                    .size(px(7.))
                                                                    .rounded_full()
                                                                    .bg(rgb(0x61d48e)),
                                                            )
                                                        },
                                                    )
                                                    .children(
                                                        a.emblema_destaque
                                                            .as_ref()
                                                            .and_then(|e| {
                                                                imagem_publica(&e.imagem_url)
                                                            })
                                                            .map(|i| i.size(px(16.))),
                                                    ),
                                            )
                                            .children(jogo.map(|j| {
                                                div()
                                                    .truncate()
                                                    .text_color(acento.texto())
                                                    .text_size(px(10.))
                                                    .child(j)
                                            })),
                                    )
                            })),
                    ),
            )
            .child(
                cartao().p(px(18.)).child(
                    cabecalho("Grupos").child(
                        div()
                            .text_size(px(10.))
                            .line_height(px(12.))
                            .text_color(rgb(0x70706e))
                            .bg(rgb(0x1d1d1d))
                            .border_1()
                            .border_color(rgb(0x303030))
                            .rounded(px(2.))
                            .px(px(6.))
                            .py(px(2.))
                            .child("EM BREVE"),
                    ),
                ),
            )
    }
}
