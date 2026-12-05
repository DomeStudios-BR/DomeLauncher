use std::sync::Arc;

use gpui::{AppContext, Context, Entity, Image, Window};
use gpui_component::input::{InputEvent, InputState};

use crate::{
    aplicacao::{conteudo_instalado, mods_conteudo},
    comandos::{
        atualizacao_modpacks, modpacks,
        progresso_operacao::ProgressoOperacao,
        projetos_conteudo::{self, ConteudoRelacionado},
        social_launcher::modpacks_dome,
    },
    favoritos::ProjetoFavorito,
    launcher::{Instance, ModInfo, ModPlatform},
};

use super::{assets, Launcher, Pagina};

mod dados;
mod tela;
use dados::{Metadados, Versao};

const VERSOES_POR_PAGINA: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Aba {
    Descricao,
    Versoes,
    Galeria,
    Changelog,
    Conteudo,
}

pub(super) struct TelaProjeto {
    filtro: Entity<InputState>,
    geracao: u64,
    consulta_versoes: u64,
    consulta_aba: u64,
    projeto: Option<ProjetoFavorito>,
    aba: Aba,
    metadados: Option<Result<Metadados, String>>,
    icone: Option<Arc<Image>>,
    versoes: Option<Result<Vec<Versao>, String>>,
    versao: Option<String>,
    pagina: usize,
    destino: Option<String>,
    changelog: Option<Result<String, String>>,
    relacionados: Option<Result<Vec<ConteudoRelacionado>, String>>,
    instalados: Vec<String>,
    progresso: Option<ProgressoOperacao>,
    instalacao: Option<Result<(), String>>,
}

impl TelaProjeto {
    pub fn nova(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        let filtro = cx.new(|cx| InputState::new(janela, cx).placeholder("Pesquisar instância..."));
        cx.subscribe(&filtro, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self {
            filtro,
            geracao: 0,
            consulta_versoes: 0,
            consulta_aba: 0,
            projeto: None,
            aba: Aba::Descricao,
            metadados: None,
            icone: None,
            versoes: None,
            versao: None,
            pagina: 0,
            destino: None,
            changelog: None,
            relacionados: None,
            instalados: vec![],
            progresso: None,
            instalacao: None,
        }
    }

    fn versoes(&self) -> &[Versao] {
        self.versoes
            .as_ref()
            .and_then(|lista| lista.as_ref().ok())
            .map_or(&[], Vec::as_slice)
    }

    fn selecionada(&self) -> Option<&Versao> {
        let id = self.versao.as_deref()?;
        self.versoes().iter().find(|versao| versao.id == id)
    }

    fn instalada(&self, versao: &Versao, tipo: &str) -> bool {
        if tipo == "modpack" {
            return self.instalados.contains(&versao.id);
        }
        versao
            .arquivo(tipo)
            .is_some_and(|arquivo| self.instalados.contains(&arquivo.filename))
    }
}

impl Launcher {
    pub(super) fn atualizar_projeto(&mut self, cx: &mut Context<Self>) {
        let Pagina::Projeto(referencia) = &self.pagina else {
            self.projeto.projeto = None;
            self.projeto.geracao += 1;
            return;
        };
        let projeto = (**referencia).clone();
        let tela = &mut self.projeto;
        tela.geracao += 1;
        let geracao = tela.geracao;
        tela.projeto = Some(projeto.clone());
        tela.aba = Aba::Descricao;
        tela.metadados = None;
        tela.icone = None;
        tela.progresso = None;
        tela.destino = None;
        tela.instalacao = None;
        let tarefa = self
            .runtime
            .spawn(async move { dados::consultar_metadados(&projeto).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let contexto = tela
                .update(cx, |tela, cx| {
                    if tela.projeto.geracao != geracao {
                        return None;
                    }
                    let projeto = tela.projeto.projeto.as_mut()?;
                    if let Ok(ref dados) = resultado {
                        dados.aplicar(projeto);
                    }
                    let icone = projeto.icon_url.clone();
                    tela.projeto.metadados = Some(resultado);
                    if tela.projeto.aba == Aba::Galeria {
                        tela.carregar_aba_projeto(cx);
                    }
                    cx.notify();
                    Some((tela.runtime.clone(), icone))
                })
                .ok()
                .flatten();
            let Some((runtime, url)) = contexto else {
                return;
            };
            let imagem = runtime
                .spawn(async move { assets::baixar_imagem(&url).await })
                .await
                .ok()
                .flatten();
            let _ = tela.update(cx, |tela, cx| {
                if tela.projeto.geracao == geracao {
                    tela.projeto.icone = imagem;
                    cx.notify();
                }
            });
        })
        .detach();
        self.consultar_versoes_projeto(cx);
    }

