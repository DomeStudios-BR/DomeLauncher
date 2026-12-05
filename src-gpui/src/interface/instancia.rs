use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, Div, ExternalPaths, InteractiveElement, IntoElement,
    ParentElement, PathPromptOptions, PromptLevel, SharedString, StatefulInteractiveElement,
    Styled, Window,
};

use crate::{
    aplicacao::{
        conteudo_instalado::{self, ConteudoInstaladoDetalhado},
        conteudo_local, mods_conteudo,
    },
    comandos::{
        instancia_sistema::{self, ServerInfo, WorldInfo},
        logs_instancia::{self, LogFile},
    },
    launcher::LauncherState,
};

use super::{
    biblioteca::versao,
    componentes::{acao, painel, texto_minecraft},
    Launcher, Pagina,
};

#[derive(Copy, Clone, PartialEq, Eq)]
enum Aba {
    Conteudo(&'static str),
    Mundos,
    Servidores,
    Configuracao,
    Logs,
}

enum Dados {
    Conteudo(&'static str, Vec<ConteudoInstaladoDetalhado>),
    Mundos(Vec<WorldInfo>),
    Servidores(Vec<ServerInfo>),
    Configuracao,
    Logs(Vec<LogFile>),
}

pub(super) struct Detalhe {
    aba: Aba,
    dados: Option<Result<Dados, String>>,
    log: Option<(String, Option<Result<String, String>>)>,
}

impl Launcher {
    pub(super) fn atualizar_detalhe(&mut self, cx: &mut Context<Self>) {
        self.detalhe = None;
        if matches!(self.pagina, Pagina::Instancia(_)) {
            self.abrir_aba_instancia(Aba::Conteudo("mods"), cx);
        }
    }

