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

pub(super) mod dados;
mod tela;
mod troca_modpack;
use dados::{Metadados, Versao};
use troca_modpack::{AlvoModpack, Confirmacao};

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
    versao_inicial: Option<String>,
    pagina: usize,
    destino: Option<String>,
    alvo_modpack: Option<AlvoModpack>,
    confirmacao_modpack: Option<Confirmacao>,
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
            versao_inicial: None,
            pagina: 0,
            destino: None,
            alvo_modpack: None,
            confirmacao_modpack: None,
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

    fn atualizacao_disponivel(&self) -> bool {
        let Some(alvo) = &self.alvo_modpack else {
            return false;
        };
        versao_mais_nova(self.versoes(), self.versao.as_deref(), &alvo.versao)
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
    pub(super) fn escolher_versao_favorito(
        &mut self,
        projeto: ProjetoFavorito,
        cx: &mut Context<Self>,
    ) {
        self.navegar(Pagina::Projeto(Box::new(projeto)), cx);
        self.projeto.aba = Aba::Versoes;
        cx.notify();
    }

    pub(super) fn abrir_projeto_com_versao(
        &mut self,
        projeto: ProjetoFavorito,
        versao: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.navegar(Pagina::Projeto(Box::new(projeto)), cx);
        self.projeto.versao_inicial = versao;
    }

    pub(super) fn atualizar_projeto(&mut self, cx: &mut Context<Self>) {
        match self.pagina.clone() {
            Pagina::Projeto(projeto) => self.preparar_projeto(*projeto, None, cx),
            Pagina::VersaoModpack(id) => {
                if !self.preparar_projeto_modpack(&id, cx) {
                    self.limpar_projeto(cx);
                }
            }
            _ => self.limpar_projeto(cx),
        }
    }

    fn liberar_galeria(&mut self, cx: &mut Context<Self>) {
        if let Some(Ok(dados)) = &mut self.projeto.metadados {
            for foto in &mut dados.gallery {
                if let Some(imagem) = foto.imagem.take() {
                    cx.defer(move |app| app.drop_image(imagem, None));
                }
            }
        }
    }

    fn limpar_projeto(&mut self, cx: &mut Context<Self>) {
        self.liberar_galeria(cx);
        self.projeto.metadados = None;
        self.projeto.icone = None;
        self.projeto.versoes = None;
        self.projeto.changelog = None;
        self.projeto.relacionados = None;
        self.projeto.instalados = Vec::new();
        self.projeto.projeto = None;
        self.projeto.alvo_modpack = None;
        self.projeto.confirmacao_modpack = None;
        self.projeto.geracao += 1;
    }

    fn preparar_projeto(
        &mut self,
        projeto: ProjetoFavorito,
        alvo_modpack: Option<AlvoModpack>,
        cx: &mut Context<Self>,
    ) {
        self.liberar_galeria(cx);
        let destino = match self.anteriores.last() {
            Some(Pagina::BuscaInstancia(id)) => Some(id.clone()),
            _ => None,
        };
        let tela = &mut self.projeto;
        tela.geracao += 1;
        let geracao = tela.geracao;
        tela.projeto = Some(projeto.clone());
        tela.aba = Aba::Descricao;
        tela.versao_inicial = alvo_modpack.as_ref().map(|alvo| alvo.versao.clone());
        tela.alvo_modpack = alvo_modpack;
        tela.confirmacao_modpack = None;
        tela.metadados = None;
        tela.icone = None;
        tela.progresso = None;
        tela.destino = destino;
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
                .spawn(async move { assets::baixar_miniatura(&url, 192).await })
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
        let modpack = projeto.tipo == "modpack";
        tela.consulta_versoes += 1;
        let consulta = tela.consulta_versoes;
        let geracao = tela.geracao;
        let destino = tela.destino.clone();
        let alvo = tela.alvo_modpack.clone();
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
                async {
                    if let Some(alvo) = alvo {
                        (vec![alvo.versao.clone()], Some(alvo))
                    } else if modpack {
                        modpacks_do_projeto(&projeto, estado.as_ref())
                    } else {
                        (
                            buscar_instalados(&projeto, estado.as_ref(), instancia.as_ref()).await,
                            None,
                        )
                    }
                },
            )
        });
        cx.spawn(async move |tela, cx| {
            let (resultado, (instalados, alvo)) = tarefa
                .await
                .unwrap_or_else(|erro| (Err(erro.to_string()), Default::default()));
            let _ = tela.update(cx, |tela, cx| {
                if tela.projeto.geracao != geracao || tela.projeto.consulta_versoes != consulta {
                    return;
                }
                tela.projeto.versoes = Some(resultado);
                tela.projeto.instalados = instalados;
                let inicial = tela.projeto.versao_inicial.take();
                tela.projeto.alvo_modpack = alvo;
                let indice = tela
                    .projeto
                    .versoes()
                    .iter()
                    .position(|v| Some(&v.id) == inicial.as_ref())
                    .unwrap_or(0);
                tela.projeto.versao = tela.projeto.versoes().get(indice).map(|v| v.id.clone());
                tela.projeto.pagina = indice / VERSOES_POR_PAGINA;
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
        if self.projeto.aba != Aba::Galeria {
            self.liberar_galeria(cx);
        }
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
                let carregar = assets::carregador_miniaturas(self.runtime.clone(), 640);
                cx.spawn(async move |tela, cx| {
                    use futures::StreamExt;
                    let mut imagens = futures::stream::iter(imagens)
                        .map(carregar)
                        .buffer_unordered(2);
                    while let Some(resultado) = imagens.next().await {
                        let ativo = tela.update(cx, |tela, cx| {
                            if tela.projeto.geracao != geracao
                                || tela.projeto.consulta_aba != consulta
                                || tela.projeto.aba != Aba::Galeria
                            {
                                return false;
                            }
                            if let (Some(Ok(dados)), Ok((indice, Some(imagem)))) =
                                (&mut tela.projeto.metadados, resultado)
                            {
                                dados.gallery[indice].imagem = Some(imagem);
                                cx.notify();
                            }
                            true
                        });
                        if !matches!(ativo, Ok(true)) {
                            break;
                        }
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
                            dados::consultar_changelog(&projeto, versao).await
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
        self.instalar_projeto_com_confirmacao(None, cx);
    }

    fn instalar_projeto_com_confirmacao(
        &mut self,
        confirmada: Option<Confirmacao>,
        cx: &mut Context<Self>,
    ) {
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
        let alvo = self.projeto.alvo_modpack.clone();
        if alvo.as_ref().is_some_and(|alvo| alvo.versao == versao.id) {
            return;
        }
        let substituir = confirmada.is_some_and(|confirmacao| {
            Some(&confirmacao.alvo) == alvo.as_ref()
                && confirmacao.versao == versao.id
                && confirmacao.projeto == projeto.id
        });
        let Some(arquivo) = versao.arquivo(&projeto.tipo).cloned() else {
            return;
        };
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let destino = self.projeto.destino.clone();
        let instalacao_modpack = alvo.clone();
        let destino_verificado = destino
            .as_deref()
            .or_else(|| alvo.as_ref().map(|a| a.instancia.as_str()));
        if !modpack && destino.is_none() {
            self.projeto.aba = Aba::Versoes;
            cx.notify();
            return;
        }
        if destino_verificado.is_some_and(|id| estado.obter_pid_instancia(id).is_some()) {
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
        self.projeto.confirmacao_modpack = None;
        let confirmar_projeto = projeto.id.clone();
        let dome = projeto.source == "dome";
        let andamento = modpack.then(|| {
            self.iniciar_andamento(
                projeto.title.clone(),
                self.projeto.icone.clone(),
                if alvo.is_some() {
                    "Preparando atualização do modpack..."
                } else {
                    "Preparando instalação do modpack..."
                },
            )
        });
        let tarefa = self.runtime.spawn(async move {
            let progresso = Some(canal);
            if modpack {
                if projeto.source == "dome" {
                    return modpacks_dome::instalar_modpack_dome(
                        crate::dome_social::api_publica(),
                        projeto.id,
                        versao.id,
                        instalacao_modpack
                            .as_ref()
                            .map(|alvo| alvo.instancia.clone()),
                        substituir,
                        &estado,
                        progresso,
                    )
                    .await;
                }
                if let Some(alvo) = instalacao_modpack {
                    atualizacao_modpacks::trocar_versao_modpack_publico(
                        &estado,
                        alvo.instancia.clone(),
                        projeto.id,
                        versao.id,
                        projeto.source,
                        progresso,
                    )
                    .await?;
                    return Ok(alvo.instancia);
                }
                return atualizacao_modpacks::instalar_modpack_publico(
                    &estado, projeto, versao.id, None, progresso,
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
                    if let Some(id) = andamento {
                        tela.atualizar_andamento(id, progresso.clone(), cx);
                    }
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
                if let Some(id) = andamento {
                    if matches!(&resultado, Err(e) if dome && !substituir && e.starts_with("Arquivos locais foram alterados.\n") && tela.projeto.geracao == geracao) {
                        tela.remover_andamento(id);
                    } else {
                        tela.finalizar_andamento(
                            id,
                            resultado.clone().map(|_| "Modpack instalado".into()),
                            cx,
                        );
                    }
                }
                if let Ok(id) = &resultado {
                    if modpack {
                        tela.selecionada = Some(id.clone());
                        if let Some(info) = tela.modpacks_instalados.get_mut(id) {
                            info.version_id.clone_from(&marcador);
                        }
                    }
                    tela.recarregar_instancias(cx);
                }
                if tela.projeto.geracao == geracao {
                    if resultado.is_ok() && tela.projeto.consulta_versoes == consulta {
                        if modpack && tela.projeto.alvo_modpack.is_none() && tela.projeto.instalados.is_empty() {
                            if let Ok(id) = &resultado {
                                tela.projeto.alvo_modpack = Some(AlvoModpack { instancia: id.clone(), versao: marcador.clone() });
                            }
                        }
                        if let Some(alvo) = tela.projeto.alvo_modpack.as_mut() {
                            alvo.versao.clone_from(&marcador);
                            tela.projeto.instalados.clear();
                            tela.invalidar_conteudo_modpack();
                        }
                        tela.projeto.instalados.push(marcador.clone());
                        if tela.projeto.aba == Aba::Conteudo {
                            tela.carregar_aba_projeto(cx);
                        }
                    }
                    tela.projeto.progresso = None;
                    if let (Some(alvo), Err(erro)) = (alvo, &resultado) {
                        if let Some(conflitos) = erro
                            .strip_prefix("Arquivos locais foram alterados.\n")
                            .filter(|_| dome && !substituir)
                        {
                            tela.projeto.confirmacao_modpack = Some(Confirmacao {
                                alvo,
                                versao: marcador,
                                projeto: confirmar_projeto,
                                conflitos: conflitos.lines().map(str::to_owned).collect(),
                            });
                            cx.notify();
                            return;
                        }
                    }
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

fn modpacks_do_projeto(
    projeto: &ProjetoFavorito,
    estado: Option<&crate::launcher::LauncherState>,
) -> (Vec<String>, Option<AlvoModpack>) {
    let mut copias = Vec::new();
    for instancia in estado
        .and_then(|e| e.get_instances().ok())
        .unwrap_or_default()
    {
        if let Ok(Some(info)) = modpacks::ler_modpack_info(&instancia.path, true) {
            if info.source == projeto.source && info.project_id == projeto.id {
                copias.push(AlvoModpack {
                    instancia: instancia.id,
                    versao: info.version_id,
                });
            }
        }
    }
    let versoes = copias.iter().map(|a| a.versao.clone()).collect();
    // Com várias cópias, a Biblioteca permite escolher qual delas alterar.
    let alvo = if copias.len() == 1 {
        copias.pop()
    } else {
        None
    };
    (versoes, alvo)
}

async fn buscar_instalados(
    projeto: &ProjetoFavorito,
    estado: Option<&crate::launcher::LauncherState>,
    instancia: Option<&Instance>,
) -> Vec<String> {
    let Some(estado) = estado else { return vec![] };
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

fn versao_mais_nova(versoes: &[Versao], selecionada: Option<&str>, instalada: &str) -> bool {
    let indice = |id: &str| versoes.iter().position(|v| v.id == id);
    selecionada
        .and_then(indice)
        .zip(indice(instalada))
        .is_some_and(|(nova, atual)| nova < atual)
}

#[test]
fn distingue_atualizacao_de_versao_instalada_e_retrocesso() {
    let versoes: Vec<Versao> = serde_json::from_value(serde_json::json!([
        {"id":"nova","version_number":"1.1.0"},
        {"id":"local","version_number":"1.0.0"}
    ]))
    .unwrap();
    assert!(versao_mais_nova(&versoes, Some("nova"), "local"));
    assert!(!versao_mais_nova(&versoes, Some("local"), "local"));
    assert!(!versao_mais_nova(&versoes, Some("local"), "nova"));
    assert!(!versao_mais_nova(&versoes, Some("nova"), "desconhecida"));
}
