use super::*;

impl Launcher {
    pub(super) fn itens_selecionados(&self) -> Vec<(String, String)> {
        self.instancias
            .iter()
            .filter(|i| {
                self.preferencias_biblioteca
                    .selecao
                    .as_ref()
                    .is_some_and(|s| s.contains(&i.id))
            })
            .map(|i| (i.id.clone(), i.name.clone()))
            .collect()
    }

    pub(in crate::interface) fn modal_exclusao_biblioteca(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let itens = self.preferencias_biblioteca.confirmar_exclusao.as_ref()?;
        let unica = itens.len() == 1;
        let titulo = if unica {
            itens[0].1.clone()
        } else {
            format!("{} instâncias", itens.len())
        };
        let alvo = if unica {
            "desta instância"
        } else {
            "de cada instância selecionada"
        };
        let fechar = |t: &mut Launcher, cx: &mut Context<Launcher>| {
            t.preferencias_biblioteca.confirmar_exclusao = None;
            cx.notify()
        };
        let cabecalho = div()
            .flex()
            .items_start()
            .gap_3()
            .border_b_1()
            .border_color(rgba(0xffffff14))
            .px_5()
            .py_4()
            .child(
                div()
                    .size(px(40.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(rgba(0xfca5a533))
                    .bg(rgba(0xf871711a))
                    .text_color(rgb(0xfca5a5))
                    .child(icone("alerta", 20.)),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .text_size(px(9.))
                            .font_weight(FontWeight::BLACK)
                            .text_color(rgba(0xfca5a5b3))
                            .child("VOCÊ ESTÁ APAGANDO A INSTÂNCIA"),
                    )
                    .child(
                        div()
                            .mt_1()
                            .text_ellipsis()
                            .text_size(px(16.))
                            .font_weight(FontWeight::BLACK)
                            .child(titulo),
                    ),
            )
            .child(
                div()
                    .id("fechar-exclusao")
                    .p_2()
                    .cursor_pointer()
                    .text_color(rgba(0xffffff59))
                    .hover(|s| s.bg(rgba(0xffffff14)).text_color(rgb(0xffffff)))
                    .child(icone("fechar", 15.))
                    .on_click(cx.listener(move |t, _, _, cx| fechar(t, cx))),
            );
        let corpo=div().p_5().child(div().text_sm().line_height(px(22.)).text_color(rgba(0xffffffa6)).child(format!("A pasta {alvo} será removida por completo. Esta ação não pode ser desfeita.")))
        .child(div().mt_4().flex().flex_col().gap_px().bg(rgba(0xffffff14)).p_px()
        .children([["MUNDOS","MODS E PACKS"],["CONFIGURAÇÕES","CAPTURAS"]].map(|linha|div().flex().gap_px().children(linha.map(|texto|div().flex_1().px_3().py(px(10.)).bg(rgb(0x181819)).text_size(px(10.)).font_weight(FontWeight::BOLD).text_color(rgba(0xffffff73)).child(texto))))))
        .when(!unica,|d|d.child(div().mt_3().text_ellipsis().text_size(px(11.)).text_color(rgba(0xffffff59)).child(itens.iter().map(|(_,nome)|nome.as_str()).collect::<Vec<_>>().join(" • "))));
        let rodape = div()
            .flex()
            .justify_end()
            .items_center()
            .gap_2()
            .border_t_1()
            .border_color(rgba(0xffffff14))
            .bg(rgba(0x00000026))
            .px_5()
            .py_3()
            .child(
                base_acao("cancelar-excluir", "Cancelar", None)
                    .bg(gpui::transparent_black())
                    .border_0()
                    .text_color(rgba(0xffffff73))
                    .hover(|s| s.text_color(rgb(0xffffff)))
                    .on_click(cx.listener(move |t, _, _, cx| fechar(t, cx))),
            )
            .child(
                base_acao("confirmar-excluir", "Apagar definitivamente", "lixeira")
                    .px_4()
                    .border_color(rgba(0xfca5a540))
                    .bg(rgb(0xf87171))
                    .text_color(rgb(0x210808))
                    .font_weight(FontWeight::BLACK)
                    .hover(|s| s.bg(rgb(0xfca5a5)))
                    .on_click(cx.listener(|t, _, _, cx| {
                        if let Some(itens) = t.preferencias_biblioteca.confirmar_exclusao.take() {
                            t.enfileirar_exclusao(itens, cx)
                        }
                    })),
            );
        Some(
            div()
                .id("modal-excluir-biblioteca")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x000000cc))
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |t, _, _, cx| fechar(t, cx)),
                )
                .child(
                    div()
                        .w(px(448.))
                        .border_1()
                        .border_color(rgba(0xfca5a533))
                        .bg(rgb(0x141415))
                        .shadow_xl()
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(cabecalho)
                        .child(corpo)
                        .child(rodape)
                        .map(|painel| {
                            crate::interface::animacoes::painel(
                                "abrir-exclusao",
                                painel,
                                px(448.),
                                0.02,
                                12.,
                            )
                        }),
                ),
        )
    }

    pub(super) fn exportar(&mut self, ids: Vec<String>, lote: bool, cx: &mut Context<Self>) {
        if ids.is_empty() || !self.preferencias_biblioteca.exportando.is_empty() {
            return;
        }
        if ids.iter().any(|id| self.exclusoes.reservada(id)) {
            self.mostrar_erro(
                "Não é possível exportar uma instância na fila de exclusão.",
                cx,
            );
            return;
        }
        if self.estado.is_none() {
            return;
        }
        self.preferencias_biblioteca.exportando = ids.into();
        self.exportacao_lote = lote;
        self.exportar_proxima(cx);
    }

    fn exportar_proxima(&mut self, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let Some(id) = self.preferencias_biblioteca.exportando.front().cloned() else {
            return;
        };
        let tarefa = self.runtime.spawn(async move {
            importacao_exportacao::exportar_instancia(id, None, &estado).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = tela.update(cx, |t, cx| {
                t.aviso_exportacao = Some(match resultado {
                    Ok(r) if r.sucesso => (r.mensagem, r.caminho_arquivo),
                    Ok(r) => (r.mensagem, None),
                    Err(e) => (format!("Erro ao exportar: {e}"), None),
                });
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::interface) fn dispensar_exportacao(&mut self, cx: &mut Context<Self>) -> bool {
        if self.aviso_exportacao.take().is_none() {
            return false;
        }
        self.preferencias_biblioteca.exportando.pop_front();
        if self.preferencias_biblioteca.exportando.is_empty() {
            if self.exportacao_lote {
                self.preferencias_biblioteca.selecao = None;
            }
            self.exportacao_lote = false;
        } else {
            self.exportar_proxima(cx);
        }
        cx.notify();
        true
    }

    pub(in crate::interface) fn aviso_exportado(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let (mensagem, caminho) = self.aviso_exportacao.as_ref()?;
        let corpo = div()
            .max_h(px(320.))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .child(quebrar_linhas(mensagem)),
            )
            .when_some(caminho.as_ref(), |d, p| {
                d.child(
                    div()
                        .mt_4()
                        .text_sm()
                        .text_color(rgba(0xffffffbf))
                        .child("Salvo em:")
                        .child(div().mt_1().child(quebrar_linhas(p))),
                )
            });
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x00000099))
                .child(
                    painel()
                        .w(px(528.))
                        .p_5()
                        .shadow_xl()
                        .bg(rgb(0x181818))
                        .child(crate::interface::rolagem::suave("aviso-exportacao", corpo))
                        .child(
                            div().mt_5().flex().justify_end().child(
                                base_acao("ok-exportacao", "OK", None)
                                    .px_5()
                                    .bg(self.acento().normal())
                                    .border_color(self.acento().claro())
                                    .text_color(rgb(0x07120a))
                                    .on_click(cx.listener(|t, _, _, cx| {
                                        t.dispensar_exportacao(cx);
                                    })),
                            ),
                        ),
                ),
        )
    }
}

// Permite que o GPUI quebre caminhos sem espaços em qualquer separador.
fn quebrar_linhas(texto: &str) -> String {
    let mut saida = String::new();
    let mut tamanho = 0;
    for c in texto.chars() {
        saida.push(c);
        tamanho += 1;
        if matches!(c, '/' | '\\' | ' ' | '\n') || tamanho >= 28 {
            if !c.is_whitespace() {
                saida.push('\u{200b}');
            }
            tamanho = 0;
        }
    }
    saida
}
