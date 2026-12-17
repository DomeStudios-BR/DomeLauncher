use super::*;
use gpui::{img, FontWeight, ObjectFit, Pixels, StyledImage};

pub(in crate::interface) struct Criando {
    id: uuid::Uuid,
    nome: String,
    imagem: Option<std::sync::Arc<gpui::Image>>,
    progresso: ProgressoOperacao,
    fim: Option<bool>,
}

impl Launcher {
    pub(in crate::interface) fn criando_instancia(&self) -> bool {
        self.criacoes.iter().any(|item| item.fim.is_none())
    }

    pub(in crate::interface) fn iniciar_andamento(
        &mut self,
        nome: String,
        imagem: Option<std::sync::Arc<gpui::Image>>,
        etapa: &str,
    ) -> uuid::Uuid {
        let id = uuid::Uuid::new_v4();
        self.criacoes.push(Criando {
            id,
            nome,
            imagem,
            progresso: ProgressoOperacao {
                porcentagem: 0,
                etapa: etapa.into(),
            },
            fim: None,
        });
        id
    }

    pub(in crate::interface) fn atualizar_andamento(
        &mut self,
        id: uuid::Uuid,
        progresso: ProgressoOperacao,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self
            .criacoes
            .iter_mut()
            .find(|i| i.id == id && i.fim.is_none())
        {
            item.progresso = progresso;
            cx.notify();
        }
    }

    pub(in crate::interface) fn remover_andamento(&mut self, id: uuid::Uuid) {
        self.criacoes.retain(|i| i.id != id);
    }

    pub(in crate::interface) fn finalizar_andamento(
        &mut self,
        id: uuid::Uuid,
        mensagem: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.criacoes.iter_mut().find(|i| i.id == id) else {
            return;
        };
        let sucesso = mensagem.is_ok();
        item.fim = Some(sucesso);
        item.progresso.etapa = mensagem.unwrap_or_else(|e| format!("Falha: {e}"));
        cx.notify();
        if sucesso {
            item.progresso.porcentagem = 100;
            cx.spawn(async move |tela, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(3))
                    .await;
                let _ = tela.update(cx, |t, cx| {
                    t.remover_andamento(id);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub(super) fn criar_instancia(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let (Some(estado), Some(c)) = (self.estado.clone(), self.criacao.as_ref()) else {
            return;
        };
        if !c.pode_criar(cx) {
            return;
        }
        let Some(versao) = c.versao.clone() else {
            return;
        };
        let nome = c.nome.read(cx).value().trim().to_owned();
        let tipo = c.loader.to_owned();
        let loader = (tipo != "vanilla").then(|| tipo.clone());
        let versao_loader = c.versao_loader.clone();
        let icone = c.icone.clone();
        let id = self.iniciar_andamento(
            nome.clone(),
            c.previa_icone.clone(),
            "Preparando arquivos da instância...",
        );
        self.cancelar_criacao(w, cx);
        let (enviar, mut progresso) = tokio::sync::mpsc::unbounded_channel();
        let tarefa = self.runtime.spawn(async move {
            let icone = match icone {
                Some(png) => png,
                None => tokio::task::spawn_blocking(gerar_icone_aleatorio)
                    .await
                    .map_err(|erro| erro.to_string())??,
            };
            instancias_criacao::create_instance(
                &estado,
                nome,
                versao,
                tipo,
                loader,
                versao_loader,
                Some(icone),
                None,
                Some(enviar),
            )
            .await
        });
        cx.spawn(async move |tela, cx| {
            while let Some(p) = progresso.recv().await {
                if tela
                    .update(cx, |t, cx| {
                        t.atualizar_andamento(id, p, cx);
                    })
                    .is_err()
                {
                    return;
                }
            }
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |t, cx| {
                let mensagem = resultado.map(|instancia| {
                    t.selecionada = Some(instancia);
                    t.recarregar_instancias(cx);
                    "Instância criada com sucesso!".to_owned()
                });
                t.finalizar_andamento(id, mensagem, cx);
            });
        })
        .detach();
    }

    pub(in crate::interface) fn andamento_criacoes(
        &self,
        altura: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if self.criacoes.is_empty() {
            return None;
        }
        let itens = div()
            .max_h(altura - px(180.))
            .flex()
            .flex_col()
            .gap_3()
            .children(self.criacoes.iter().enumerate().map(|(indice, i)| {
                let id = i.id;
                let (simbolo, cor) = match i.fim {
                    None => ("carregando", self.acento().normal()),
                    Some(true) => ("checagem", self.acento().normal()),
                    Some(false) => ("fechar", rgb(0xef4444)),
                };
                let imagem = div()
                    .relative()
                    .size(px(48.))
                    .flex_shrink_0()
                    .child(
                        img(i
                            .imagem
                            .clone()
                            .map_or_else(assets::icone_dome, gpui::ImageSource::from))
                        .size_full()
                        .rounded(px(12.))
                        .object_fit(ObjectFit::Cover),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom(px(-4.))
                            .right(px(-4.))
                            .size_5()
                            .rounded_full()
                            .bg(cor)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgb(0))
                            .child(icone(simbolo, 12.)),
                    );
                let linha = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(imagem)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_ellipsis()
                                    .child(i.nome.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgba(0xffffff80))
                                    .child(i.progresso.etapa.clone()),
                            ),
                    )
                    .when(i.fim == Some(false), |d| {
                        d.child(
                            div()
                                .id(("dispensar-criacao", indice))
                                .cursor_pointer()
                                .p_1()
                                .child(icone("fechar", 14.))
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    t.remover_andamento(id);
                                    cx.notify()
                                })),
                        )
                    });
                div()
                    .p_4()
                    .rounded(px(16.))
                    .bg(rgb(0x161618))
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .flex_shrink_0()
                    .child(linha)
                    .when(i.fim.is_none(), |d| {
                        d.child(
                            div()
                                .mt_3()
                                .h(px(6.))
                                .rounded_full()
                                .bg(rgba(0xffffff1a))
                                .overflow_hidden()
                                .child(crate::interface::animacoes::Progresso {
                                    id: gpui::SharedString::from(format!("progresso-criacao-{id}"))
                                        .into(),
                                    fracao: f32::from(i.progresso.porcentagem) / 100.,
                                    duracao: 0.3,
                                    cor,
                                }),
                        )
                        .child(
                            div()
                                .mt_1()
                                .text_size(px(10.))
                                .text_color(rgba(0xffffff55))
                                .child(format!("{}%", i.progresso.porcentagem)),
                        )
                    })
            }));
        Some(
            div()
                .absolute()
                .right_8()
                .bottom(px(96.))
                .w(px(320.))
                .occlude()
                .child(rolagem::suave("fila-criacoes", itens)),
        )
    }
}
