use std::collections::HashMap;

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Div, Entity, ExternalPaths, InteractiveElement,
    IntoElement, ParentElement, PathPromptOptions, PromptLevel, SharedString,
    StatefulInteractiveElement, Styled, Window,
};

use gpui_component::input::{InputEvent, InputState};

use crate::{
    aplicacao::{
        conteudo_instalado::{self, ConteudoInstaladoDetalhado},
        conteudo_local, identificacao_mods, mods_conteudo,
    },
    comandos::{
        instancia_sistema::{self, ServerInfo, WorldInfo},
        logs_instancia::{self, LogFile},
    },
    launcher::{Instance, LauncherState},
};

use super::{
    componentes::{acao, painel},
    Launcher, Pagina,
};

pub(super) mod ajustes;
mod atualizacoes;
pub(super) mod busca;
mod logs;
mod mundos;
mod selecao;
mod servidores;
mod versoes;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
enum Aba {
    Conteudo(&'static str),
    Modpack,
    Mundos,
    Servidores,
    Configuracao,
    Logs,
}

enum Dados {
    Conteudo(
        &'static str,
        std::sync::Arc<[ConteudoInstaladoDetalhado]>,
        HashMap<String, std::sync::Arc<gpui::Image>>,
    ),
    Mundos(Vec<WorldInfo>),
    Servidores(Vec<ServerInfo>),
    Configuracao,
    Logs(Vec<LogFile>),
}

pub(super) struct Detalhe {
    servidores: servidores::Estado,
    excluir_mundo: Option<(String, String)>,
    troca: Option<versoes::Troca>,
    aba: Aba,
    ultimo_conteudo: &'static str,
    filtro: Option<Entity<InputState>>,
    total_filtro: usize,
    retomar_busca: bool,
    ordem: atualizacoes::Ordenacao,
    progresso_atualizacao: Option<atualizacoes::AtualizacaoEmCurso>,
    cargas: HashMap<Aba, Carga>,
    log: Option<logs::Leitura>,
    evidencias: bool,
    selecao: Option<std::collections::HashSet<String>>,
}

struct Carga {
    lista: std::cell::RefCell<Option<atualizacoes::Lista>>,
    identificacao: Option<Result<(), String>>,
    posicao: gpui::ScrollHandle,
    progresso: u8,
    consulta: uuid::Uuid,
    dados: Option<Result<Dados, String>>,
    sugestoes: HashMap<String, atualizacoes::Sugestao>,
}

fn vanilla(instancia: &Instance) -> bool {
    let loader = instancia.loader_type.as_deref().unwrap_or_default();
    loader.trim().is_empty() || loader.eq_ignore_ascii_case("vanilla")
}

impl Launcher {
    pub(super) fn atualizar_detalhe(&mut self, cx: &mut Context<Self>) {
        self.detalhe = None;
        if let Pagina::Instancia(id) = &self.pagina {
            let anterior = self.anteriores.last() == Some(&Pagina::BuscaInstancia(id.clone()))
                || self.proximas.last() == Some(&Pagina::BuscaInstancia(id.clone()));
            let categoria = if self
                .instancias
                .iter()
                .find(|i| i.id == *id)
                .is_some_and(vanilla)
            {
                "resourcepacks"
            } else if anterior {
                self.buscas_instancias
                    .get(id)
                    .map_or("mods", busca::Busca::categoria)
            } else {
                "mods"
            };
            self.abrir_aba_instancia(Aba::Conteudo(categoria), cx);
        }
    }

