use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Div, Entity, FontWeight, InteractiveElement,
    IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    Window,
};
use gpui_component::{
    select::{Select, SelectEvent, SelectState},
    IndexPath,
};

use crate::{
    aplicacao::{instancias_basicas, instancias_criacao, migracao_instancias},
    interface::componentes::{base_acao, icone},
    launcher::Instance,
};

use super::{secao, Alteracoes, Launcher};

const LOADERS: [&str; 4] = ["Vanilla", "Fabric", "Forge", "NeoForge"];
type Seletor = Entity<SelectState<Vec<SharedString>>>;

pub(super) struct Ambiente {
    aberto: bool,
    carregando_minecraft: bool,
    minecraft_carregado: bool,
    consulta_loader: u64,
    carregando_loader: bool,
    versao: Seletor,
    loader: Seletor,
    versao_loader: Seletor,
    possui_versoes_loader: bool,
    erro_minecraft: Option<String>,
    erro_loader: Option<String>,
    erro_operacao: Option<String>,
    pub(super) migrando: bool,
}

fn loader_atual(instancia: &Instance) -> &str {
    instancia
        .loader_type
        .as_deref()
        .unwrap_or(&instancia.mc_type)
}

fn seletor(
    itens: Vec<SharedString>,
    indice: usize,
    janela: &mut Window,
    cx: &mut Context<Launcher>,
) -> Seletor {
    let selecionado = (indice < itens.len()).then(|| IndexPath::new(indice));
    cx.new(|cx| SelectState::new(itens, selecionado, janela, cx))
}

fn preencher(
    campo: &Seletor,
    itens: Vec<SharedString>,
    indice: Option<usize>,
    janela: &mut Window,
    cx: &mut Context<Launcher>,
) {
    campo.update(cx, |campo, cx| {
        campo.set_items(itens, janela, cx);
        campo.set_selected_index(indice.map(IndexPath::new), janela, cx);
    });
}

fn escolhido(campo: &Seletor, cx: &gpui::App) -> Option<String> {
    campo.read(cx).selected_value().map(ToString::to_string)
}

impl Ambiente {
    pub(super) fn novo(
        instancia: &Instance,
        janela: &mut Window,
        cx: &mut Context<Launcher>,
    ) -> Self {
        let atual = LOADERS
            .iter()
            .position(|item| item.eq_ignore_ascii_case(loader_atual(instancia)))
            .unwrap_or(0);
        let versao = seletor(vec![instancia.version.clone().into()], 0, janela, cx);
        let loader = seletor(LOADERS.map(SharedString::from).into(), atual, janela, cx);
        let versao_loader = seletor(
            instancia
                .loader_version
                .clone()
                .map(SharedString::from)
                .into_iter()
                .collect(),
            0,
            janela,
            cx,
        );
        for campo in [&versao, &loader] {
            let id = instancia.id.clone();
            cx.subscribe_in(
                campo,
                janela,
                move |tela, _, _: &SelectEvent<Vec<SharedString>>, janela, cx| {
                    tela.carregar_versoes_loader_instancia(&id, janela, cx);
                },
            )
            .detach();
        }
        let id = instancia.id.clone();
        cx.subscribe(
            &versao_loader,
            move |tela, _, _: &SelectEvent<Vec<SharedString>>, cx| {
                if let Some(ajustes) = tela.configuracoes_instancias.get_mut(&id) {
                    ajustes.ambiente.erro_operacao = None;
                    cx.notify();
                }
            },
        )
        .detach();
        Self {
            aberto: false,
            carregando_minecraft: false,
            minecraft_carregado: false,
            consulta_loader: 0,
            carregando_loader: false,
            versao,
            loader,
            versao_loader,
            possui_versoes_loader: false,
            erro_minecraft: None,
            erro_loader: None,
            erro_operacao: None,
            migrando: false,
        }
    }
}

