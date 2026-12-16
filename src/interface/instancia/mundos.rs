use super::*;
use crate::{
    comandos::progresso_operacao::ProgressoOperacao,
    interface::componentes::{base_acao, icone, Dica},
};
use gpui::{FontWeight, Pixels, Size};

struct Bytes(u64);
impl gpui::Render for Bytes {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut n = self.0.to_string();
        for pos in (1..n.len()).rev().skip(2).step_by(3) {
            n.insert(pos, '.');
        }
        painel()
            .px_2()
            .py_1()
            .font_family("Sora")
            .text_color(rgb(0xeeeeee))
            .text_xs()
            .child(format!("{n} bytes"))
    }
}

impl Launcher {
    pub(super) fn acompanhar_mundos(
        &self,
        consulta: uuid::Uuid,
        cx: &mut Context<Self>,
    ) -> tokio::sync::mpsc::UnboundedSender<ProgressoOperacao> {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<ProgressoOperacao>();
        cx.spawn(async move |t, cx| {
            while let Some(p) = rx.recv().await {
                if t.update(cx, |t, cx| {
                    let Some(c) = t
                        .detalhe
                        .as_mut()
                        .and_then(|d| d.cargas.get_mut(&Aba::Mundos))
                        .filter(|c| c.consulta == consulta && c.dados.is_none())
                    else {
                        return false;
                    };
                    c.progresso = p.porcentagem;
                    cx.notify();
                    true
                })
                .ok()
                    != Some(true)
                {
                    break;
                }
            }
        })
        .detach();
        tx
    }