    fn abrir_aba_instancia(&mut self, aba: Aba, cx: &mut Context<Self>) {
        let (Some(estado), Pagina::Instancia(id)) = (self.estado.clone(), self.pagina.clone())
        else {
            return;
        };
        let consulta = uuid::Uuid::new_v4();
        let detalhe = self.detalhe.get_or_insert_with(|| Detalhe {
            servidores: Default::default(),
            excluir_mundo: None,
            troca: None,
            aba,
            ultimo_conteudo: "mods",
            filtro: None,
            total_filtro: 0,
            retomar_busca: false,
            ordem: atualizacoes::Ordenacao::default(),
            progresso_atualizacao: None,
            cargas: HashMap::new(),
            log: None,
            evidencias: false,
            selecao: None,
        });
        if detalhe.aba != aba {
            detalhe.selecao = None;
        }
        detalhe.aba = aba;
        detalhe.troca = None;
        detalhe.log = None;
        detalhe.evidencias = false;
        if let Aba::Conteudo(tipo) = aba {
            detalhe.ultimo_conteudo = tipo;
            if detalhe
                .cargas
                .get(&aba)
                .is_some_and(|c| !matches!(c.dados, Some(Err(_))))
            {
                cx.notify();
                return;
            }
        }
        if aba == Aba::Modpack {
            self.preparar_projeto_modpack(&id, cx);
            cx.notify();
            return;
        }
        let dados = (aba == Aba::Configuracao).then_some(Ok(Dados::Configuracao));
        detalhe.cargas.insert(
            aba,
            Carga {
                lista: Default::default(),
                identificacao: None,
                posicao: Default::default(),
                progresso: 0,
                consulta,
                dados,
                sugestoes: HashMap::new(),
            },
        );
        if aba == Aba::Configuracao {
            cx.notify();
            return;
        }

        let progresso = if aba == Aba::Mundos {
            Some(self.acompanhar_mundos(consulta, cx))
        } else {
            None
        };
        let id_consulta = id.clone();
        let runtime = self.runtime.clone();
        let estado_consulta = estado.clone();
        let tarefa = runtime.spawn(async move {
            consultar_detalhe(&estado_consulta, id_consulta, aba, progresso).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let tem_conteudo =
                matches!(&resultado, Ok(Dados::Conteudo(_, itens, _)) if !itens.is_empty());
            let ativa = tela
                .update(cx, |tela, cx| {
                    tela.preencher_detalhe(aba, consulta, resultado, cx)
                })
                .unwrap_or(false);
            if !ativa || !tem_conteudo {
                return;
            }
            let Aba::Conteudo(tipo) = aba else {
                return;
            };
            let id_identificacao = id.clone();
            let tarefa = runtime.spawn(async move {
                let resultado = identificacao_mods::identificar_conteudo_instalado(
                    id_identificacao.clone(),
                    tipo,
                    &estado,
                )
                .await?;
                let dados = consultar_detalhe(&estado, id_identificacao, aba, None).await?;
                Ok::<_, String>((dados, resultado.falhas))
            });
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let status = match &resultado {
                Ok((_, falhas)) if falhas.is_empty() => Ok(()),
                Ok((_, falhas)) => Err(falhas.join(" ")),
                Err(erro) => Err(erro.clone()),
            };
            let _ = tela.update(cx, |tela, cx| {
                if let Some(carga) = tela
                    .detalhe
                    .as_mut()
                    .and_then(|d| d.cargas.get_mut(&aba))
                    .filter(|c| c.consulta == consulta)
                {
                    carga.identificacao = Some(status);
                    cx.notify();
                }
            });
            let Ok((Dados::Conteudo(_, itens, icones), _)) = resultado else {
                return;
            };
            let candidatos = itens.clone();
            let ainda_ativa = tela
                .update(cx, |tela, cx| {
                    tela.preencher_detalhe(
                        aba,
                        consulta,
                        Ok(Dados::Conteudo(tipo, itens, icones)),
                        cx,
                    )
                })
                .unwrap_or(false);
            if !ainda_ativa {
                return;
            }
            let Ok(Some(instancia)) = tela.update(cx, |tela, _| {
                tela.instancias.iter().find(|i| i.id == id).cloned()
            }) else {
                return;
            };
            if let Ok(sugestoes) = runtime
                .spawn(atualizacoes::buscar_sugestoes(instancia, tipo, candidatos))
                .await
            {
                let _ = tela.update(cx, |tela, cx| {
                    let Some(detalhe) = tela.detalhe.as_mut() else {
                        return;
                    };
                    let Some(carga) = detalhe
                        .cargas
                        .get_mut(&aba)
                        .filter(|c| c.consulta == consulta)
                    else {
                        return;
                    };
                    carga.lista.take();
                    carga.sugestoes = sugestoes;
                    if detalhe.aba == aba {
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn preencher_detalhe(
        &mut self,
        aba: Aba,
        consulta: uuid::Uuid,
        dados: Result<Dados, String>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(detalhe) = self.detalhe.as_mut() else {
            return false;
        };
        let Some(carga) = detalhe
            .cargas
            .get_mut(&aba)
            .filter(|c| c.consulta == consulta)
        else {
            return false;
        };
        if let Ok(Dados::Servidores(lista)) = &dados {
            detalhe.servidores.sincronizar(lista);
        }
        carga.lista.take();
        carga.dados = Some(dados);
        if detalhe.aba == aba {
            cx.notify();
        }
        true
    }

    pub(super) fn detalhe_instancia(
        &self,
        id: &str,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(instancia) = self.instancias.iter().find(|instancia| instancia.id == id) else {
            return div()
                .p_4()
                .child("Instância não encontrada")
                .into_any_element();
        };
        let apenas_texturas = vanilla(instancia);
        let ultimo_conteudo = self.detalhe.as_ref().map_or(
            if apenas_texturas {
                "resourcepacks"
            } else {
                "mods"
            },
            |d| d.ultimo_conteudo,
        );
        let origem =
            self.modpacks_instalados
                .get(id)
                .map(|modpack| match modpack.source.as_str() {
                    "modrinth" => "Modrinth",
                    "curseforge" => "Curseforge",
                    _ => "Dome",
                });
        let abas = [(Aba::Conteudo(ultimo_conteudo), "Conteúdo")]
            .into_iter()
            .chain(origem.map(|origem| (Aba::Modpack, origem)))
            .chain([
                (Aba::Mundos, "Mundos"),
                (Aba::Servidores, "Servidores"),
                (Aba::Configuracao, "Configuração"),
                (Aba::Logs, "Logs"),
            ]);
        let buscando = matches!(self.pagina, Pagina::BuscaInstancia(_));
        let aba_atual = if buscando {
            Some(Aba::Conteudo(ultimo_conteudo))
        } else {
            self.detalhe.as_ref().map(|detalhe| detalhe.aba)
        };
        let id = id.to_owned();
        div()
            .w_full()
            .max_w(px(1600.))
            .h(
                (janela.viewport_size().height - super::ALTURA_TOPO - super::ESPACO_BARRA_JOGO)
                    .max(px(320.)),
            )
            .mx_auto()
            .flex()
            .flex_col()
            .bg(rgb(0x0d0d0e))
            .when(
                matches!(
                    aba_atual,
                    Some(Aba::Conteudo(_) | Aba::Configuracao | Aba::Modpack)
                ),
                |d| d.gap_4(),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .flex_wrap()
                    .px_6()
                    .pt_4()
                    .gap_1()
                    .border_b_1()
                    .border_color(rgba(0xffffff0d))
                    .pb_2()
                    .children(abas.into_iter().map(|(aba, titulo)| {
                        let ativo = aba_atual == Some(aba)
                            || matches!(
                                (aba, aba_atual),
                                (Aba::Conteudo(_), Some(Aba::Conteudo(_)))
                            );
                        div()
                            .id(titulo)
                            .px_4()
                            .py_2()
                            .rounded(px(8.))
                            .cursor_pointer()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .bg(if ativo {
                                self.acento().normal()
                            } else {
                                rgb(0x0d0d0e)
                            })
                            .text_color(if ativo {
                                rgb(0x000000)
                            } else {
                                rgba(0xffffff80)
                            })
                            .when(!ativo, |d| {
                                d.hover(|d| d.bg(rgba(0xffffff0d)).text_color(rgb(0xffffff)))
                            })
                            .on_click(cx.listener(move |tela, _, janela, cx| {
                                if ativo {
                                    return;
                                }
                                if buscando {
                                    tela.voltar_busca_instancia(janela, cx);
                                    if let Some(d) = &mut tela.detalhe {
                                        d.retomar_busca = true;
                                    }
                                } else if matches!(aba, Aba::Conteudo(_))
                                    && tela.detalhe.as_ref().is_some_and(|d| d.retomar_busca)
                                {
                                    if let Pagina::Instancia(id) = &tela.pagina {
                                        if tela.proximas.last()
                                            == Some(&Pagina::BuscaInstancia(id.clone()))
                                        {
                                            tela.avancar(&crate::interface::Avancar, janela, cx);
                                            return;
                                        }
                                    }
                                }
                                tela.abrir_aba_instancia(aba, cx);
                                if aba == Aba::Configuracao {
                                    tela.abrir_ajustes_instancia(janela, cx);
                                }
                            }))
                            .child(titulo)
                    })),
            )
            .child(super::animacoes::aba(
                SharedString::from(format!("aba-instancia-{aba_atual:?}")),
                div()
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .flex_1()
                    .child(if buscando {
                        self.render_busca_instancia(&id, janela.viewport_size().height, cx)
                            .into_any_element()
                    } else if aba_atual == Some(Aba::Modpack) {
                        super::rolagem::suave(
                            SharedString::from(format!("origem-{id}")),
                            div()
                                .flex_1()
                                .min_h_0()
                                .child(self.render_projeto(janela, cx)),
                        )
                        .into_any_element()
                    } else if aba_atual == Some(Aba::Mundos) {
                        super::rolagem::suave(
                            SharedString::from(format!("mundos-{id}")),
                            div().flex_1().min_h_0().p_6().child(self.mundos(
                                &id,
                                janela.viewport_size(),
                                cx,
                            )),
                        )
                        .into_any_element()
                    } else if aba_atual == Some(Aba::Servidores) {
                        self.servidores_instancia(&id, janela.viewport_size(), cx)
                            .into_any_element()
                    } else {
                        match self
                            .detalhe
                            .as_ref()
                            .and_then(|detalhe| detalhe.cargas.get(&detalhe.aba))
                            .and_then(|carga| carga.dados.as_ref())
                        {
                            Some(Ok(Dados::Conteudo(tipo, itens, _))) => {
                                self.conteudo_instancia(tipo, itens, cx).into_any_element()
                            }
                            Some(Ok(Dados::Configuracao)) => super::rolagem::suave(
                                SharedString::from(format!("configuracao-instancia-{id}")),
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .pt_2()
                                    .pb_6()
                                    .px_6()
                                    .children(self.ajustes_da_instancia(&id, cx)),
                            )
                            .into_any_element(),
                            Some(Ok(Dados::Logs(logs))) => self
                                .logs(&id, logs, janela.viewport_size().height, cx)
                                .into_any_element(),
                            Some(Err(erro)) => {
                                painel().p_4().child(erro.clone()).into_any_element()
                            }
                            _ => div()
                                .flex()
                                .flex_1()
                                .items_center()
                                .justify_center()
                                .text_color(self.acento().normal())
                                .child(super::componentes::icone("carregando", 32.))
                                .into_any_element(),
                        }
                    }),
            ))
            .into_any_element()
    }

    fn conteudo_instancia(
        &self,
        tipo: &'static str,
        itens: &[ConteudoInstaladoDetalhado],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_3()
            .on_drop(cx.listener(move |tela, caminhos: &ExternalPaths, _, cx| {
                tela.importar_conteudo(tipo, caminhos.paths().to_vec(), cx);
            }))
            .child(self.render_conteudo_instalado(tipo, itens, cx))
    }

    pub(super) fn preparar_filtro_instancia(
        &mut self,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(detalhe) = self.detalhe.as_mut() else {
            return;
        };
        let total = match detalhe
            .cargas
            .get(&detalhe.aba)
            .and_then(|c| c.dados.as_ref())
        {
            Some(Ok(Dados::Conteudo(tipo, itens, _))) => {
                let carga = &detalhe.cargas[&detalhe.aba];
                carga.lista_filtrada(tipo, itens, detalhe, cx).indices.len()
            }
            _ => return,
        };
        if let Some(filtro) = &detalhe.filtro {
            if detalhe.total_filtro != total {
                detalhe.total_filtro = total;
                filtro.update(cx, |f, cx| {
                    f.set_placeholder(format!("Buscar em {total} projetos..."), janela, cx)
                });
            }
            return;
        }
        detalhe.total_filtro = total;
        let filtro = cx.new(|cx| {
            InputState::new(janela, cx).placeholder(format!("Buscar em {total} projetos..."))
        });
        cx.subscribe(&filtro, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        detalhe.filtro = Some(filtro);
    }

    fn abrir_pasta_da_categoria(&mut self, tipo: &'static str, cx: &mut Context<Self>) {
        let (Some(estado), Pagina::Instancia(id) | Pagina::BuscaInstancia(id)) =
            (&self.estado, &self.pagina)
        else {
            return;
        };
        if let Err(erro) = crate::aplicacao::instancias_basicas::abrir_pasta_instancia(
            estado,
            id.clone(),
            Some(tipo.into()),
        ) {
            self.mostrar_erro(erro, cx);
        }
    }

    fn selecionar_conteudo(&mut self, tipo: &'static str, cx: &mut Context<Self>) {
        let pagina = self.pagina.clone();
        let arquivos = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Importar conteúdo para a instância".into()),
        });
        cx.spawn(async move |tela, cx| {
            let resultado = arquivos.await;
            let _ = tela.update(cx, |tela, cx| {
                if tela.pagina != pagina {
                    return;
                }
                match resultado {
                    Ok(Ok(Some(caminhos))) => tela.importar_conteudo(tipo, caminhos, cx),
                    Ok(Err(erro)) => tela.mostrar_erro(erro.to_string(), cx),
                    _ => {}
                }
            });
        })
        .detach();
    }

    fn importar_conteudo(
        &mut self,
        tipo: &'static str,
        caminhos: Vec<std::path::PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let arquivos = caminhos
            .into_iter()
            .map(|caminho| caminho.into_os_string().into_string())
            .collect::<Result<Vec<_>, _>>();
        let Ok(arquivos) = arquivos else {
            self.mostrar_erro("Um caminho de arquivo selecionado é inválido.", cx);
            return;
        };
        self.operar_conteudo(
            tipo,
            move |estado, id| async move {
                let resultado =
                    conteudo_local::importar_conteudo_local(id, tipo.into(), arquivos, &estado)
                        .await?;
                let quantidade = resultado.adicionados.len();
                if !resultado.erros.is_empty() {
                    return Ok(Some(format!(
                        "{quantidade} arquivo(s) importado(s). {}",
                        resultado.erros.join(
                            "
"
                        )
                    )));
                }
                Ok(None)
            },
            cx,
        );
    }

    fn confirmar_exclusao_conteudo(
        &mut self,
        tipo: &'static str,
        arquivo: String,
        nome: String,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pagina = self.pagina.clone();
        let resposta = janela.prompt(
            PromptLevel::Warning,
            "Excluir conteúdo da instância?",
            Some(&nome),
            &["Cancelar", "Excluir"],
            cx,
        );
        cx.spawn(async move |tela, cx| {
            if resposta.await == Ok(1) {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.pagina == pagina {
                        tela.editar_conteudo(tipo, arquivo, None, cx);
                    }
                });
            }
        })
        .detach();
    }

    fn editar_conteudo(
        &mut self,
        tipo: &'static str,
        arquivo: String,
        ativo: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        self.editar_arquivos(tipo, vec![arquivo], ativo, cx);
    }

    fn editar_arquivos(
        &mut self,
        tipo: &'static str,
        arquivos: Vec<String>,
        ativo: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        let projeto = busca::tipo_projeto(tipo);
        self.operar_conteudo(
            tipo,
            move |estado, id| async move {
                tokio::task::spawn_blocking(move || {
                    for arquivo in arquivos {
                        let resultado = if let Some(ativo) = ativo {
                            mods_conteudo::toggle_project_file_enabled(
                                id.clone(),
                                projeto.into(),
                                arquivo.clone(),
                                ativo,
                                &estado,
                            )
                            .map(|_| ())
                        } else {
                            mods_conteudo::remove_project_file(
                                id.clone(),
                                projeto.into(),
                                arquivo.clone(),
                                &estado,
                            )
                            .map(|_| ())
                        };
                        if let Err(erro) = resultado {
                            // Recarregar também quando parte do lote já foi aplicada.
                            return Ok(Some(format!("{arquivo} · {erro}")));
                        }
                    }
                    Ok(None)
                })
                .await
                .map_err(|e| e.to_string())?
            },
            cx,
        );
    }

    fn operar_conteudo<Fut>(
        &mut self,
        tipo: &'static str,
        operacao: impl FnOnce(LauncherState, String) -> Fut + Send + 'static,
        cx: &mut Context<Self>,
    ) where
        Fut: std::future::Future<Output = Result<Option<String>, String>> + Send + 'static,
    {
        let (Some(estado), Pagina::Instancia(id)) = (self.estado.clone(), self.pagina.clone())
        else {
            return;
        };
        if self.operacao.is_some() {
            self.mostrar_erro("Aguarde a operação em andamento.", cx);
            return;
        }
        self.operacao = Some("conteudo".into());
        let tarefa = self.runtime.spawn(operacao(estado, id.clone()));
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                match resultado {
                    Ok(mensagem) => {
                        if let Some(mensagem) = mensagem {
                            tela.erro = Some(mensagem);
                        }
                        tela.invalidar_categoria_conteudo(&id, tipo, cx);
                    }
                    Err(erro) => tela.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn invalidar_conteudo_modpack(&mut self) {
        if let Some(detalhe) = &mut self.detalhe {
            detalhe
                .cargas
                .retain(|aba, _| !matches!(aba, Aba::Conteudo(_) | Aba::Mundos | Aba::Servidores));
        }
    }

    fn invalidar_categoria_conteudo(
        &mut self,
        id: &str,
        tipo: &'static str,
        cx: &mut Context<Self>,
    ) {
        if !matches!(&self.pagina, Pagina::Instancia(atual) if atual == id) {
            return;
        }
        let Some(detalhe) = &mut self.detalhe else {
            return;
        };
        let aba = Aba::Conteudo(tipo);
        detalhe.cargas.remove(&aba);
        if detalhe.aba == aba {
            if let Some(marcados) = &mut detalhe.selecao {
                marcados.clear();
            }
            self.abrir_aba_instancia(aba, cx);
        }
    }
}

async fn consultar_detalhe(
    estado: &LauncherState,
    id: String,
    aba: Aba,
    progresso: crate::comandos::progresso_operacao::CanalProgresso,
) -> Result<Dados, String> {
    match aba {
        Aba::Modpack => Err("A aba do modpack usa o catálogo da origem.".into()),
        Aba::Conteudo(tipo) => {
            conteudo_instalado::obter_conteudo_instalado_detalhado(id, tipo.into(), estado)
                .await
                .map(|mut itens| {
                    let icones = itens
                        .iter_mut()
                        .filter_map(|i| {
                            let fonte = i.icon.take()?;
                            let imagem = super::assets::imagem_embutida(&fonte)?;
                            Some((i.file_name.clone(), imagem))
                        })
                        .collect();
                    Dados::Conteudo(tipo, itens.into(), icones)
                })
        }
        Aba::Mundos => instancia_sistema::get_worlds(id, estado, progresso)
            .await
            .map(Dados::Mundos),
        Aba::Servidores => instancia_sistema::get_servers(id, estado).map(Dados::Servidores),
        Aba::Configuracao => Ok(Dados::Configuracao),
        Aba::Logs => {
            let mut logs = logs_instancia::get_log_files(id, estado)?;
            logs.sort_by(|a, b| a.filename.cmp(&b.filename));
            logs.dedup_by(|a, b| a.filename == b.filename);
            Ok(Dados::Logs(logs))
        }
    }
}

pub(super) fn endereco_servidor(servidor: &ServerInfo) -> String {
    if servidor.port == 25565 {
        return servidor.address.clone();
    }
    if servidor.address.contains(':') && !servidor.address.starts_with('[') {
        return format!("[{}]:{}", servidor.address, servidor.port);
    }
    format!("{}:{}", servidor.address, servidor.port)
}