impl Launcher {
    fn carregar_versoes_minecraft_instancia(
        &mut self,
        id: &str,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ajustes) = self.configuracoes_instancias.get_mut(id) else {
            return;
        };
        let ambiente = &mut ajustes.ambiente;
        let consulta = ambiente.versao.entity_id();
        if ambiente.carregando_minecraft {
            return;
        }
        ambiente.carregando_minecraft = true;
        ambiente.erro_minecraft = None;
        let snapshots = self
            .configuracoes
            .as_ref()
            .is_some_and(|config| config.show_snapshots);
        let id = id.to_owned();
        let tarefa = self
            .runtime
            .spawn(instancias_basicas::get_minecraft_versions());
        cx.spawn_in(janela, async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = cx.update(|janela, app| {
                let _ = tela.update(app, |tela, cx| {
                    let Some(instancia) = tela.instancias.iter().find(|i| i.id == id) else {
                        return;
                    };
                    let Some(ajustes) = tela.configuracoes_instancias.get_mut(&id) else {
                        return;
                    };
                    let ambiente = &mut ajustes.ambiente;
                    if ambiente.versao.entity_id() != consulta {
                        return;
                    }
                    ambiente.carregando_minecraft = false;
                    match resultado {
                        Ok(manifesto) => {
                            let atual = escolhido(&ambiente.versao, cx)
                                .unwrap_or_else(|| instancia.version.clone());
                            let mut itens: Vec<SharedString> = manifesto
                                .versions
                                .into_iter()
                                .filter(|v| {
                                    v.r#type == "release"
                                        || (snapshots && v.r#type == "snapshot")
                                        || v.id == instancia.version
                                })
                                .map(|v| v.id.into())
                                .collect();
                            if !itens.iter().any(|v| *v == atual) {
                                itens.insert(0, atual.clone().into());
                            }
                            let indice = itens.iter().position(|v| *v == atual);
                            preencher(&ambiente.versao, itens, indice, janela, cx);
                            ambiente.minecraft_carregado = true;
                            tela.carregar_versoes_loader_instancia(&id, janela, cx);
                        }
                        Err(erro) => ambiente.erro_minecraft = Some(erro),
                    }
                    cx.notify();
                });
            });
        })
        .detach();
        cx.notify();
    }

    fn carregar_versoes_loader_instancia(
        &mut self,
        id: &str,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ajustes) = self.configuracoes_instancias.get_mut(id) else {
            return;
        };
        let ambiente = &mut ajustes.ambiente;
        ambiente.consulta_loader += 1;
        let consulta = (ambiente.loader.entity_id(), ambiente.consulta_loader);
        ambiente.erro_loader = None;
        ambiente.erro_operacao = None;
        ambiente.carregando_loader = false;
        ambiente.possui_versoes_loader = false;
        preencher(&ambiente.versao_loader, vec![], None, janela, cx);
        let versao = escolhido(&ambiente.versao, cx);
        let loader = escolhido(&ambiente.loader, cx)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let Some(versao) = versao.filter(|_| loader != "vanilla") else {
            cx.notify();
            return;
        };
        ambiente.carregando_loader = true;
        let id = id.to_owned();
        let tarefa = self.runtime.spawn(instancias_criacao::get_loader_versions(
            loader,
            Some(versao),
        ));
        cx.spawn_in(janela, async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = cx.update(|janela, app| {
                let _ = tela.update(app, |tela, cx| {
                    let atual = tela
                        .instancias
                        .iter()
                        .find(|i| i.id == id)
                        .and_then(|i| i.loader_version.as_deref());
                    let Some(ajustes) = tela.configuracoes_instancias.get_mut(&id) else {
                        return;
                    };
                    let ambiente = &mut ajustes.ambiente;
                    if (ambiente.loader.entity_id(), ambiente.consulta_loader) != consulta {
                        return;
                    }
                    ambiente.carregando_loader = false;
                    match resultado {
                        Ok(resposta) => {
                            let indice = atual
                                .and_then(|atual| {
                                    resposta.versions.iter().position(|v| v.version == atual)
                                })
                                .or_else(|| {
                                    resposta
                                        .versions
                                        .iter()
                                        .position(|v| v.stable != Some(false))
                                })
                                .or_else(|| (!resposta.versions.is_empty()).then_some(0));
                            ambiente.possui_versoes_loader = !resposta.versions.is_empty();
                            let itens = resposta
                                .versions
                                .into_iter()
                                .map(|v| v.version.into())
                                .collect();
                            preencher(&ambiente.versao_loader, itens, indice, janela, cx);
                        }
                        Err(erro) => ambiente.erro_loader = Some(erro),
                    }
                    cx.notify();
                });
            });
        })
        .detach();
        cx.notify();
    }

    fn migrar_ambiente_instancia(&mut self, id: &str, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(instancia) = self.instancias.iter().find(|i| i.id == id) else {
            return;
        };
        let nome = instancia.name.clone();
        let imagem = instancia
            .icon
            .as_ref()
            .and_then(|fonte| self.icones.get(fonte))
            .cloned();
        let (Some(estado), Some(ajustes)) = (
            self.estado.clone(),
            self.configuracoes_instancias.get_mut(id),
        ) else {
            return;
        };
        if self.operacao.is_some()
            || ajustes.salvando
            || ajustes.pendentes != Alteracoes::default()
            || ajustes.opcoes.gravando()
        {
            return;
        }
        let ambiente = &mut ajustes.ambiente;
        let (Some(versao), Some(loader)) = (
            escolhido(&ambiente.versao, cx),
            escolhido(&ambiente.loader, cx),
        ) else {
            return;
        };
        let loader = loader.to_ascii_lowercase();
        let versao_loader = escolhido(&ambiente.versao_loader, cx).filter(|_| loader != "vanilla");
        let id = id.to_owned();
        let alvo = id.clone();
        ambiente.migrando = true;
        ambiente.erro_operacao = None;
        self.versao_biblioteca = None;
        let andamento = self.iniciar_andamento(nome, imagem, "Migrando versão e conteúdos...");
        self.operacao = Some("migrar-ambiente-instancia".into());
        self.foco.focus(janela);
        let (enviar, mut progresso) = tokio::sync::mpsc::unbounded_channel();
        let tarefa = self.runtime.spawn(async move {
            let resultado = migracao_instancias::migrar_versao_instancia(
                &estado,
                alvo,
                versao,
                loader,
                versao_loader,
                Some(enviar),
            )
            .await?;
            Ok::<_, String>((resultado, instancias_basicas::get_instances(&estado).await))
        });
        cx.spawn(async move |tela, cx| {
            while let Some(progresso) = progresso.recv().await {
                let _ = tela.update(cx, |tela, cx| {
                    tela.atualizar_andamento(andamento, progresso, cx)
                });
            }
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                if let Some(ajustes) = tela.configuracoes_instancias.get_mut(&id) {
                    ajustes.ambiente.migrando = false;
                    ajustes.ambiente.erro_operacao = resultado.as_ref().err().cloned();
                }
                let mensagem = resultado.map(|(resultado, instancias)| {
                    let mut resumo = format!("{} mods atualizados", resultado.mods_migrados);
                    if !resultado.mods_desativados.is_empty() {
                        resumo.push_str(&format!(
                            "; {} desativados",
                            resultado.mods_desativados.len()
                        ));
                    }
                    if let Ok(instancias) = instancias {
                        tela.definir_instancias(instancias, cx);
                        if tela.pagina == crate::interface::Pagina::Instancia(id.clone()) {
                            if let Some(detalhe) = tela.detalhe.as_mut() {
                                detalhe
                                    .cargas
                                    .retain(|aba, _| *aba == super::super::Aba::Configuracao);
                            }
                        }
                    } else {
                        tela.recarregar_instancias(cx);
                    }
                    resumo
                });
                tela.finalizar_andamento(andamento, mensagem, cx);
                tela.concluir_fechamento_ajustes(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn secao_ambiente(
        &self,
        id: &str,
        ambiente: &Ambiente,
        cx: &mut Context<Self>,
    ) -> Div {
        let destino = id.to_owned();
        secao(
            "Versão e Loader",
            "recarregar",
            self.acento().texto(),
            ambiente.aberto,
            cx,
            move |tela, janela, cx| {
                let Some(ajustes) = tela.configuracoes_instancias.get_mut(&destino) else {
                    return;
                };
                let ambiente = &mut ajustes.ambiente;
                ambiente.aberto = !ambiente.aberto;
                if ambiente.aberto && !ambiente.minecraft_carregado {
                    tela.carregar_versoes_minecraft_instancia(&destino, janela, cx);
                }
                cx.notify();
            },
        )
        .when(ambiente.aberto, |secao| {
            secao.child(self.formulario_ambiente(id, ambiente, false, cx))
        })
    }

    pub(in crate::interface) fn abrir_versao_biblioteca(
        &mut self,
        id: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.preparar_ajustes_instancia(id, w, cx);
        if let Some(ajustes) = self.configuracoes_instancias.get_mut(id) {
            if ajustes.ambiente.migrando {
                return;
            }
            if let Some(instancia) = self.instancias.iter().find(|i| i.id == id) {
                ajustes.ambiente = Ambiente::novo(instancia, w, cx);
            }
        }
        self.versao_biblioteca = Some(id.to_owned());
        self.carregar_versoes_minecraft_instancia(id, w, cx);
        cx.notify();
    }

    pub(in crate::interface) fn fechar_versao_biblioteca(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.versao_biblioteca.as_ref() {
            if self
                .configuracoes_instancias
                .get(id)
                .is_some_and(|a| a.ambiente.migrando)
            {
                return;
            }
        }
        self.versao_biblioteca = None;
        cx.notify();
    }

    pub(in crate::interface) fn modal_versao_biblioteca(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let id = self.versao_biblioteca.as_ref()?;
        let ambiente = &self.configuracoes_instancias.get(id)?.ambiente;
        let instancia = self.instancias.iter().find(|i| i.id == *id)?;
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x000000bf))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|t, _, _, cx| t.fechar_versao_biblioteca(cx)),
                )
                .child(
                    div()
                        .w(px(768.))
                        .border_1()
                        .border_color(rgba(0xffffff1f))
                        .bg(rgb(0x151516))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .px_5()
                                .py_4()
                                .text_lg()
                                .font_weight(FontWeight::BOLD)
                                .child(format!("Trocar versão de {}", instancia.name))
                                .child(
                                    div()
                                        .id("fechar-versao")
                                        .p_2()
                                        .cursor_pointer()
                                        .text_color(rgba(0xffffff73))
                                        .hover(|d| d.text_color(rgb(0xffffff)))
                                        .child(icone("fechar", 18.))
                                        .on_click(cx.listener(|t, _, _, cx| {
                                            t.fechar_versao_biblioteca(cx)
                                        })),
                                ),
                        )
                        .child(self.formulario_ambiente(id, ambiente, true, cx)),
                ),
        )
    }

    fn formulario_ambiente(
        &self,
        id: &str,
        ambiente: &Ambiente,
        modal: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let livre = self.configuracoes_instancias.get(id).is_some_and(|a| {
            !a.salvando && a.pendentes == Alteracoes::default() && !a.opcoes.gravando()
        });
        let versao = escolhido(&ambiente.versao, cx);
        let loader = escolhido(&ambiente.loader, cx).unwrap_or_default();
        let vanilla = loader.eq_ignore_ascii_case("vanilla");
        let versao_loader = escolhido(&ambiente.versao_loader, cx);
        let mudou = self
            .instancias
            .iter()
            .find(|i| i.id == id)
            .is_some_and(|i| {
                versao.as_ref() != Some(&i.version)
                    || !loader.eq_ignore_ascii_case(loader_atual(i))
                    || (!vanilla && versao_loader != i.loader_version)
            });
        let erro = ambiente
            .erro_operacao
            .as_ref()
            .or(ambiente.erro_minecraft.as_ref())
            .or(ambiente.erro_loader.as_ref());
        let pode_alterar = livre
            && mudou
            && self.operacao.is_none()
            && !ambiente.carregando_minecraft
            && !ambiente.carregando_loader
            && ambiente.erro_minecraft.is_none()
            && ambiente.erro_loader.is_none()
            && versao.is_some()
            && (vanilla || versao_loader.is_some());
        let id = id.to_owned();
        let campos = div()
            .grid()
            .grid_cols(3)
            .gap_4()
            .child(campo_selecao(
                "Versão do Minecraft",
                &ambiente.versao,
                ambiente.migrando || ambiente.carregando_minecraft,
                "Carregando...",
            ))
            .child(campo_selecao(
                "Loader",
                &ambiente.loader,
                ambiente.migrando,
                "Vanilla",
            ))
            .child(campo_selecao(
                "Versão do Loader",
                &ambiente.versao_loader,
                ambiente.migrando
                    || vanilla
                    || ambiente.carregando_loader
                    || !ambiente.possui_versoes_loader,
                if vanilla {
                    "Não se aplica"
                } else if ambiente.carregando_loader {
                    "Carregando..."
                } else {
                    "Nenhuma versão compatível"
                },
            ));
        let aviso = div().p_3().border_1().border_color(rgba(0xfcd34d26)).bg(rgba(0xfcd34d0d))
            .text_xs().line_height(px(19.5)).text_color(rgba(0xfef3c7a6))
            .child("Mods priorizam Estável → Beta → Alpha. Sem identificação ou versão compatível, ficam desativados.");
        let alterar = base_acao(
            "alterar-ambiente-instancia",
            if ambiente.migrando {
                "Alterando..."
            } else {
                "Alterar"
            },
            "recarregar",
        )
        .px_4()
        .gap_2()
        .border_0()
        .bg(self.acento().claro())
        .text_color(rgb(0))
        .when(!pode_alterar, |b| b.opacity(0.4).cursor_not_allowed())
        .when(pode_alterar, |b| {
            b.on_click(cx.listener(move |tela, _, janela, cx| {
                tela.migrar_ambiente_instancia(&id, janela, cx)
            }))
        });
        let rodape = div()
            .flex()
            .justify_end()
            .gap_2()
            .px_5()
            .py_4()
            .border_t_1()
            .border_color(rgba(0xffffff1a))
            .when(modal, |d| {
                d.child(
                    div()
                        .id("cancelar-versao")
                        .px_4()
                        .py_2()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .cursor_pointer()
                        .text_color(rgba(0xffffff80))
                        .hover(|d| d.text_color(rgb(0xffffff)))
                        .child("Cancelar")
                        .on_click(cx.listener(|t, _, _, cx| t.fechar_versao_biblioteca(cx))),
                )
            })
            .child(alterar);
        div()
            .border_t_1()
            .border_color(rgba(0xffffff14))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_5()
                    .child(campos)
                    .child(aviso)
                    .children(erro.map(|erro| {
                        div()
                            .text_xs()
                            .text_color(rgb(0xfecaca))
                            .child(erro.clone())
                    })),
            )
            .child(rodape)
    }
}

fn campo_selecao(
    titulo: &'static str,
    campo: &Seletor,
    desabilitado: bool,
    placeholder: &'static str,
) -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(rgba(0xffffffa6))
                .child(titulo),
        )
        .child(
            Select::new(campo)
                .appearance(false)
                .placeholder(placeholder)
                .icon(gpui_component::Icon::empty().path("chevronBaixo"))
                .border_1()
                .border_color(rgba(0xffffff1a))
                .h(px(44.))
                .bg(rgb(0x0f0f10))
                .text_sm()
                .text_color(rgb(0xffffff))
                .disabled(desabilitado),
        )
}
