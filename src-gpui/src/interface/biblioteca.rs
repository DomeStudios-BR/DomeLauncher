use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, Context, FontWeight, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, PathPromptOptions, StatefulInteractiveElement, Styled, StyledImage,
};

use crate::{
    aplicacao::{importacao_exportacao, instancias_basicas},
    comandos::modpacks,
    launcher::Instance,
};

use super::{
    componentes::{acao, icone, painel, texto_minecraft},
    Launcher, Pagina,
};

impl Launcher {
    pub(super) fn biblioteca(
        &self,
        largura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let largura_item = if largura < px(1280.) { 160. } else { 144. };
        let filtro = self.filtro_biblioteca.read(cx).value().to_lowercase();
        let instancias: Vec<_> = self
            .instancias
            .iter()
            .filter(|instancia| {
                instancia.name.to_lowercase().contains(&filtro)
                    || versao(instancia).to_lowercase().contains(&filtro)
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(super::explorar::campo_busca(&self.filtro_biblioteca))
                    .child(
                        acao("grade", "Grade", "grade")
                            .when(!self.lista, |item| item.text_color(rgb(0x6ee7b7)))
                            .on_click(cx.listener(|tela, _, _, cx| {
                                tela.lista = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        acao("lista", "Lista", "lista")
                            .when(self.lista, |item| item.text_color(rgb(0x6ee7b7)))
                            .on_click(cx.listener(|tela, _, _, cx| {
                                tela.lista = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        acao("importar", "Importar", "download")
                            .on_click(cx.listener(|tela, _, _, cx| tela.importar(cx))),
                    )
                    .child(
                        acao("nova-instancia", "Nova Instância", "mais")
                            .text_color(rgb(0x34d399))
                            .bg(rgb(0x172823))
                            .border_color(rgba(0x10b98133))
                            .on_click(
                                cx.listener(|tela, _, janela, cx| tela.abrir_criacao(janela, cx)),
                            ),
                    ),
            )
            .when(self.estado.is_none(), |biblioteca| {
                biblioteca.child(
                    div()
                        .py(px(80.))
                        .flex()
                        .justify_center()
                        .text_color(rgba(0xffffff94))
                        .child("Carregando instâncias…"),
                )
            })
            .when(
                self.estado.is_some() && instancias.is_empty(),
                |biblioteca| {
                    biblioteca.child(
                        painel()
                            .rounded(px(16.))
                            .py(px(80.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .bg(rgb(0x171717))
                            .border_color(rgba(0xffffff0d))
                            .text_color(rgba(0xffffff94))
                            .child(
                                div()
                                    .mb_4()
                                    .text_color(rgba(0xffffff33))
                                    .child(icone("caixa", 48.)),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .child("Nenhuma instância encontrada"),
                            )
                            .when(filtro.is_empty(), |vazio| {
                                vazio
                                    .child(
                                        div().mt_1().text_sm().child(
                                            "Crie sua primeira instância para começar a jogar",
                                        ),
                                    )
                                    .child(
                                        div()
                                            .mt_4()
                                            .flex()
                                            .gap_2()
                                            .child(
                                                acao("criar-vazio", "Criar Instância", "mais")
                                                    .on_click(cx.listener(
                                                        |tela, _, janela, cx| {
                                                            tela.abrir_criacao(janela, cx)
                                                        },
                                                    )),
                                            )
                                            .child(
                                                acao(
                                                    "importar-vazio",
                                                    "Importar Instância",
                                                    "download",
                                                )
                                                .on_click(
                                                    cx.listener(|tela, _, _, cx| tela.importar(cx)),
                                                ),
                                            ),
                                    )
                            }),
                    )
                },
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .when(self.lista, |grade| grade.flex_col())
                    .when(!self.lista, |grade| grade.flex_wrap())
                    .children(
                        instancias
                            .into_iter()
                            .map(|instancia| self.cartao_instancia(instancia, largura_item, cx)),
                    ),
            )
    }

    fn cartao_instancia(
        &self,
        instancia: &Instance,
        largura: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = instancia.id.clone();
        let selecionada = self.selecionada.as_ref() == Some(&id);
        painel()
            .id(gpui::SharedString::from(format!("instancia-{id}")))
            .px_3()
            .py_3()
            .min_w_0()
            .flex()
            .items_center()
            .cursor_pointer()
            .when(self.lista, |cartao| cartao.w_full().gap_3())
            .when(!self.lista, |cartao| {
                cartao.w(px(largura)).flex_col().gap_2()
            })
            .border_color(if selecionada {
                rgba(0x34d39973)
            } else {
                rgba(0xffffff1a)
            })
            .hover(|estilo| estilo.border_color(rgba(0xffffff40)).bg(rgb(0x232323)))
            .child(
                self.imagem_instancia(instancia, if self.lista { 36. } else { 64. })
                    .rounded(px(10.)),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .max_w_full()
                    .when(!self.lista, |texto| texto.text_center())
                    .child(
                        div()
                            .text_ellipsis()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .child(instancia.name.clone()),
                    )
                    .child(
                        div()
                            .text_ellipsis()
                            .text_size(px(11.))
                            .text_color(rgba(0xffffff94))
                            .child(versao(instancia)),
                    ),
            )
            .on_click(cx.listener(move |tela, clique: &gpui::ClickEvent, _, cx| {
                tela.selecionada = Some(id.clone());
                if clique.click_count() > 1 {
                    tela.navegar(Pagina::Instancia(id.clone()), cx);
                }
                cx.notify();
            }))
    }

    pub(super) fn cartao_recente(
        &self,
        instancia: &Instance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = instancia.id.clone();
        painel()
            .p(px(13.))
            .flex()
            .items_center()
            .gap_3()
            .child(self.imagem_instancia(instancia, 40.))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .child(texto_minecraft(instancia.name.clone(), 14.).text_ellipsis())
                    .child(
                        div()
                            .font_family("Minecraft Seven")
                            .text_size(px(12.))
                            .text_color(rgba(0xffffffb3))
                            .child(versao(instancia)),
                    ),
            )
            .child(
                acao(
                    gpui::SharedString::from(format!("jogar-recente-{id}")),
                    "JOGAR",
                    "tocar",
                )
                .on_click(cx.listener(move |tela, _, _, cx| tela.jogar(id.clone(), cx))),
            )
    }

    pub(super) fn imagem_instancia(&self, instancia: &Instance, tamanho: f32) -> gpui::Img {
        let imagem = instancia
            .icon
            .as_ref()
            .and_then(|fonte| self.icones.get(fonte))
            .cloned()
            .map(gpui::ImageSource::from)
            .unwrap_or_else(|| {
                gpui::ImageSource::Resource(gpui::Resource::Embedded("dome.png".into()))
            });
        img(imagem)
            .size(px(tamanho))
            .flex_shrink_0()
            .object_fit(ObjectFit::Cover)
    }

    pub(super) fn barra_instancia(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let instancia = self
            .selecionada
            .as_ref()
            .and_then(|id| self.instancias.iter().find(|i| i.id == *id))
            .or_else(|| {
                self.instancias
                    .iter()
                    .find(|i| self.execucoes.get(&i.id) == Some(&true))
            })
            .or_else(|| {
                self.instancias
                    .iter()
                    .filter(|i| i.last_played.is_some())
                    .max_by_key(|i| i.last_played.as_deref())
            })?;
        let id = instancia.id.clone();
        let id_gerenciar = id.clone();
        let id_pasta = id.clone();
        let id_exportar = id.clone();
        let ocupada = self.operacao.as_ref() == Some(&id);
        let rodando = self.execucoes.get(&id) == Some(&true);
        let (rotulo, imagem) = match (ocupada, rodando, self.conta.is_some()) {
            (true, true, _) => ("ENCERRANDO", "carregando"),
            (true, false, _) => ("INICIANDO", "carregando"),
            (_, true, _) => ("ENCERRAR", "fechar"),
            (_, _, true) => ("JOGAR", "tocar"),
            _ => ("LOGIN", "login"),
        };
        Some(
            div()
                .absolute()
                .bottom_6()
                .left_6()
                .right_6()
                .flex()
                .justify_center()
                .child(
                    painel()
                        .w_full()
                        .max_w(px(1600.))
                        .bg(rgb(0x101010))
                        .p_3()
                        .flex()
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(self.imagem_instancia(instancia, 44.))
                                .child(
                                    div()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_ellipsis()
                                                .font_weight(FontWeight::BOLD)
                                                .child(instancia.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_ellipsis()
                                                .text_xs()
                                                .text_color(rgba(0xffffffcc))
                                                .child(versao(instancia)),
                                        ),
                                ),
                        )
                        .child(
                            acao("jogar-barra", rotulo, imagem)
                                .h(px(48.))
                                .min_w(px(144.))
                                .font_family("Minecraft Ten")
                                .text_size(px(20.))
                                .when(!rodando && self.conta.is_some(), |botao| {
                                    botao
                                        .bg(rgb(0x10b981))
                                        .border_color(rgb(0x34d399))
                                        .text_color(rgb(0x07120a))
                                })
                                .on_click(
                                    cx.listener(move |tela, _, _, cx| tela.jogar(id.clone(), cx)),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .justify_end()
                                .relative()
                                .child(acao("opcoes-instancia", "Opções", "maisVertical").on_click(
                                    cx.listener(|tela, _, _, cx| {
                                        tela.menu_instancia = !tela.menu_instancia;
                                        cx.notify();
                                    }),
                                ))
                                .when(self.menu_instancia, |barra| {
                                    barra.child(
                                        painel()
                                            .absolute()
                                            .bottom(px(44.))
                                            .right_0()
                                            .p_2()
                                            .w(px(210.))
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                acao(
                                                    "gerenciar",
                                                    "Gerenciar instância",
                                                    "configuracoes",
                                                )
                                                .on_click(cx.listener(move |tela, _, _, cx| {
                                                    tela.navegar(
                                                        Pagina::Instancia(id_gerenciar.clone()),
                                                        cx,
                                                    )
                                                })),
                                            )
                                            .child(
                                                acao("abrir-pasta", "Abrir pasta", "pasta")
                                                    .on_click(cx.listener(
                                                        move |tela, _, _, cx| {
                                                            tela.abrir_pasta(&id_pasta, cx)
                                                        },
                                                    )),
                                            )
                                            .when(
                                                self.pode_publicar_instancia(&instancia.id),
                                                |menu| {
                                                    let id = instancia.id.clone();
                                                    menu.child(
                                                        acao(
                                                            "publicar-instancia",
                                                            "Publicar modpack",
                                                            "upload",
                                                        )
                                                        .on_click(cx.listener(
                                                            move |tela, _, janela, cx| {
                                                                tela.publicar_instancia_biblioteca(
                                                                    &id, janela, cx,
                                                                );
                                                            },
                                                        )),
                                                    )
                                                },
                                            )
                                            .child(
                                                acao("exportar", "Exportar", "upload").on_click(
                                                    cx.listener(move |tela, _, _, cx| {
                                                        tela.exportar(id_exportar.clone(), cx)
                                                    }),
                                                ),
                                            ),
                                    )
                                }),
                        ),
                ),
        )
    }

    pub(super) fn importar(&mut self, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        if self.operacao.is_some() {
            return;
        }
        let arquivos = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Importar instância".into()),
        });
        let runtime = self.runtime.clone();
        cx.spawn(async move |tela, cx| {
            let caminho = match arquivos.await {
                Ok(Ok(Some(arquivos))) => arquivos.into_iter().next(),
                Ok(Err(erro)) => {
                    let _ = tela.update(cx, |tela, cx| tela.mostrar_erro(erro.to_string(), cx));
                    return;
                }
                _ => return,
            };
            let Some(caminho) = caminho else { return };
            let Some(caminho) = caminho.to_str().map(str::to_owned) else {
                let _ = tela.update(cx, |tela, cx| {
                    tela.mostrar_erro("O caminho do arquivo não é válido.", cx)
                });
                return;
            };
            if tela
                .update(cx, |tela, cx| {
                    if tela.operacao.is_some() {
                        return false;
                    }
                    tela.operacao = Some("importar".into());
                    cx.notify();
                    true
                })
                .ok()
                != Some(true)
            {
                return;
            }
            let tarefa = runtime.spawn(async move {
                modpacks::importacao::importar_arquivo_biblioteca(&estado, caminho, None).await
            });
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                match resultado {
                    Ok(id) => {
                        tela.selecionada = Some(id);
                        tela.recarregar_instancias(cx);
                    }
                    Err(erro) => tela.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn exportar(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let tarefa = self.runtime.spawn(async move {
            importacao_exportacao::exportar_instancia(id, None, &estado).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| match resultado {
                Ok(resultado) => tela.mostrar_erro(resultado.mensagem, cx),
                Err(erro) => tela.mostrar_erro(erro, cx),
            });
        })
        .detach();
    }

    pub(super) fn abrir_pasta(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(estado) = &self.estado {
            if let Err(erro) =
                instancias_basicas::abrir_pasta_instancia(estado, id.to_owned(), None)
            {
                self.mostrar_erro(erro, cx);
            }
        }
    }
}

pub(super) fn versao(instancia: &Instance) -> String {
    format!(
        "{} {}",
        instancia
            .loader_type
            .as_deref()
            .unwrap_or(&instancia.mc_type),
        instancia.version
    )
}
