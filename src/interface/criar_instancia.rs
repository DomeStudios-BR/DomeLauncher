use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};

use crate::{
    aplicacao::{instancias_basicas, instancias_criacao},
    comandos::progresso_operacao::ProgressoOperacao,
};

use super::{
    assets,
    componentes::{icone, Dica},
    editor_icone::{gerar_icone_aleatorio, imagem_data_url, Destino},
    rolagem, Launcher,
};

mod andamento;
mod tela;
pub(super) use andamento::Criando;

#[derive(Clone, Copy, PartialEq)]
enum Lista {
    Minecraft,
    Loader,
}

pub(super) struct Criacao {
    busca: Entity<InputState>,
    lista: Option<Lista>,
    snapshots: bool,
    consulta: u64,
    pub(super) nome: Entity<InputState>,
    icone: Option<String>,
    previa_icone: Option<std::sync::Arc<gpui::Image>>,
    versoes: Vec<String>,
    versao: Option<String>,
    loader: &'static str,
    versoes_loader: Vec<String>,
    versao_loader: Option<String>,
    consultando_loader: bool,

    erro: Option<String>,
}

impl Criacao {
    pub(super) fn aplicar_icone(&mut self, png: String) {
        self.previa_icone = imagem_data_url(&png);
        self.icone = Some(png);
    }
}

