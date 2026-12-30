use super::*;
use crate::{comandos::social_launcher, dome_social::api_publica};
use gpui::{Entity, Window};
use gpui_component::input::{Input, InputEvent, InputState};

const LIMITE: usize = 2000;

pub(in crate::interface) struct Analise {
    id: String,
    texto: Entity<InputState>,
    recomenda: bool,
    enviando: bool,
    erro: Option<String>,
}

impl Launcher {
    pub(super) fn abrir_analise_biblioteca(
        &mut self,
        id: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let texto = cx.new(|cx| {
            InputState::new(w, cx)
                .multi_line(true)
                .rows(5)
                .placeholder("O que você achou do modpack? Progressão, desempenho, diversão...")
        });
        cx.subscribe_in(&texto, w, |_, campo, evento, w, cx| {
            if matches!(evento, InputEvent::Change) {
                let valor = campo.read(cx).value();
                if let Some(prefixo) = limitar(&valor) {
                    campo.update(cx, |estado, cx| estado.set_value(prefixo.to_owned(), w, cx));
                }
                cx.notify()
            }
        })
        .detach();
        texto.update(cx, |campo, cx| campo.focus(w, cx));
        self.analise_biblioteca = Some(Analise {
            id,
            texto,
            recomenda: true,
            enviando: false,
            erro: None,
        });
        cx.notify();
    }

    pub(in crate::interface) fn fechar_analise_biblioteca(&mut self, cx: &mut Context<Self>) {
        if self.analise_biblioteca.as_ref().is_some_and(|a| a.enviando) {
            return;
        }
        self.analise_biblioteca = None;
        cx.notify()
    }