    fn abrir_aba_instancia(&mut self, aba: Aba, cx: &mut Context<Self>) {
        let (Some(estado), Pagina::Instancia(id)) = (self.estado.clone(), self.pagina.clone())
        else {
            return;
        };
        self.detalhe = Some(Detalhe {
            aba,
            dados: None,
            log: None,
        });
        if aba == Aba::Configuracao {
            if let Some(detalhe) = &mut self.detalhe {
                detalhe.dados = Some(Ok(Dados::Configuracao));
            }
            cx.notify();
            return;
        }

        let id_consulta = id.clone();
        let tarefa = self
            .runtime
            .spawn(async move { consultar_detalhe(&estado, id_consulta, aba).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                if tela.pagina == Pagina::Instancia(id) {
                    if let Some(detalhe) = &mut tela.detalhe {
                        if detalhe.aba == aba {
                            detalhe.dados = Some(resultado);
                            cx.notify();
                        }
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn detalhe_instancia(&self, id: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(instancia) = self.instancias.iter().find(|instancia| instancia.id == id) else {
            return div()
                .p_4()
                .child("Instância não encontrada")
                .into_any_element();
        };
        let abas = [
            (Aba::Conteudo("mods"), "Conteúdo"),
            (Aba::Mundos, "Mundos"),
            (Aba::Servidores, "Servidores"),
            (Aba::Configuracao, "Configuração"),
            (Aba::Logs, "Logs"),
        ];
        let aba_atual = self.detalhe.as_ref().map(|detalhe| detalhe.aba);
        let id = id.to_owned();
        div()
            .w_full()
            .max_w(px(1600.))
            .mx_auto()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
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
                            .text_sm()
                            .bg(if ativo { rgb(0x10b981) } else { rgb(0x0d0d0e) })
                            .text_color(if ativo {
                                rgb(0x000000)
                            } else {
                                rgba(0xffffffcc)
                            })
                            .on_click(
                                cx.listener(move |tela, _, _, cx| {
                                    tela.abrir_aba_instancia(aba, cx)
                                }),
                            )
                            .child(titulo)
                    })),
            )
            .when(matches!(aba_atual, Some(Aba::Conteudo(_))), |area| {
                area.child(
                    div().flex().gap_2().children(
                        [
                            ("mods", "Mods", "pacote"),
                            ("resourcepacks", "Resource Packs", "imagem"),
                            ("shaders", "Shaders", "brilho"),
                        ]
                        .into_iter()
                        .map(|(tipo, rotulo, icone)| {
                            acao(tipo, rotulo, icone)
                                .when(aba_atual == Some(Aba::Conteudo(tipo)), |botao| {
                                    botao.text_color(rgb(0x6ee7b7))
                                })
                                .on_click(cx.listener(move |tela, _, _, cx| {
                                    tela.abrir_aba_instancia(Aba::Conteudo(tipo), cx)
                                }))
                        }),
                    ),
                )
            })
            .child(
                match self
                    .detalhe
                    .as_ref()
                    .and_then(|detalhe| detalhe.dados.as_ref())
                {
                    Some(Ok(Dados::Conteudo(tipo, itens))) => {
                        self.conteudo_instancia(tipo, itens, cx).into_any_element()
                    }
                    Some(Ok(Dados::Mundos(mundos))) => listar(
                        mundos.iter().enumerate().map(|(indice, mundo)| {
                            let caminho = mundo.path.clone();
                            let id = id.clone();
                            linha(
                                mundo.name.clone(),
                                format!("{} · {}", mundo.game_mode, mundo.size_on_disk),
                            )
                            .child(
                                acao(("abrir-mundo", indice), "Abrir pasta", "pasta").on_click(
                                    cx.listener(move |tela, _, _, cx| {
                                        if let Some(estado) = &tela.estado {
                                            if let Err(erro) = instancia_sistema::abrir_pasta_mundo(
                                                id.clone(),
                                                caminho.clone(),
                                                estado,
                                            ) {
                                                tela.mostrar_erro(erro, cx);
                                            }
                                        }
                                    }),
                                ),
                            )
                        }),
                        "Nenhum mundo encontrado.",
                    )
                    .into_any_element(),
                    Some(Ok(Dados::Servidores(servidores))) => listar(
                        servidores.iter().enumerate().map(|(indice, servidor)| {
                            let endereco = endereco_servidor(servidor);
                            let id = id.clone();
                            linha(servidor.name.clone(), endereco.clone()).child(
                                acao(("jogar-servidor", indice), "JOGAR", "tocar").on_click(
                                    cx.listener(move |tela, _, _, cx| {
                                        if tela.execucoes.get(&id) == Some(&true) {
                                            tela.mostrar_erro(
                                                "Encerre a instância antes de trocar de servidor.",
                                                cx,
                                            );
                                        } else {
                                            tela.executar_jogo(
                                                id.clone(),
                                                Some(endereco.clone()),
                                                cx,
                                            );
                                        }
                                    }),
                                ),
                            )
                        }),
                        "Nenhum servidor adicionado.",
                    )
                    .into_any_element(),
                    Some(Ok(Dados::Configuracao)) => {
                        painel()
                            .p_4()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(self.imagem_instancia(instancia, 64.))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .child(texto_minecraft(instancia.name.clone(), 24.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgba(0xffffffb3))
                                            .child(versao(instancia)),
                                    ),
                            )
                            .child(acao("pasta-instancia", "Abrir pasta", "pasta").on_click(
                                cx.listener(move |tela, _, _, cx| tela.abrir_pasta(&id, cx)),
                            ))
                            .into_any_element()
                    }
                    Some(Ok(Dados::Logs(logs))) => self.logs(&id, logs, cx).into_any_element(),
                    Some(Err(erro)) => painel().p_4().child(erro.clone()).into_any_element(),
                    None => painel().p_4().child("Carregando…").into_any_element(),
                },
            )
            .into_any_element()
    }

