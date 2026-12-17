use super::*;
use gpui::{AppContext, Div, FontWeight, MouseButton, Pixels, SharedString};

fn detalhe(texto: String) -> Div {
    div()
        .font_family("Minecraft Seven")
        .text_size(px(12.))
        .text_color(rgba(0xffffffa6))
        .text_ellipsis()
        .child(texto)
}

fn etiqueta(texto: &'static str, figura: &'static str, cor: u32) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .flex_shrink_0()
        .text_size(px(11.))
        .text_color(rgba(cor))
        .child(icone(figura, 9.))
        .child(texto)
}

impl Launcher {
    pub(in crate::interface::inicio) fn secao_recentes(
        &self,
        largura: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let cartoes: Vec<_> = self
            .recentes
            .visiveis()
            .filter_map(|c| {
                self.instancias
                    .iter()
                    .find(|i| i.id == c.id)
                    .map(|i| (c, i))
            })
            .collect();
        if cartoes.is_empty() {
            return None;
        }
        let colunas = if largura >= px(1280.) { 2 } else { 1 };
        let mut secao = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(titulo_secao("VOLTE A JOGAR"));
        for linha in cartoes.chunks(colunas) {
            let mut faixa = div().flex().gap_3();
            for (c, i) in linha {
                faixa = faixa.child(self.cartao_recente(c, i, cx));
            }
            if linha.len() < colunas {
                faixa = faixa.child(div().flex_1().px(px(14.)))
            }
            secao = secao.child(faixa);
        }
        Some(secao)
    }

