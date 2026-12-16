use super::*;

fn primario(
    id: &'static str,
    rotulo: &'static str,
    figura: Option<&'static str>,
) -> gpui::Stateful<Div> {
    base_acao(id, rotulo, figura)
        .border_0()
        .bg(rgb(0x10b981))
        .text_color(rgb(0))
        .font_weight(FontWeight::BLACK)
        .gap_2()
        .hover(|d| d.bg(rgb(0x34d399)))
}
fn verificar(id: &'static str, dica: &'static str, lado: f32) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .size(px(lado))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(rgba(0xffffff1a))
        .bg(rgba(0xffffff09))
        .text_color(rgba(0xffffff88))
        .hover(|s| s.bg(rgba(0xffffff12)).text_color(rgb(0xffffff)))
        .cursor_pointer()
        .child(icone("recarregar", 16.))
        .tooltip(move |_, app| app.new(|_| Dica(dica)).into())
}

impl Launcher {
    pub(in crate::interface::instancia) fn servidores_instancia(
        &self,
        id: &str,
        tamanho: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(d) = &self.detalhe else { return div() };
        let dados = d
            .cargas
            .get(&Aba::Servidores)
            .and_then(|c| c.dados.as_ref());
        let lista = match dados {
            Some(Ok(Dados::Servidores(lista))) => lista.as_slice(),
            _ => &[],
        };
        let total = lista.len();
        let topo = div()
            .flex()
            .items_center()
            .gap_3()
            .flex_shrink_0()
            .px_6()
            .py_4()
            .border_b_1()
            .border_color(rgba(0xffffff0d))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgba(0xffffffbf))
                    .child(format!(
                        "{total} servidor{}",
                        if total == 1 { "" } else { "es" }
                    )),
            )
            .child(div().w(px(1.)).h(px(12.)).bg(rgba(0xffffff1a)))
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(rgba(0xffffff73))
                    .child("Lista multiplayer desta instância"),
            )
            .child(
                verificar("recarregar-lista", "Recarregar lista", 38.)
                    .rounded_lg()
                    .when(dados.is_none(), |b| b.opacity(0.45))
                    .when(dados.is_some(), |b| {
                        b.on_click(
                            cx.listener(|t, _, _, cx| t.abrir_aba_instancia(Aba::Servidores, cx)),
                        )
                    }),
            )
            .child(
                primario("novo-servidor", "Adicionar servidor", Some("mais"))
                    .rounded_lg()
                    .px_4()
                    .py(px(10.))
                    .on_click(cx.listener(|t, _, w, cx| t.novo_servidor(w, cx))),
            );
        let centro = || {
            div()
                .flex_1()
                .min_h_0()
                .px_6()
                .flex()
                .items_center()
                .justify_center()
        };
        let mut pagina = div().flex().flex_col().flex_1().min_h_0().child(topo);
        if let Some(Err(e)) = dados {
            pagina = pagina.child(
                div()
                    .p_3()
                    .text_xs()
                    .text_color(rgb(0xfca5a5))
                    .child(format!("Não foi possível carregar os servidores: {e}")),
            )
        }
        if dados.is_none() {
            return pagina.child(
                centro()
                    .gap_2()
                    .text_color(rgba(0xffffff66))
                    .child(icone("carregando", 18.))
                    .child("Carregando servidores..."),
            );
        }
        if lista.is_empty() {
            let simbolo = div()
                .size(px(64.))
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(rgba(0x6ee7b726))
                .bg(rgba(0x34d3990f))
                .text_color(rgb(0x6ee7b7))
                .mb_5()
                .child(icone("globo", 30.));
            let titulo = div()
                .font_weight(FontWeight::BOLD)
                .text_color(rgba(0xffffffbf))
                .child("Nenhum servidor nesta instância");
            let descricao=div().max_w(px(384.)).mt_1().text_center().text_xs().line_height(px(19.)).text_color(rgba(0xffffff59)).child("Os servidores adicionados aqui também aparecem na lista multiplayer do Minecraft.");
            let adicionar = base_acao("primeiro-servidor", "Adicionar o primeiro", "mais")
                .mt_5()
                .px_4()
                .border_color(rgba(0x6ee7b740))
                .bg(rgba(0x34d3991a))
                .text_color(rgb(0xa7f3d0))
                .hover(|s| s.bg(rgba(0x34d39926)))
                .on_click(cx.listener(|t, _, w, cx| t.novo_servidor(w, cx)));
            return pagina.child(
                centro()
                    .flex_col()
                    .child(simbolo)
                    .child(titulo)
                    .child(descricao)
                    .child(adicionar),
            );
        }
        let colunas = if tamanho.width >= px(1280.) {
            3
        } else if tamanho.width >= px(768.) {
            2
        } else {
            1
        };
        pagina.child(crate::interface::rolagem::suave(
            gpui::SharedString::from(format!("servidores-{id}")),
            div().flex_1().min_h_0().p_6().child(
                div().grid().grid_cols(colunas).gap_3().children(
                    lista
                        .iter()
                        .map(|s| self.cartao_multiplayer(id, s, &d.servidores, cx)),
                ),
            ),
        ))
    }

    fn cartao_multiplayer(
        &self,
        id: &str,
        s: &ServerInfo,
        estado: &Estado,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let key = chave(s);
        let status = estado.status.get(&key);
        let destino = endereco_servidor(s);
        let verificar_endereco = destino.clone();
        let remover = key.clone();
        let nome = s.name.clone();
        let instancia = id.to_owned();
        let (online, imagem) = match status {
            Some(Status::Online(info, img)) => (Some(info), img.clone()),
            _ => (None, None),
        };
        let imagem = imagem.or_else(|| estado.imagens.get(&key).cloned());
        let consultando = matches!(status, Some(Status::Verificando(_)));
        let (rotulo, icone_status, cor) = match status {
            None => ("STATUS NÃO VERIFICADO", None, 0xffffff40),
            Some(Status::Verificando(_)) => ("VERIFICANDO", Some("carregando"), 0xffffff66),
            Some(Status::Offline) => ("OFFLINE", Some("wifiOff"), 0xfca5a5cc),
            Some(Status::Online(..)) => ("ONLINE", Some("wifi"), 0x6ee7b7ff),
        };
        let topo = div()
            .flex()
            .items_start()
            .gap_3()
            .child(
                div()
                    .size(px(48.))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgba(0x0000004d))
                    .text_color(rgb(0x6ee7b7))
                    .child(match imagem {
                        Some(img) => gpui::img(img).size_full().into_any_element(),
                        None => icone("globo", 23.).into_any_element(),
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_ellipsis()
                            .text_sm()
                            .font_weight(FontWeight::BLACK)
                            .text_color(rgba(0xffffffe6))
                            .child(nome.clone()),
                    )
                    .child(
                        div()
                            .mt_1()
                            .text_ellipsis()
                            .font_family("monospace")
                            .text_size(px(10.))
                            .text_color(rgba(0xffffff61))
                            .child(destino.clone()),
                    ),
            )
            .child(
                div()
                    .id("remover")
                    .p_2()
                    .opacity(0.)
                    .group_hover("multiplayer", |s| s.opacity(1.))
                    .cursor_pointer()
                    .text_color(rgba(0xffffff40))
                    .hover(|s| s.text_color(rgb(0xfca5a5)).bg(rgba(0xf871711a)))
                    .child(icone("lixeira", 14.))
                    .tooltip(|_, app| app.new(|_| Dica("Remover servidor")).into())
                    .on_click(cx.listener(move |t, _, w, cx| {
                        if let Some(e) = t.estado_servidores() {
                            e.erro = None;
                            e.modal = Some(Modal::Remover {
                                nome: nome.clone(),
                                endereco: remover.clone(),
                            });
                            w.focus(&t.foco);
                            cx.notify()
                        }
                    })),
            );
        let mut mensagem = div()
            .mt_4()
            .min_h(px(40.))
            .text_xs()
            .line_height(px(19.))
            .text_color(rgba(0xffffff73));
        mensagem = if let Some(info) =
            online.filter(|s| s.motd.is_some() || s.motd_componentes.is_some())
        {
            mensagem.child(motd::renderizar(
                info.motd_componentes.as_ref(),
                info.motd.as_deref().unwrap_or_default(),
            ))
        } else {
            mensagem.child("Verifique o servidor para consultar sua mensagem e jogadores.")
        };
        let faixa = div()
            .flex()
            .items_center()
            .gap_2()
            .min_h(px(28.))
            .border_t_1()
            .border_color(rgba(0xffffff0f))
            .pt_3()
            .text_size(px(10.))
            .font_weight(FontWeight::BOLD)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_color(rgba(cor))
                    .children(icone_status.map(|i| icone(i, 12.)))
                    .child(rotulo),
            )
            .when_some(online.and_then(|s| s.player_count.clone()), |d, n| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_color(rgba(0xffffff66))
                        .child(icone("pessoas", 11.))
                        .child(n),
                )
            })
            .child(div().flex_1())
            .when_some(online.and_then(|s| s.ping), |d, ms| {
                d.child(div().text_color(rgba(0xffffff4d)).child(format!("{ms} ms")))
            });
        div()
            .id(SharedString::from(format!("multiplayer-{key}")))
            .group("multiplayer")
            .min_w_0()
            .min_h(px(208.))
            .flex()
            .flex_col()
            .border_1()
            .border_color(rgba(0xffffff14))
            .bg(rgba(0xffffff06))
            .p_4()
            .hover(|s| s.border_color(rgba(0xffffff26)).bg(rgba(0xffffff0b)))
            .child(topo)
            .child(mensagem)
            .child(faixa.mt_auto())
            .child(
                div()
                    .mt_3()
                    .flex()
                    .gap_2()
                    .child(
                        primario("entrar", "Entrar", Some("tocar"))
                            .flex_1()
                            .when(self.operacao.is_some(), |b| b.opacity(0.5))
                            .on_click(cx.listener(move |t, _, _, cx| {
                                t.executar_jogo(instancia.clone(), Some(destino.clone()), cx)
                            })),
                    )
                    .child(
                        verificar("consultar", "Verificar status", 34.)
                            .when(consultando, |d| d.opacity(0.35))
                            .on_click(cx.listener(move |t, _, _, cx| {
                                t.verificar_status_instancia(
                                    key.clone(),
                                    verificar_endereco.clone(),
                                    cx,
                                )
                            })),
                    ),
            )
    }
}