    fn consultar_versoes_projeto(&mut self, cx: &mut Context<Self>) {
        let tela = &mut self.projeto;
        let Some(projeto) = tela.projeto.clone() else {
            return;
        };
        tela.consulta_versoes += 1;
        let consulta = tela.consulta_versoes;
        let geracao = tela.geracao;
        let destino = tela.destino.clone();
        let instancia = self
            .instancias
            .iter()
            .find(|i| Some(&i.id) == destino.as_ref())
            .cloned();
        let estado = self.estado.clone();
        tela.versoes = None;
        tela.versao = None;
        tela.changelog = None;
        tela.relacionados = None;
        tela.pagina = 0;
        tela.instalados.clear();
        let tarefa = self.runtime.spawn(async move {
            tokio::join!(
                dados::consultar_versoes(&projeto, instancia.as_ref()),
                buscar_instalados(&projeto, estado.as_ref(), instancia.as_ref()),
            )
        });
        cx.spawn(async move |tela, cx| {
            let (resultado, instalados) = tarefa
                .await
                .unwrap_or_else(|erro| (Err(erro.to_string()), Vec::new()));
            let _ = tela.update(cx, |tela, cx| {
                if tela.projeto.geracao != geracao || tela.projeto.consulta_versoes != consulta {
                    return;
                }
                tela.projeto.versoes = Some(resultado);
                tela.projeto.instalados = instalados;
                tela.projeto.versao = tela.projeto.versoes().first().map(|v| v.id.clone());
                if matches!(tela.projeto.aba, Aba::Changelog | Aba::Conteudo) {
                    tela.carregar_aba_projeto(cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn carregar_aba_projeto(&mut self, cx: &mut Context<Self>) {
        let tela = &mut self.projeto;
        let Some(projeto) = tela.projeto.clone() else {
            return;
        };
        tela.consulta_aba += 1;
        let consulta = tela.consulta_aba;
        let geracao = tela.geracao;
        match tela.aba {
            Aba::Galeria => {
                let Some(Ok(metadados)) = &tela.metadados else {
                    return;
                };
                let imagens: Vec<_> = metadados
                    .gallery
                    .iter()
                    .enumerate()
                    .filter(|(_, imagem)| imagem.imagem.is_none())
                    .map(|(indice, imagem)| (indice, imagem.url.clone()))
                    .collect();
                let executor = self.runtime.clone();
                cx.spawn(async move |tela, cx| {
                    use futures::StreamExt;
                    let mut imagens = futures::stream::iter(imagens)
                        .map(|(indice, url)| {
                            executor
                                .spawn(async move { (indice, assets::baixar_imagem(&url).await) })
                        })
                        .buffer_unordered(4);
                    while let Some(Ok((indice, imagem))) = imagens.next().await {
                        let _ = tela.update(cx, |tela, cx| {
                            if tela.projeto.geracao == geracao {
                                if let Some(Ok(metadados)) = &mut tela.projeto.metadados {
                                    metadados.gallery[indice].imagem = imagem;
                                    cx.notify();
                                }
                            }
                        });
                    }
                })
                .detach();
            }
            Aba::Changelog | Aba::Conteudo => {
                let Some(versao) = tela.selecionada().cloned() else {
                    return;
                };
                let aba = tela.aba;
                tela.changelog = None;
                tela.relacionados = None;
                let executor = self.runtime.clone();
                cx.spawn(async move |tela, cx| {
                    if aba == Aba::Changelog {
                        let tarefa = executor.spawn(async move {
                            if projeto.source == "curseforge" {
                                mods_conteudo::obter_changelog_versao_curseforge(
                                    projeto.id, versao.id,
                                )
                                .await
                            } else {
                                Ok(versao.changelog.unwrap_or_default())
                            }
                            .map(|conteudo| dados::html_projeto(&projeto.source, &conteudo))
                        });
                        let resultado = tarefa
                            .await
                            .map_err(|erro| erro.to_string())
                            .and_then(|r| r);
                        let _ = tela.update(cx, |tela, cx| {
                            if tela.projeto.geracao == geracao
                                && tela.projeto.consulta_aba == consulta
                            {
                                tela.projeto.changelog = Some(resultado);
                                cx.notify();
                            }
                        });
                    } else {
                        let tarefa =
                            executor.spawn(projetos_conteudo::listar_conteudos_versao_projeto(
                                projeto.source,
                                projeto.id,
                                Some(versao.id),
                                projeto.tipo,
                            ));
                        let resultado = tarefa
                            .await
                            .map_err(|erro| erro.to_string())
                            .and_then(|r| r);
                        let _ = tela.update(cx, |tela, cx| {
                            if tela.projeto.geracao == geracao
                                && tela.projeto.consulta_aba == consulta
                            {
                                tela.projeto.relacionados = Some(resultado);
                                cx.notify();
                            }
                        });
                    }
                })
                .detach();
            }
            _ => {}
        }
    }

    fn instalar_projeto(&mut self, cx: &mut Context<Self>) {
        if self.operacao.is_some() {
            return;
        }
        let Some(projeto) = self.projeto.projeto.clone() else {
            return;
        };
        let modpack = projeto.tipo == "modpack";
        if modpack && self.conta.is_none() {
            self.abrir_login(cx);
            return;
        }
        let Some(versao) = self.projeto.selecionada().cloned() else {
            return;
        };
        let Some(arquivo) = versao.arquivo(&projeto.tipo).cloned() else {
            return;
        };
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let destino = self.projeto.destino.clone();
        if !modpack && destino.is_none() {
            self.projeto.aba = Aba::Versoes;
            cx.notify();
            return;
        }
        if destino
            .as_ref()
            .is_some_and(|id| estado.obter_pid_instancia(id).is_some())
        {
            self.projeto.instalacao = Some(Err("Feche o jogo antes de instalar conteúdo.".into()));
            cx.notify();
            return;
        }
        let geracao = self.projeto.geracao;
        let consulta = self.projeto.consulta_versoes;
        let marcador = if modpack {
            versao.id.clone()
        } else {
            arquivo.filename.clone()
        };
        let (canal, mut progresso) = tokio::sync::mpsc::unbounded_channel();
        self.operacao = Some("instalar-projeto".into());
        self.projeto.instalacao = None;
        let tarefa = self.runtime.spawn(async move {
            let progresso = Some(canal);
            if modpack {
                if projeto.source == "dome" {
                    return modpacks_dome::instalar_modpack_dome(
                        crate::dome_social::api_publica(),
                        projeto.id,
                        versao.id,
                        None,
                        false,
                        &estado,
                        progresso,
                    )
                    .await;
                }
                return atualizacao_modpacks::instalar_modpack_publico(
                    &estado, projeto, versao.id, progresso,
                )
                .await;
            }
            let destino = destino.ok_or("Selecione uma instância para continuar.")?;
            if projeto.tipo == "mod" {
                let platform = if projeto.source == "modrinth" {
                    ModPlatform::Modrinth
                } else {
                    ModPlatform::CurseForge
                };
                return mods_conteudo::install_mod(
                    destino,
                    ModInfo {
                        id: projeto.id,
                        name: projeto.title,
                        description: projeto.description,
                        author: projeto.author,
                        version: versao.version_number,
                        download_url: arquivo.url,
                        file_name: arquivo.filename,
                        platform,
                        dependencies: vec![],
                        version_id: Some(versao.id),
                    },
                    &estado,
                    progresso,
                )
                .await;
            }
            mods_conteudo::install_project_file(
                destino,
                projeto.tipo,
                arquivo.url,
                arquivo.filename,
                &estado,
                progresso,
            )
            .await
        });
        cx.spawn(async move |tela, cx| {
            while let Some(progresso) = progresso.recv().await {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.projeto.geracao == geracao
                        && tela.operacao.as_deref() == Some("instalar-projeto")
                    {
                        tela.projeto.progresso = Some(progresso);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                if let Ok(id) = &resultado {
                    if modpack {
                        tela.selecionada = Some(id.clone());
                    }
                    tela.recarregar_instancias(cx);
                }
                if tela.projeto.geracao == geracao {
                    if resultado.is_ok() && tela.projeto.consulta_versoes == consulta {
                        tela.projeto.instalados.push(marcador);
                    }
                    tela.projeto.progresso = None;
                    tela.projeto.instalacao = Some(resultado.map(|_| ()));
                } else if let Err(erro) = resultado {
                    tela.mostrar_erro(erro, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

async fn buscar_instalados(
    projeto: &ProjetoFavorito,
    estado: Option<&crate::launcher::LauncherState>,
    instancia: Option<&Instance>,
) -> Vec<String> {
    let Some(estado) = estado else { return vec![] };
    if projeto.tipo == "modpack" {
        let Ok(instancias) = estado.get_instances() else {
            return vec![];
        };
        let mut versoes = Vec::new();
        for instancia in instancias {
            if let Ok(Some(info)) =
                modpacks::get_modpack_info(estado, instancia.id, Some(true)).await
            {
                if info.source == projeto.source && info.project_id == projeto.id {
                    versoes.push(info.version_id);
                }
            }
        }
        return versoes;
    }
    let Some(instancia) = instancia else {
        return vec![];
    };
    let tipo = match projeto.tipo.as_str() {
        "mod" => "mods",
        "resourcepack" => "resourcepacks",
        "shader" => "shaders",
        _ => return vec![],
    };
    conteudo_instalado::obter_conteudo_instalado_detalhado(
        instancia.id.clone(),
        tipo.into(),
        estado,
    )
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|item| item.file_name)
    .collect()
}

pub(super) use tela::formatar_total;

pub(super) fn formatar_descricao_projeto(corpo: &str) -> String {
    dados::html_projeto("dome", corpo)
}