    fn cartao_recente(&self, c: &Cartao, i: &Instance, cx: &mut Context<Self>) -> impl IntoElement {
        let estado = self.recentes.status.get(&c.chave);
        let online = estado.and_then(|e| e.resposta.as_ref().ok());
        let erro = estado.and_then(|e| e.resposta.as_ref().err());
        let (nome, selo, descricao, rodape, destino) = match &c.tipo {
            Tipo::Instancia => (
                i.name.clone(),
                None,
                detalhe(format!("Jogou {}", tempo_relativo(&c.partida, Utc::now()))),
                Some((
                    i.loader_type.as_ref().unwrap_or(&i.mc_type).clone(),
                    i.version.clone(),
                )),
                None,
            ),
            Tipo::Mundo(nome) => (
                nome.clone(),
                Some(etiqueta("Mundo", "globo", 0x93c5fdf2)),
                detalhe(tempo_relativo(&c.partida, Utc::now())),
                Some((format!("Instância {}", i.name), i.version.clone())),
                None,
            ),
            Tipo::Servidor(s) => {
                let selo = if online.is_some() {
                    etiqueta("Online", "wifi", 0x6ee7b7f2)
                } else if erro.is_some() {
                    etiqueta("Offline", "wifiOff", 0xffffffa6)
                } else {
                    etiqueta("Verificando", "wifiOff", 0xffffffa6)
                };
                let mensagem = crate::interface::motd::renderizar(
                    online.and_then(|status| status.motd_componentes.as_ref()),
                    online
                        .and_then(|status| status.motd.as_deref())
                        .or(s.motd.as_deref())
                        .unwrap_or_default(),
                );
                let texto = div()
                    .font_family("Minecraft Seven")
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .text_color(rgba(0xffffffcc))
                    .line_clamp(2)
                    .max_h(px(32.))
                    .overflow_hidden()
                    .child(mensagem);
                let rodape = online.map(|s| {
                    (
                        format!("{} jogadores", s.player_count.as_deref().unwrap_or("--/--")),
                        s.ping.map(|ms| format!("{ms}ms")).unwrap_or_default(),
                    )
                });
                (
                    s.name.clone(),
                    Some(selo),
                    texto,
                    rodape,
                    Some(endereco_servidor(s)),
                )
            }
        };
        let imagem = estado.and_then(|e| e.imagem.clone()).map_or_else(
            || self.imagem_instancia(i, 40.),
            |imagem| img(imagem).size(px(40.)).object_fit(ObjectFit::Cover),
        );
        let id = i.id.clone();
        let selecionar = id.clone();
        let linha = div()
            .flex()
            .items_center()
            .gap_3()
            .flex_1()
            .child(
                div()
                    .size(px(40.))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .bg(rgba(0x0000004d))
                    .child(imagem),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .mb(px(1.))
                            .child(
                                texto_minecraft(
                                    crate::interface::componentes::texto_externo(&nome)
                                        .into_owned(),
                                    14.,
                                )
                                .min_w_0()
                                .text_ellipsis(),
                            )
                            .children(selo),
                    )
                    .child(descricao),
            )
            .child(
                div()
                    .id(SharedString::from(format!("jogar-{}", c.chave)))
                    .flex_shrink_0()
                    .border_1()
                    .border_color(rgba(0xffffff26))
                    .bg(rgb(0x2d2d2d))
                    .px_4()
                    .py_1p5()
                    .hover(|s| s.bg(rgb(0x393939)))
                    .text_color(rgba(0xffffffd9))
                    .child(texto_minecraft("Jogar", 14.))
                    .on_click(cx.listener(move |t, _, _, cx| {
                        cx.stop_propagation();
                        if t.conta.is_none() {
                            t.abrir_login(cx);
                        } else if destino.is_none() && t.execucoes.get(&id) == Some(&true) {
                            t.mostrar_erro("Esta instância já está em execução.", cx);
                        } else {
                            t.executar_jogo(id.clone(), destino.clone(), cx);
                        }
                    })),
            )
            .child(self.menu_recente(c, cx));
        painel()
            .id(SharedString::from(c.chave.clone()))
            .flex_1()
            .min_w_0()
            .p(px(13.))
            .flex()
            .flex_col()
            .bg(rgba(0xffffff08))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(0xffffff0d)).border_color(rgba(0xffffff33)))
            .child(linha)
            .when_some(rodape, |d, (esquerda, direita)| {
                d.child(
                    div()
                        .mt(px(9.))
                        .pt(px(9.))
                        .border_t_1()
                        .border_color(rgba(0xffffff1a))
                        .flex()
                        .items_center()
                        .gap_3()
                        .font_family("Minecraft Seven")
                        .text_size(px(11.))
                        .text_color(rgba(0xffffffa6))
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .when(online.is_some(), |d| {
                                    d.child(div().size(px(6.)).rounded_full().bg(rgb(0x34d399)))
                                })
                                .child(div().min_w_0().text_ellipsis().child(esquerda)),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_color(rgba(0xffffff66))
                                .child(direita),
                        ),
                )
            })
            .when_some(erro, |d, e| {
                d.child(
                    detalhe(e.clone())
                        .mt_2()
                        .text_size(px(11.))
                        .text_color(rgba(0xfca5a5b3)),
                )
            })
            .on_click(cx.listener(move |t, _, _, cx| {
                t.selecionada = Some(selecionar.clone());
                t.navegar(Pagina::Instancia(selecionar.clone()), cx);
            }))
    }

    fn menu_recente(&self, c: &Cartao, cx: &mut Context<Self>) -> impl IntoElement {
        let chave = c.chave.clone();
        let remover = chave.clone();
        let partida = c.partida.clone();
        let aberto = self.recentes.menu.as_ref() == Some(&chave);
        div()
            .relative()
            .child(
                div()
                    .id(SharedString::from(format!("mais-{chave}")))
                    .p_1()
                    .text_color(rgba(0xffffff59))
                    .hover(|s| s.bg(rgba(0xffffff0d)).text_color(rgba(0xffffffb3)))
                    .tooltip(|_, app| {
                        app.new(|_| crate::interface::componentes::Dica("Mais opções"))
                            .into()
                    })
                    .child(icone("maisHorizontal", 14.))
                    .on_click(cx.listener(move |t, _, _, cx| {
                        cx.stop_propagation();
                        t.recentes.menu = (!aberto).then(|| chave.clone());
                        cx.notify();
                    })),
            )
            .when(aberto, |d| {
                d.child(gpui::deferred(
                    div()
                        .absolute()
                        .right_0()
                        .top(px(30.))
                        .occlude()
                        .w(px(208.))
                        .bg(rgb(0x171717))
                        .p_1()
                        .border_1()
                        .border_color(rgba(0xffffff1f))
                        .shadow_xl()
                        .on_mouse_down_out(cx.listener(|t, _, _, cx| {
                            t.recentes.menu = None;
                            cx.notify()
                        }))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .id("remover-recente")
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_3()
                                .py_2()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgba(0xffffffb3))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgba(0xf871711a)).text_color(rgb(0xfca5a5)))
                                .child(icone("lixeira", 13.))
                                .child("Remover de Volte a jogar")
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    cx.stop_propagation();
                                    t.remover_recente(remover.clone(), partida.clone(), cx)
                                })),
                        ),
                ))
            })
    }
}