impl Launcher {
    pub(super) fn abrir_criacao(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.criacao.is_some() || self.estado.is_none() {
            return;
        }
        let nome = cx.new(|cx| InputState::new(janela, cx).placeholder("Meu Modpack"));
        let busca = cx.new(|cx| InputState::new(janela, cx).placeholder("Pesquisar versão..."));
        cx.subscribe(&nome, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify()
            }
        })
        .detach();
        cx.subscribe_in(&busca, janela, |t, campo, event, w, cx| {
            let Some(c) = t.criacao.as_mut().filter(|c| c.busca == *campo) else {
                return;
            };
            match event {
                InputEvent::Focus => {
                    c.lista = Some(Lista::Minecraft);
                    campo.update(cx, |b, cx| b.set_value("", w, cx));
                }
                InputEvent::Change if c.lista == Some(Lista::Minecraft) => {
                    let valor = campo.read(cx).value();
                    if let Some(v) = c
                        .versoes
                        .iter()
                        .find(|v| v.eq_ignore_ascii_case(valor.trim()))
                        .cloned()
                    {
                        if c.versao.as_ref() != Some(&v) {
                            c.versao = Some(v);
                            t.consultar_loader(cx);
                        }
                    }
                }
                InputEvent::PressEnter { .. } if c.lista == Some(Lista::Minecraft) => {
                    let primeira = c.filtradas(cx).next().cloned();
                    if let Some(v) = primeira {
                        t.escolher_versao(Lista::Minecraft, v, w, cx);
                    }
                }
                InputEvent::Blur if c.lista == Some(Lista::Minecraft) => c.lista = None,
                _ => return,
            }
            cx.notify();
        })
        .detach();
        let snapshots = self
            .configuracoes
            .as_ref()
            .is_some_and(|c| c.show_snapshots);
        nome.update(cx, |campo, cx| campo.focus(janela, cx));
        self.dialogo.abrir();
        self.criacao = Some(Criacao {
            nome: nome.clone(),
            busca,
            lista: None,
            snapshots,
            consulta: 0,
            icone: None,
            previa_icone: None,
            versoes: Vec::new(),
            versao: None,
            loader: "forge",
            versoes_loader: Vec::new(),
            versao_loader: None,
            consultando_loader: false,

            erro: None,
        });
        let id = nome.entity_id();
        let gerar = self.runtime.spawn_blocking(gerar_icone_aleatorio);
        cx.spawn(async move |tela, cx| {
            if let Ok(Ok(png)) = gerar.await {
                let _ =
                    tela.update(cx, |tela, cx| {
                        if let Some(criacao) = tela.criacao.as_mut().filter(|criacao| {
                            criacao.nome.entity_id() == id && criacao.icone.is_none()
                        }) {
                            criacao.aplicar_icone(png);
                            cx.notify();
                        }
                    });
            }
        })
        .detach();
        let tarefa = self
            .runtime
            .spawn(instancias_basicas::get_minecraft_versions());
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                let Some(criacao) = tela.criacao.as_mut().filter(|criacao| criacao.nome == nome)
                else {
                    return;
                };
                match resultado {
                    Ok(manifesto) => {
                        criacao.versoes = manifesto
                            .versions
                            .into_iter()
                            .filter(|versao| {
                                versao.r#type == "release"
                                    || snapshots && versao.r#type == "snapshot"
                            })
                            .map(|versao| versao.id)
                            .collect();
                        criacao.versao = criacao.versoes.first().cloned();
                        tela.consultar_loader(cx);
                    }
                    Err(erro) => criacao.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn consultar_loader(&mut self, cx: &mut Context<Self>) {
        let Some(criacao) = &mut self.criacao else {
            return;
        };
        criacao.consulta += 1;
        let consulta = criacao.consulta;
        let formulario = criacao.nome.entity_id();
        criacao.versao_loader = None;
        criacao.versoes_loader.clear();
        criacao.erro = None;
        let loader = criacao.loader;
        let versao = criacao.versao.clone();
        criacao.consultando_loader = loader != "vanilla" && versao.is_some();
        cx.notify();
        if !self
            .criacao
            .as_ref()
            .is_some_and(|criacao| criacao.consultando_loader)
        {
            return;
        }

        let tarefa = self.runtime.spawn(instancias_criacao::get_loader_versions(
            loader.into(),
            versao.clone(),
        ));
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                let Some(criacao) = tela.criacao.as_mut().filter(|criacao| {
                    criacao.nome.entity_id() == formulario && criacao.consulta == consulta
                }) else {
                    return;
                };
                criacao.consultando_loader = false;
                match resultado {
                    Ok(resposta) => {
                        criacao.versao_loader =
                            resposta.versions.first().map(|v| v.version.clone());
                        criacao.versoes_loader =
                            resposta.versions.into_iter().map(|v| v.version).collect();
                    }
                    Err(erro) => criacao.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn escolher_versao(
        &mut self,
        lista: Lista,
        valor: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(c) = self.criacao.as_mut() else {
            return;
        };
        c.lista = None;
        self.foco.focus(w);
        match lista {
            Lista::Minecraft if c.versao.as_ref() != Some(&valor) => {
                c.versao = Some(valor);
                self.consultar_loader(cx);
            }
            Lista::Loader => c.versao_loader = Some(valor),
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn fechar_lista_criacao(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.criacao.as_mut().and_then(|c| c.lista.take()).is_some() {
            self.foco.focus(w);
            cx.notify();
            return true;
        }
        false
    }

    fn cancelar_criacao(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.fechar_dialogo();
        self.foco.focus(w);
        cx.notify();
    }
}

impl Criacao {
    fn filtradas(&self, cx: &gpui::App) -> impl Iterator<Item = &String> {
        let valor = self.busca.read(cx).value();
        filtrar(&self.versoes, &valor)
    }
    fn pode_criar(&self, cx: &gpui::App) -> bool {
        !self.nome.read(cx).value().trim().is_empty()
            && self.versao.as_ref().is_some_and(|v| {
                self.lista != Some(Lista::Minecraft)
                    || self.busca.read(cx).value().trim().eq_ignore_ascii_case(v)
            })
            && !self.consultando_loader
            && (self.loader == "vanilla" || self.versao_loader.is_some())
    }
}

fn filtrar<'a>(versoes: &'a [String], consulta: &str) -> impl Iterator<Item = &'a String> {
    let busca = consulta.trim().to_ascii_lowercase();
    versoes
        .iter()
        .filter(move |v| busca.is_empty() || v.to_ascii_lowercase().contains(&busca))
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn pesquisa_mantem_ordem_e_aceita_snapshot() {
        let versoes = ["25w12a", "1.21.5", "1.21.4", "1.20"].map(str::to_owned);
        assert_eq!(filtrar(&versoes, " 25W12A ").next(), Some(&versoes[0]));
        assert_eq!(filtrar(&versoes, "1.21").next(), Some(&versoes[1]));
        assert_eq!(filtrar(&versoes, "").count(), 4);
        assert_eq!(filtrar(&versoes, "abc").count(), 0);
    }
}