    pub(super) fn mundos(&self, id: &str, tamanho: Size<Pixels>, cx: &mut Context<Self>) -> Div {
        let carga = self
            .detalhe
            .as_ref()
            .and_then(|d| d.cargas.get(&Aba::Mundos));
        let centro = || {
            div()
                .h((tamanho.height - px(286.)).max(px(180.)))
                .flex()
                .items_center()
                .justify_center()
        };
        match carga.and_then(|c| c.dados.as_ref()) {
            Some(Err(e)) => div().text_sm().text_color(rgb(0xfca5a5)).child(e.clone()),
            Some(Ok(Dados::Mundos(mundos))) if mundos.is_empty() => centro()
                .flex_col()
                .text_color(rgba(0xffffff66))
                .child(div().mb_4().opacity(0.3).child(icone("globo", 48.)))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(px(16.))
                        .child("Nenhum mundo encontrado"),
                )
                .child(div().mt_1().text_sm().child("Crie um novo mundo no jogo")),
            Some(Ok(Dados::Mundos(mundos))) => {
                let colunas = if tamanho.width >= px(1024.) {
                    3
                } else if tamanho.width >= px(768.) {
                    2
                } else {
                    1
                };
                div().grid().grid_cols(colunas).gap_4().children(
                    mundos
                        .iter()
                        .enumerate()
                        .map(|(indice, m)| self.cartao_mundo(id, indice, m, cx)),
                )
            }
            _ => centro()
                .gap_2()
                .text_color(rgba(0xffffff80))
                .child(icone("carregando", 20.))
                .child(format!(
                    "Lendo mundos… {}%",
                    carga.map_or(0, |c| c.progresso)
                )),
        }
    }

    fn cartao_mundo(
        &self,
        id: &str,
        indice: usize,
        m: &WorldInfo,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let caminho = m.path.clone();
        let instancia = id.to_owned();
        let excluir = (m.name.clone(), caminho.clone());
        let bytes = m.size_bytes;
        div()
            .id(("mundo", indice))
            .group("mundo")
            .min_w_0()
            .rounded_xl()
            .border_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgba(0xffffff0d))
            .p_4()
            .hover(|d| d.bg(rgba(0xffffff1a)))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .mb_3()
                    .child(
                        div()
                            .size(px(48.))
                            .flex_shrink_0()
                            .rounded_xl()
                            .bg(rgba(0x10b9811a))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(0x34d399))
                            .child(icone("globo", 24.)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(16.))
                                    .child(m.name.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .items_center()
                                    .text_xs()
                                    .text_color(rgba(0xffffff66))
                                    .child(icone("calendario", 10.))
                                    .child(m.last_played.clone()),
                            ),
                    )
                    .child(
                        div()
                            .id("excluir")
                            .p_2()
                            .rounded_lg()
                            .opacity(0.)
                            .group_hover("mundo", |s| s.opacity(1.))
                            .text_color(rgba(0xffffff4d))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(0xef444433)).text_color(rgb(0xf87171)))
                            .child(icone("lixeira", 16.))
                            .tooltip(|_, app| app.new(|_| Dica("Excluir mundo")).into())
                            .on_click(cx.listener(move |t, _, w, cx| {
                                if let Some(d) = &mut t.detalhe {
                                    d.excluir_mundo = Some(excluir.clone());
                                    w.focus(&t.foco);
                                    cx.notify()
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .text_color(rgba(0xffffff66))
                    .child(
                        div()
                            .id("bytes")
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(icone("cpu", 10.))
                            .child(m.size_on_disk.clone())
                            .tooltip(move |_, app| app.new(|_| Bytes(bytes)).into()),
                    )
                    .child(
                        div()
                            .id("abrir")
                            .text_color(rgb(0x34d399))
                            .hover(|s| s.text_color(rgb(0x6ee7b7)))
                            .cursor_pointer()
                            .child("Abrir pasta")
                            .on_click(cx.listener(move |t, _, _, cx| {
                                if let Some(estado) = &t.estado {
                                    if let Err(e) = instancia_sistema::abrir_pasta_mundo(
                                        instancia.clone(),
                                        caminho.clone(),
                                        estado,
                                    ) {
                                        t.mostrar_erro(e, cx)
                                    }
                                }
                            })),
                    ),
            )
    }

    pub(in crate::interface) fn cancelar_exclusao_mundo(&mut self, cx: &mut Context<Self>) -> bool {
        let aberta = self
            .detalhe
            .as_mut()
            .and_then(|d| d.excluir_mundo.take())
            .is_some();
        if aberta {
            cx.notify()
        }
        aberta
    }

    pub(in crate::interface) fn modal_exclusao_mundo(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (nome, _) = self.detalhe.as_ref()?.excluir_mundo.as_ref()?;
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x00000099))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    painel()
                        .w(px(448.))
                        .bg(rgb(0x181818))
                        .p_5()
                        .shadow_xl()
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .child(format!("Deletar mundo \"{nome}\"?")),
                        )
                        .child(
                            div()
                                .mt_2()
                                .text_color(rgba(0xffffff99))
                                .child("Esta ação não pode ser desfeita."),
                        )
                        .child(
                            div()
                                .mt_5()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(acao("cancelar-mundo", "Cancelar", None).on_click(
                                    cx.listener(|t, _, _, cx| {
                                        t.cancelar_exclusao_mundo(cx);
                                    }),
                                ))
                                .child(
                                    base_acao("apagar-mundo", "Excluir", "lixeira")
                                        .bg(rgb(0xf87171))
                                        .text_color(rgb(0x210808))
                                        .hover(|s| s.bg(rgb(0xfca5a5)))
                                        .on_click(cx.listener(|t, _, _, cx| t.apagar_mundo(cx))),
                                ),
                        ),
                ),
        )
    }

    fn apagar_mundo(&mut self, cx: &mut Context<Self>) {
        let (Some(estado), Pagina::Instancia(id)) = (self.estado.clone(), self.pagina.clone())
        else {
            return;
        };
        let Some((_, caminho)) = self.detalhe.as_mut().and_then(|d| d.excluir_mundo.take()) else {
            return;
        };
        if self.operacao.is_some()
            || self.execucoes.get(&id) == Some(&true)
            || self.exclusoes.reservada(&id)
            || self.preferencias_biblioteca.exportando.contains(&id)
        {
            self.mostrar_erro(
                "Aguarde até que a instância esteja livre para excluir o mundo.",
                cx,
            );
            return;
        }
        self.operacao = Some(id.clone());
        let alvo = id.clone();
        let tarefa = self
            .runtime
            .spawn_blocking(move || instancia_sistema::delete_world(alvo, caminho, &estado));
        cx.spawn(async move |t, cx| {
            let resultado = tarefa.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = t.update(cx, |t, cx| {
                t.operacao = None;
                if let Err(e) = resultado {
                    t.mostrar_erro(e, cx)
                } else if t.pagina == Pagina::Instancia(id)
                    && t.detalhe.as_ref().is_some_and(|d| d.aba == Aba::Mundos)
                {
                    t.abrir_aba_instancia(Aba::Mundos, cx)
                } else if t.pagina == Pagina::Inicio {
                    t.carregar_recentes(cx)
                }
                cx.notify()
            });
        })
        .detach();
        cx.notify()
    }
}