impl Launcher {
    pub(in crate::interface) fn modal_servidor_instancia(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let e = &self.detalhe.as_ref()?.servidores;
        let mut painel = painel()
            .relative()
            .occlude()
            .w(px(448.))
            .bg(rgb(0x151516))
            .border_color(rgba(0xffffff26))
            .shadow_xl();
        let (titulo, botao, permitido) = match e.modal.as_ref()? {
            Modal::Novo { nome, endereco } => (
                "Adicionar servidor".to_owned(),
                "Adicionar",
                !nome.read(cx).value().trim().is_empty()
                    && !endereco.read(cx).value().trim().is_empty(),
            ),
            Modal::Remover { nome, .. } => (
                format!("Remover o servidor \"{nome}\" desta instância?"),
                "Remover",
                true,
            ),
        };
        let novo = matches!(e.modal, Some(Modal::Novo { .. }));
        painel = painel.child(
            div()
                .flex()
                .items_start()
                .gap_4()
                .border_b_1()
                .border_color(rgba(0xffffff14))
                .px_5()
                .py_4()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .font_weight(FontWeight::BLACK)
                                .text_size(px(16.))
                                .child(titulo),
                        )
                        .when(novo, |d| {
                            d.child(
                                div()
                                    .mt_1()
                                    .text_xs()
                                    .text_color(rgba(0xffffff66))
                                    .child("O servidor será salvo somente nesta instância."),
                            )
                        }),
                )
                .child(
                    div()
                        .id("fechar-servidor")
                        .p_2()
                        .text_color(rgba(0xffffff59))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(0xffffff14)).text_color(rgb(0xffffff)))
                        .child(icone("fechar", 15.))
                        .on_click(cx.listener(|t, _, w, cx| {
                            t.fechar_servidor_instancia(w, cx);
                        })),
                ),
        );
        if let Some(Modal::Novo { nome, endereco }) = &e.modal {
            let campo = |rotulo: &'static str, entrada: &Entity<InputState>| {
                div()
                    .child(
                        div()
                            .mb_1p5()
                            .text_size(px(10.))
                            .font_weight(FontWeight::BLACK)
                            .text_color(rgba(0xffffff66))
                            .child(rotulo),
                    )
                    .child(Input::new(entrada).h(px(42.)))
            };
            painel = painel.child(
                div()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(campo("NOME", nome))
                    .child(campo("ENDEREÇO", endereco)),
            );
        }
        let ativo = permitido && !e.salvando;
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id("fundo-servidor")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(rgba(0x000000bf))
                        .on_click(cx.listener(|t, _, w, cx| {
                            t.fechar_servidor_instancia(w, cx);
                        })),
                )
                .child(
                    painel
                        .when_some(e.erro.clone(), |d, erro| {
                            d.child(
                                div()
                                    .mx_5()
                                    .mb_3()
                                    .text_xs()
                                    .text_color(rgb(0xfecaca))
                                    .child(erro),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .border_t_1()
                                .border_color(rgba(0xffffff14))
                                .px_5()
                                .py_4()
                                .child(acao("cancelar-servidor", "Cancelar", None).on_click(
                                    cx.listener(|t, _, w, cx| {
                                        t.fechar_servidor_instancia(w, cx);
                                    }),
                                ))
                                .child(
                                    primario(
                                        "salvar-servidor",
                                        if e.salvando { "Salvando..." } else { botao },
                                        None,
                                    )
                                    .min_w(px(96.))
                                    .when(!ativo, |d| d.opacity(0.4))
                                    .when(ativo, |d| {
                                        d.on_click(
                                            cx.listener(|t, _, w, cx| t.gravar_servidor(w, cx)),
                                        )
                                    }),
                                ),
                        ),
                ),
        )
    }
}
