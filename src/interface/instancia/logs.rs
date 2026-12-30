use super::*;
use crate::interface::{componentes::icone, rolagem::suave};
use gpui::{ClipboardItem, Div, FontWeight, Pixels};

pub(super) struct Leitura {
    nome: String,
    consulta: uuid::Uuid,
    resultado: Option<Result<SharedString, String>>,
}

impl Launcher {
    pub(super) fn logs(
        &self,
        id: &str,
        logs: &[LogFile],
        altura: Pixels,
        cx: &mut Context<Self>,
    ) -> Div {
        let altura = (altura - px(286.)).max(px(180.));
        let leitura = self.detalhe.as_ref().and_then(|d| d.log.as_ref());
        let lista = div()
            .w(px(256.))
            .flex_shrink_0()
            .h_full()
            .border_r_1()
            .border_color(rgba(0xffffff0d))
            .child(
                div()
                    .p_3()
                    .border_b_1()
                    .border_color(rgba(0xffffff0d))
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgba(0xffffff66))
                    .child("ARQUIVOS DE LOG"),
            )
            .when(logs.is_empty(), |d| {
                d.child(
                    div()
                        .p_4()
                        .text_center()
                        .text_color(rgba(0xffffff66))
                        .child("Nenhum log encontrado"),
                )
            })
            .children(logs.iter().enumerate().map(|(i, log)| {
                let nome = log.filename.clone();
                let id = id.to_owned();
                div()
                    .id(("ler-log", i))
                    .p_3()
                    .border_b_1()
                    .border_color(rgba(0xffffff0d))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgba(0xffffff0d)))
                    .when(leitura.is_some_and(|l| l.nome == nome), |d| {
                        d.bg(rgba(0xffffff1a))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_color(rgba(0xffffff66))
                                    .child(icone("arquivoTexto", 14.)),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .min_w_0()
                                    .truncate()
                                    .child(nome.clone()),
                            ),
                    )
                    .child(
                        div()
                            .mt_1()
                            .text_xs()
                            .text_color(rgba(0xffffff4d))
                            .child(format!(
                                "{:.1} KB  •  {}",
                                log.size as f64 / 1024.,
                                log.modified
                            )),
                    )
                    .on_click(
                        cx.listener(move |t, _, _, cx| t.abrir_log(id.clone(), nome.clone(), cx)),
                    )
            }));
        let mut painel = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(suave(
                "diagnostico-log",
                self.diagnostico_log(id, cx)
                    .max_h(altura * 0.45)
                    .flex_shrink_0(),
            ));
        if let Some(l) = leitura {
            let mut topo = div()
                .flex()
                .items_center()
                .justify_between()
                .p_3()
                .border_b_1()
                .border_color(rgba(0xffffff0d))
                .child(div().min_w_0().truncate().child(l.nome.clone()));
            let texto = match &l.resultado {
                Some(Ok(texto)) => {
                    let copia = texto.clone();
                    topo = topo.child(
                        div()
                            .id("copiar-log")
                            .cursor_pointer()
                            .text_xs()
                            .text_color(rgba(0xffffff66))
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .hover(|d| d.bg(rgba(0xffffff1a)).text_color(rgb(0xffffff)))
                            .child("Copiar")
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copia.to_string()))
                            }),
                    );
                    texto.clone()
                }
                Some(Err(e)) => format!("Não foi possível ler o log. {e}").into(),
                None => "Carregando...".into(),
            };
            painel = painel.child(topo).child(suave(
                SharedString::from(format!("log-{}", l.consulta)),
                div()
                    .flex_1()
                    .min_h_0()
                    .p_4()
                    .bg(rgba(0x0000004d))
                    .text_xs()
                    .font_family("monospace")
                    .text_color(rgba(0xffffffb3))
                    .child(texto),
            ));
        } else {
            painel = painel.child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .text_color(rgba(0xffffff66))
                    .child(div().opacity(0.3).child(icone("arquivoTexto", 40.)))
                    .child("Selecione um arquivo de log"),
            );
        }
        div()
            .flex()
            .w_full()
            .min_h_0()
            .flex_1()
            .text_sm()
            .child(suave("arquivos-log", lista))
            .child(painel)
    }

    fn diagnostico_log(&self, id: &str, cx: &mut Context<Self>) -> Div {
        let painel = div()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(rgba(0xffffff1a))
            .text_color(rgba(0xffffff99));
        let d = match self.eventos.diagnosticos().consultar(id) {
            Err(_) => return painel.child("Não foi possível consultar o diagnóstico do jogo."),
            Ok(None) => {
                return painel.child(
                    "Inicie o Minecraft pelo launcher para analisar o próximo encerramento.",
                )
            }
            Ok(Some(d)) => d,
        };
        if d.estado != "crash" {
            return painel.child(d.resumo);
        }
        let aberto = self.detalhe.as_ref().is_some_and(|d| d.evidencias);
        let codigo = d
            .codigo_saida
            .map(|c| format!(" · Código {c}"))
            .unwrap_or_default();
        let mut painel = painel
            .child(div().text_color(rgb(0xfcd34d)).child(d.resumo))
            .child(
                div()
                    .text_xs()
                    .mt_1()
                    .text_color(rgba(0xffffff66))
                    .child(format!("Crash detectado{codigo}")),
            )
            .child(
                div()
                    .id("evidencias-log")
                    .mt_2()
                    .text_xs()
                    .cursor_pointer()
                    .hover(|d| d.text_color(rgb(0xffffff)))
                    .child(if aberto {
                        "▾ Ver evidências"
                    } else {
                        "▸ Ver evidências"
                    })
                    .on_click(cx.listener(|t, _, _, cx| {
                        if let Some(d) = &mut t.detalhe {
                            d.evidencias = !d.evidencias;
                            cx.notify();
                        }
                    })),
            );
        if aberto {
            let mut detalhes = div().text_xs();
            for m in d.mods {
                let relacao = match m.relacao {
                    Some("alvoMixin") => "Alvo do mixin".into(),
                    Some("chamada") => "Na mesma cadeia da falha".into(),
                    _ => format!("Confiança {}", m.confianca),
                };
                detalhes = detalhes.child(
                    div()
                        .mt_3()
                        .child(format!("{} · {relacao}", m.nome))
                        .child(div().text_color(rgba(0xffffff66)).child(m.arquivo))
                        .child(
                            div()
                                .mt_1()
                                .font_family("monospace")
                                .child(m.evidencias.join("\n")),
                        ),
                );
            }
            let arquivos = if d.arquivos.is_empty() {
                "nenhum".into()
            } else {
                d.arquivos.join(", ")
            };
            painel = painel.child(
                detalhes
                    .child(
                        div()
                            .mt_2()
                            .child(format!("Arquivos analisados: {arquivos}")),
                    )
                    .children(d.avisos.into_iter().map(|a| div().mt_1().child(a)))
                    .child(div().mt_2().text_color(rgba(0xffffff66)).child(
                        "A análise dos logs indica uma causa provável e pode ser inconclusiva.",
                    )),
            );
        }
        painel
    }

    fn abrir_log(&mut self, id: String, nome: String, cx: &mut Context<Self>) {
        let (Some(estado), Some(detalhe)) = (self.estado.clone(), &mut self.detalhe) else {
            return;
        };
        let consulta = uuid::Uuid::new_v4();
        detalhe.log = Some(Leitura {
            nome: nome.clone(),
            consulta,
            resultado: None,
        });
        let tarefa = self.runtime.spawn_blocking(move || {
            logs_instancia::get_log_content(id, nome, &estado).map(SharedString::from)
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |t, cx| {
                if let Some(l) = t
                    .detalhe
                    .as_mut()
                    .and_then(|d| d.log.as_mut())
                    .filter(|l| l.consulta == consulta)
                {
                    l.resultado = Some(resultado);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }
}