    fn publicar_analise_biblioteca(&mut self, cx: &mut Context<Self>) {
        let Some(a) = &mut self.analise_biblioteca else {
            return;
        };
        let Some(perfil) = self.social_dome.perfil_no_canal.clone() else {
            return;
        };
        let Some(pack) = self.modpacks_instalados.get(&a.id) else {
            return;
        };
        let Some(i) = self.instancias.iter().find(|i| i.id == a.id) else {
            return;
        };
        let texto = a.texto.read(cx).value();
        if a.enviando || texto.trim().is_empty() || limitar(&texto).is_some() {
            return;
        }
        let projeto = pack.projeto();
        let dados = serde_json::json!({
            "source":pack.source,"projectId":pack.project_id,"projectNome":pack.name,
            "projectIcon":pack.icon,"projectAuthor":projeto.author,"slug":projeto.slug,
            "versionId":pack.version_id,"installedVersion":pack.installed_version,
            "instanciaId":i.id,"instanciaNome":i.name,
            "horasRegistradas":(i.tempo_total_jogado_segundos as f64/360.).round()/10.,
            "recomendado":a.recomenda,"conteudo":texto.trim()
        });
        a.enviando = true;
        a.erro = None;
        let servico = self.social_dome.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            let token = servico.token_para_perfil(&perfil).await?;
            social_launcher::publicar_analise_modpack(api_publica(), token, dados).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |t, cx| {
                if let Some(a) = &mut t.analise_biblioteca {
                    a.enviando = false;
                    match resultado {
                        Ok(_) => t.fechar_analise_biblioteca(cx),
                        Err(e) => {
                            a.erro = Some(e);
                            cx.notify()
                        }
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::interface) fn modal_analise_biblioteca(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let a = self.analise_biblioteca.as_ref()?;
        let pack = self.modpacks_instalados.get(&a.id)?;
        let i = self.instancias.iter().find(|i| i.id == a.id)?;
        let texto = a.texto.read(cx).value();
        let logado = self.social_dome.perfil_no_canal.is_some();
        let pode = logado && !a.enviando && !texto.trim().is_empty();
        let horas =
            format!("{:.1}", i.tempo_total_jogado_segundos as f64 / 3600.).replace('.', ",");
        let cabecalho = div()
            .flex()
            .items_center()
            .gap_3()
            .child(self.imagem_instancia(i, 44.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .child("ESCREVER ANÁLISE"),
                    )
                    .child(
                        div()
                            .text_ellipsis()
                            .text_color(rgba(0xffffff80))
                            .child(format!("{} · {} · {}", pack.name, pack.source, i.name)),
                    ),
            )
            .child(
                acao("fechar-analise", "", "fechar")
                    .on_click(cx.listener(|t, _, _, cx| t.fechar_analise_biblioteca(cx))),
            );
        let opcoes = div().flex().gap_2().children([true, false].map(|sim| {
            let ativo = a.recomenda == sim;
            let cor = if sim { 0x34d399 } else { 0xf87171 };
            acao(
                if sim { "positivo" } else { "negativo" },
                if sim { "RECOMENDO" } else { "NÃO RECOMENDO" },
                if sim { "checagem" } else { "fechar" },
            )
            .flex_1()
            .justify_center()
            .rounded(px(12.))
            .when(ativo, |d| {
                d.text_color(rgb(cor))
                    .bg(rgba((cor << 8) | 38))
                    .border_color(rgba((cor << 8) | 153))
            })
            .when(!a.enviando, |d| {
                d.on_click(cx.listener(move |t, _, _, cx| {
                    if let Some(a) = &mut t.analise_biblioteca {
                        a.recomenda = sim;
                        cx.notify()
                    }
                }))
            })
        }));
        let rodape = div()
            .flex()
            .justify_end()
            .gap_2()
            .pt_3()
            .border_t_1()
            .border_color(rgba(0xffffff1a))
            .child(
                acao("cancelar-analise", "Cancelar", None)
                    .on_click(cx.listener(|t, _, _, cx| t.fechar_analise_biblioteca(cx))),
            )
            .child(
                acao(
                    "publicar-analise",
                    if a.enviando {
                        "PUBLICANDO..."
                    } else {
                        "PUBLICAR"
                    },
                    None,
                )
                .bg(self.acento().normal())
                .text_color(rgb(0))
                .when(!pode, |d| d.opacity(0.4))
                .when(pode, |d| {
                    d.on_click(cx.listener(|t, _, _, cx| t.publicar_analise_biblioteca(cx)))
                }),
            );
        Some(div().absolute().inset_0().occlude().flex().items_center().justify_center().bg(rgba(0x000000bf))
            .child(div().w(px(576.)).rounded(px(16.)).flex().flex_col().gap_3().p_5().text_xs().border_1().border_color(rgba(0xffffff26)).bg(rgb(0x141416))
            .child(cabecalho).child(opcoes).child(Input::new(&a.texto).h(px(122.)).rounded(px(12.)).disabled(a.enviando))
            .child(div().text_right().text_color(rgba(0xffffff80)).child(format!("{}/{LIMITE}",texto.encode_utf16().count())))
            .child(div().text_color(rgba(0xffffff88)).child(format!("{horas} h registradas nesta instância. Uma análise por modpack. Publicar de novo atualiza a anterior.")))
            .when(!logado,|d|d.child("Entre com a Microsoft no launcher para publicar análises."))
            .when_some(a.erro.clone(),|d,e|d.child(div().text_color(rgb(0xfca5a5)).child(e))).child(rodape)))
    }
}

// O maxlength da textarea original conta unidades UTF-16.
fn limitar(texto: &str) -> Option<&str> {
    let mut unidades = 0;
    for (pos, c) in texto.char_indices() {
        unidades += c.len_utf16();
        if unidades > LIMITE {
            return Some(&texto[..pos]);
        }
    }
    None
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn respeita_limite_sem_dividir_emoji() {
        let texto = "á".repeat(LIMITE - 2);
        assert_eq!(limitar(&format!("{texto}🎮")), None);
        let texto = format!("{texto}\n");
        assert_eq!(limitar(&format!("{texto}🎮")), Some(texto.as_str()));
    }
}