    fn conteudo_instancia(
        &self,
        tipo: &'static str,
        itens: &[ConteudoInstaladoDetalhado],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .min_h(px(170.))
            .flex()
            .flex_col()
            .gap_3()
            .on_drop(cx.listener(move |tela, caminhos: &ExternalPaths, _, cx| {
                tela.importar_conteudo(tipo, caminhos.paths().to_vec(), cx);
            }))
            .child(div().flex().gap_2().child(
                acao("importar-conteudo", "Importar arquivos", "download").on_click(
                    cx.listener(move |tela, _, _, cx| tela.selecionar_conteudo(tipo, cx)),
                ),
            ))
            .child(listar(
                itens.iter().enumerate().map(|(indice, item)| {
                    let arquivo = item.file_name.clone();
                    let excluir = arquivo.clone();
                    let nome = item.name.clone();
                    let disponivel = item.enabled;
                    linha(
                        item.name.clone(),
                        format!("{} · {}", item.version, item.author),
                    )
                    .child(
                        acao(
                            ("alternar-conteudo", indice),
                            if disponivel { "Desativar" } else { "Ativar" },
                            "checagem",
                        )
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            tela.editar_conteudo(tipo, arquivo.clone(), Some(!disponivel), cx)
                        })),
                    )
                    .child(
                        acao(("excluir-conteudo", indice), "Excluir", "lixeira").on_click(
                            cx.listener(move |tela, _, janela, cx| {
                                tela.confirmar_exclusao_conteudo(
                                    tipo,
                                    excluir.clone(),
                                    nome.clone(),
                                    janela,
                                    cx,
                                );
                            }),
                        ),
                    )
                }),
                "Nenhum conteúdo instalado.",
            ))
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
        let projeto = match tipo {
            "mods" => "mod",
            "resourcepacks" => "resourcepack",
            "shaders" => "shader",
            _ => return,
        };
        self.operar_conteudo(
            tipo,
            move |estado, id| async move {
                tokio::task::spawn_blocking(move || {
                    if let Some(ativo) = ativo {
                        mods_conteudo::toggle_project_file_enabled(
                            id,
                            projeto.into(),
                            arquivo,
                            ativo,
                            &estado,
                        )?;
                    } else {
                        mods_conteudo::remove_project_file(id, projeto.into(), arquivo, &estado)?;
                    }
                    Ok(None)
                })
                .await
                .map_err(|erro| erro.to_string())?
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
                        if tela.pagina == Pagina::Instancia(id)
                            && tela
                                .detalhe
                                .as_ref()
                                .is_some_and(|detalhe| detalhe.aba == Aba::Conteudo(tipo))
                        {
                            tela.abrir_aba_instancia(Aba::Conteudo(tipo), cx);
                        }
                    }
                    Err(erro) => tela.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn logs(&self, id: &str, logs: &[LogFile], cx: &mut Context<Self>) -> impl IntoElement {
        let log = self
            .detalhe
            .as_ref()
            .and_then(|detalhe| detalhe.log.as_ref());
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(listar(
                logs.iter().enumerate().map(|(indice, log)| {
                    let arquivo = log.filename.clone();
                    let id = id.to_owned();
                    linha(arquivo.clone(), String::new()).child(
                        acao(("ler-log", indice), "Abrir", "arquivoTexto").on_click(cx.listener(
                            move |tela, _, _, cx| tela.abrir_log(id.clone(), arquivo.clone(), cx),
                        )),
                    )
                }),
                "Nenhum log encontrado.",
            ))
            .children(log.map(|(nome, corpo)| {
                painel().p_4().child(nome.clone()).child(
                    div()
                        .mt_2()
                        .font_family("monospace")
                        .text_xs()
                        .child(match corpo {
                            Some(Ok(texto)) | Some(Err(texto)) => texto.clone(),
                            None => "Carregando log…".into(),
                        }),
                )
            }))
    }

    fn abrir_log(&mut self, id: String, arquivo: String, cx: &mut Context<Self>) {
        let (Some(estado), Some(detalhe)) = (self.estado.clone(), &mut self.detalhe) else {
            return;
        };
        detalhe.log = Some((arquivo.clone(), None));
        let id_consulta = id.clone();
        let arquivo_consulta = arquivo.clone();
        let tarefa = self.runtime.spawn_blocking(move || {
            logs_instancia::get_log_content(id_consulta, arquivo_consulta, &estado)
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                if tela.pagina == Pagina::Instancia(id) {
                    if let Some((nome, corpo)) = tela
                        .detalhe
                        .as_mut()
                        .and_then(|detalhe| detalhe.log.as_mut())
                    {
                        if *nome == arquivo {
                            *corpo = Some(resultado);
                            cx.notify();
                        }
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }
}

async fn consultar_detalhe(estado: &LauncherState, id: String, aba: Aba) -> Result<Dados, String> {
    match aba {
        Aba::Conteudo(tipo) => {
            conteudo_instalado::obter_conteudo_instalado_detalhado(id, tipo.into(), estado)
                .await
                .map(|itens| Dados::Conteudo(tipo, itens))
        }
        Aba::Mundos => instancia_sistema::get_worlds(id, estado, None)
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

fn linha(titulo: String, descricao: String) -> Div {
    painel().p_3().flex().items_center().gap_3().child(
        div().flex_1().min_w_0().child(titulo).child(
            div()
                .text_xs()
                .text_color(rgba(0xffffffb3))
                .child(descricao),
        ),
    )
}

fn listar<I: IntoElement>(itens: impl Iterator<Item = I>, vazio: &'static str) -> Div {
    let mut itens = itens.peekable();
    if itens.peek().is_none() {
        return painel()
            .p_4()
            .text_color(rgba(0xffffffb3))
            .child(SharedString::from(vazio));
    }
    div().flex().flex_col().gap_2().children(itens)
}

fn endereco_servidor(servidor: &ServerInfo) -> String {
    if servidor.port == 25565 {
        return servidor.address.clone();
    }
    if servidor.address.contains(':') && !servidor.address.starts_with('[') {
        return format!("[{}]:{}", servidor.address, servidor.port);
    }
    format!("{}:{}", servidor.address, servidor.port)
}
