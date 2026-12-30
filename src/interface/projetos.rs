use std::collections::HashSet;

use gpui::{AppContext, Context, Entity, PathPromptOptions, Window};
use gpui_component::input::{InputEvent, InputState};
use serde_json::{json, Value};

use crate::comandos::social_launcher::{self, pacotes_sociais::PreviaSocial};

use super::{
    assets,
    editor_icone::{imagem_data_url, Destino},
    Launcher, Pagina,
};

mod dados;
mod descricao;
mod tela;
use dados::{
    Apresentacao, Conteudo, Decisao, EstadoProjeto, ListaProjetos, NovaVersao, Projeto, Versao,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Aba {
    #[default]
    Projetos,
    Moderacao,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Etapa {
    Conteudo,
    Informacoes,
    Versao,
    Revisao,
    Versoes,
    Configuracoes,
}

impl Etapa {
    const CRIACAO: [Self; 4] = [
        Self::Conteudo,
        Self::Informacoes,
        Self::Versao,
        Self::Revisao,
    ];
    const GESTAO: [Self; 3] = [Self::Informacoes, Self::Versoes, Self::Configuracoes];

    fn titulo(self) -> &'static str {
        match self {
            Self::Conteudo => "Conteúdo",
            Self::Informacoes => "Informações",
            Self::Versao => "Versão",
            Self::Revisao => "Revisão",
            Self::Versoes => "Versões",
            Self::Configuracoes => "Configurações",
        }
    }
}

type Campo = Entity<InputState>;

fn campo(
    valor: impl Into<gpui::SharedString>,
    linhas: Option<usize>,
    janela: &mut Window,
    cx: &mut Context<Launcher>,
) -> Campo {
    let valor = valor.into();
    cx.new(|cx| {
        let mut campo = InputState::new(janela, cx);
        if let Some(linhas) = linhas {
            campo = campo.multi_line(true).rows(linhas);
        }
        campo.set_value(valor, janela, cx);
        campo
    })
}

struct Editor {
    etapa: Etapa,
    projeto: Option<Projeto>,
    nome: Campo,
    resumo: Campo,
    corpo: Entity<descricao::Visual>,
    numero: Campo,
    notas: Campo,
    busca_instancia: Campo,
    foto: Option<String>,
    foto_pendente: bool,
    previa_foto: Option<std::sync::Arc<gpui::Image>>,
    conteudo: Option<Conteudo>,
    previa: Option<Result<PreviaSocial, String>>,
    consulta_conteudo: u64,
    arquivos_abertos: bool,
    pastas_abertas: HashSet<String>,
    selecionados: HashSet<String>,
    canal: &'static str,
    versoes: Option<Result<Vec<Versao>, String>>,
    nova_versao: bool,
    previa_descricao: bool,
    link_descricao: Option<(Campo, std::ops::Range<usize>)>,
    anexando: bool,
}

impl Editor {
    fn etapas(&self) -> &'static [Etapa] {
        if self.projeto.is_some() {
            &Etapa::GESTAO
        } else {
            &Etapa::CRIACAO
        }
    }

    fn apresentacao(&self, cx: &Context<Launcher>) -> Result<Apresentacao, String> {
        let nome = self.nome.read(cx).value().trim().to_owned();
        let descricao = self.resumo.read(cx).value().trim().to_owned();
        dados::validar_nome_resumo(&nome, &descricao)?;
        if self.foto_pendente {
            return Err("Aguarde a preparação da foto.".into());
        }
        Ok(Apresentacao {
            nome,
            descricao,
            corpo: self.corpo.read(cx).value().to_string(),
            foto: self.foto.clone(),
        })
    }

    fn validar_conteudo(&self) -> Result<Conteudo, String> {
        match &self.conteudo {
            Some(Conteudo::Arquivo(arquivo)) => Ok(Conteudo::Arquivo(arquivo.clone())),
            Some(Conteudo::Instancia(id)) => {
                self.previa
                    .as_ref()
                    .ok_or("Aguarde a leitura dos arquivos da instância.")?
                    .as_ref()
                    .map_err(Clone::clone)?;
                if self.selecionados.is_empty() {
                    return Err("Selecione os arquivos ou pastas que deseja publicar.".into());
                }
                Ok(Conteudo::Instancia(id.clone()))
            }
            None => Err("Selecione uma instância ou um arquivo .dome.".into()),
        }
    }

    fn nova_versao(&self, cx: &Context<Launcher>) -> Result<NovaVersao, String> {
        let conteudo = self.validar_conteudo()?;
        let numero = self.numero.read(cx).value().trim().to_owned();
        if !(1..=32).contains(&numero.len())
            || !numero
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
        {
            return Err("Informe um número de versão válido.".into());
        }
        Ok(NovaVersao {
            conteudo,
            numero,
            notas: self.notas.read(cx).value().to_string(),
            canal: self.canal,
            arquivos: self.selecionados.iter().cloned().collect(),
        })
    }
}

#[derive(Clone)]
struct OpcaoPacote(Option<dados::Vinculo>, gpui::SharedString);

impl gpui_component::select::SelectItem for OpcaoPacote {
    type Value = Option<dados::Vinculo>;
    fn title(&self) -> gpui::SharedString {
        self.1.clone()
    }
    fn value(&self) -> &Self::Value {
        &self.0
    }
}

struct EditorServidor {
    pacote: Entity<gpui_component::select::SelectState<Vec<OpcaoPacote>>>,
    id: Option<String>,
    nome: Campo,
    resumo: Campo,
    endereco: Campo,
}

#[derive(Clone)]
struct Confirmacao {
    titulo: String,
    descricao: String,
    acao: &'static str,
    projeto_id: String,
    dados: Option<Value>,
    aviso: String,
}

struct Moderar {
    projeto: Projeto,
    decisao: Decisao,
    nota: Option<Campo>,
}

pub(super) struct TelaProjetos {
    aba: Aba,
    busca: Campo,
    filtro_estado: Option<EstadoProjeto>,
    perfil: Option<String>,
    lista: Option<Result<ListaProjetos, String>>,
    instancias: Vec<String>,
    editor: Option<Editor>,
    servidor: Option<EditorServidor>,
    moderar: Option<Moderar>,
    menu: Option<String>,
    detalhes: Option<String>,
    versao_revisada: Option<String>,
    inventario: Option<Result<Vec<String>, String>>,
    confirmacao: Option<Confirmacao>,
    modal: bool,
    pub(super) ocupado: bool,
    aviso: Option<String>,
    erro: Option<String>,
    consulta: u64,
    sessao: u64,
    edicao: u64,
}

impl TelaProjetos {
    pub fn nova(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        let busca = cx.new(|cx| {
            InputState::new(janela, cx).placeholder("Buscar por nome, autor ou endereço…")
        });
        observar_busca(&busca, cx);
        Self {
            busca,
            aba: Aba::Projetos,
            filtro_estado: None,
            perfil: None,
            lista: None,
            instancias: vec![],
            editor: None,
            servidor: None,
            moderar: None,
            menu: None,
            detalhes: None,
            versao_revisada: None,
            inventario: None,
            confirmacao: None,
            modal: false,
            ocupado: false,
            aviso: None,
            erro: None,
            consulta: 0,
            sessao: 0,
            edicao: 0,
        }
    }

    fn limpar_editor(&mut self) {
        self.editor = None;
        self.servidor = None;
        self.moderar = None;
        self.confirmacao = None;
        self.menu = None;
        self.detalhes = None;
        self.versao_revisada = None;
        self.inventario = None;
        self.modal = false;
        self.edicao += 1;
    }

    fn permitido(&self) -> bool {
        self.lista
            .as_ref()
            .and_then(|l| l.as_ref().ok())
            .is_some_and(|lista| lista.permitido)
    }
}

fn observar_busca(campo: &Campo, cx: &mut Context<Launcher>) {
    cx.subscribe(campo, |_, _, evento, cx| {
        if matches!(evento, InputEvent::Change) {
            cx.notify();
        }
    })
    .detach();
}

impl Launcher {
    pub(super) fn atualizar_pagina_projetos(&mut self, cx: &mut Context<Self>) {
        if !self.projetos.ocupado {
            self.limpar_editor_projetos();
        }
        if self.pagina == Pagina::Projetos {
            self.carregar_projetos(cx);
        }
    }

    pub(super) fn atualizar_sessao_projetos(&mut self, cx: &mut Context<Self>) {
        let perfil = self
            .social_dome
            .perfil
            .as_ref()
            .map(|p| p.perfil_id.clone());
        if self.projetos.perfil == perfil {
            return;
        }
        let tela = &mut self.projetos;
        tela.perfil = perfil;
        tela.sessao += 1;
        tela.consulta += 1;
        tela.lista = None;
        tela.aba = Aba::Projetos;
        tela.instancias.clear();
        tela.ocupado = false;
        tela.erro = None;
        tela.aviso = None;
        self.limpar_editor_projetos();
        self.carregar_projetos(cx);
    }

    fn carregar_projetos(&mut self, cx: &mut Context<Self>) {
        let Some(perfil) = self.projetos.perfil.clone() else {
            return;
        };
        self.projetos.detalhes = None;
        self.projetos.versao_revisada = None;
        self.projetos.inventario = None;
        self.projetos.consulta += 1;
        let consulta = self.projetos.consulta;
        let servico = self.social_dome.servico.clone();
        let estado = self.estado.clone();
        let tarefa = self.runtime.spawn(async move {
            servico.token().await?;
            let lista: ListaProjetos = dados::consultar("projetos", None, None).await?;
            if lista.perfil_id != perfil {
                return Err("O perfil Dome mudou durante a consulta.".to_owned());
            }
            let instancias = match estado {
                Some(estado) => dados::instancias_publicaveis(&estado).await?,
                None => vec![],
            };
            Ok((lista, instancias))
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let Ok(contexto) = tela.update(cx, |tela, cx| {
                if tela.projetos.consulta != consulta {
                    return None;
                }
                match resultado {
                    Ok((lista, instancias)) => {
                        if !lista.pode_moderar && tela.projetos.aba == Aba::Moderacao {
                            tela.projetos.aba = Aba::Projetos;
                        }
                        let imagens: Vec<_> = lista
                            .projetos
                            .iter()
                            .filter(|p| !p.foto.is_empty())
                            .map(|p| (p.id.clone(), p.foto.clone()))
                            .collect();
                        if let Some(projeto) = tela
                            .projetos
                            .editor
                            .as_mut()
                            .and_then(|editor| editor.projeto.as_mut())
                        {
                            if let Some(atual) =
                                lista.projetos.iter().find(|atual| atual.id == projeto.id)
                            {
                                *projeto = atual.clone();
                            }
                        }
                        tela.projetos.lista = Some(Ok(lista));
                        tela.projetos.instancias = instancias;
                        cx.notify();
                        Some((tela.runtime.clone(), imagens))
                    }
                    Err(erro) => {
                        tela.projetos.lista = Some(Err(erro));
                        cx.notify();
                        None
                    }
                }
            }) else {
                return;
            };
            let Some((runtime, imagens)) = contexto else {
                return;
            };
            use futures::StreamExt;
            let mut imagens = futures::stream::iter(imagens)
                .map(|(id, url)| {
                    runtime.spawn(async move { (id, assets::imagem_instancia(&url).await) })
                })
                .buffer_unordered(6);
            while let Some(Ok((id, Some(imagem)))) = imagens.next().await {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.projetos.consulta != consulta {
                        return;
                    }
                    if let Some(Ok(lista)) = tela.projetos.lista.as_mut() {
                        if let Some(projeto) = lista.projetos.iter_mut().find(|p| p.id == id) {
                            projeto.imagem = Some(imagem);
                            cx.notify();
                        }
                    }
                });
            }
        })
        .detach();
    }

    fn abrir_editor_projeto(
        &mut self,
        projeto: Option<Projeto>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let obter =
            |atributo: fn(&Projeto) -> &str| projeto.as_ref().map_or("", atributo).to_owned();
        let busca_instancia = campo("", None, janela, cx);
        observar_busca(&busca_instancia, cx);
        let editor = Editor {
            etapa: if projeto.is_some() {
                Etapa::Informacoes
            } else {
                Etapa::Conteudo
            },
            nome: campo(obter(|p| &p.nome), None, janela, cx),
            resumo: campo(obter(|p| &p.descricao), None, janela, cx),
            corpo: cx.new(|cx| descricao::Visual::novo(obter(|p| &p.corpo), cx)),
            numero: campo(
                if projeto.is_some() { "" } else { "1.0.0" },
                None,
                janela,
                cx,
            ),
            notas: campo("", Some(4), janela, cx),
            foto: None,
            foto_pendente: false,
            previa_foto: projeto.as_ref().and_then(|p| p.imagem.clone()),
            busca_instancia,
            projeto,
            conteudo: None,
            previa: None,
            consulta_conteudo: 0,
            arquivos_abertos: false,
            pastas_abertas: HashSet::new(),
            selecionados: HashSet::new(),
            canal: "release",
            versoes: None,
            nova_versao: false,
            previa_descricao: false,
            link_descricao: None,
            anexando: false,
        };
        self.projetos.edicao += 1;
        self.projetos.editor = Some(editor);
        self.projetos.erro = None;
        self.projetos.aviso = None;
        self.carregar_versoes_projeto_dome(cx);
        cx.notify();
    }

    fn carregar_versoes_projeto_dome(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self
            .projetos
            .editor
            .as_ref()
            .and_then(|e| e.projeto.as_ref())
            .map(|p| p.id.clone())
        else {
            return;
        };
        let edicao = self.projetos.edicao;
        let servico = self.social_dome.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            servico.token().await?;
            dados::consultar("minhas-versoes", Some(id), None).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                if tela.projetos.edicao == edicao {
                    if let Some(editor) = tela.projetos.editor.as_mut() {
                        editor.versoes = Some(resultado);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(super) fn pode_publicar_instancia(&self, id: &str) -> bool {
        self.projetos.instancias.iter().any(|atual| atual == id)
    }

    pub(super) fn publicar_instancia_biblioteca(
        &mut self,
        id: &str,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.projetos.permitido() || self.projetos.ocupado || !self.pode_publicar_instancia(id)
        {
            return;
        }
        self.menu_instancia = false;
        self.projetos.modal = true;
        self.abrir_editor_projeto(None, janela, cx);
        self.selecionar_instancia_modpack(id, janela, cx);
    }

    fn selecionar_instancia_modpack(
        &mut self,
        id: &str,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(editor), Some(estado), Some(instancia)) = (
            self.projetos.editor.as_mut(),
            self.estado.clone(),
            self.instancias.iter().find(|i| i.id == id),
        ) else {
            return;
        };
        if self.projetos.ocupado {
            return;
        }
        let id = id.to_owned();
        let foto = if editor.projeto.is_none() {
            editor.nome.update(cx, |campo, cx| {
                campo.set_value(instancia.name.clone(), janela, cx)
            });
            editor.previa_foto = None;
            editor.foto = None;
            instancia.icon.clone()
        } else {
            None
        };
        editor.conteudo = Some(Conteudo::Instancia(id.clone()));
        editor.previa = None;
        editor.selecionados.clear();
        editor.foto_pendente = foto.is_some();
        editor.consulta_conteudo += 1;
        let consulta = editor.consulta_conteudo;
        let edicao = self.projetos.edicao;
        let tarefa = self.runtime.spawn(async move {
            let previa = social_launcher::obter_previa_pacote_social(id, &estado);
            let foto = async {
                match foto {
                    Some(fonte) => Some(dados::reutilizar_foto(&fonte).await),
                    None => None,
                }
            };
            tokio::join!(previa, foto)
        });
        cx.spawn(async move |tela, cx| {
            let (previa, foto) = tarefa
                .await
                .unwrap_or_else(|erro| (Err(erro.to_string()), None));
            let _ = tela.update(cx, |tela, cx| {
                if tela.projetos.edicao != edicao {
                    return;
                }
                let Some(editor) = tela.projetos.editor.as_mut() else {
                    return;
                };
                if editor.consulta_conteudo != consulta {
                    return;
                }
                if let Ok(lista) = &previa {
                    editor.selecionados = lista
                        .arquivos
                        .iter()
                        .filter(|a| !a.configuracao && dados::caminho_publicavel(&a.caminho))
                        .map(|a| a.caminho.clone())
                        .collect();
                }
                editor.previa = Some(previa);
                if editor.foto_pendente {
                    editor.foto_pendente = false;
                    match foto {
                        Some(Ok(foto)) => {
                            editor.previa_foto = imagem_data_url(&foto);
                            editor.foto = Some(foto);
                        }
                        Some(Err(erro)) => tela.projetos.erro = Some(erro),
                        None => {}
                    }
                }
                cx.notify();
            });
        })
        .detach();
        self.projetos.erro = None;
        cx.notify();
    }

    fn anexar_modpack(&mut self, cx: &mut Context<Self>) {
        let edicao = self.projetos.edicao;
        let arquivos = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Escolher modpack Dome".into()),
        });
        cx.spawn(async move |tela, cx| {
            let Ok(Ok(Some(caminhos))) = arquivos.await else {
                return;
            };
            let Some(caminho) = caminhos.first() else {
                return;
            };
            let _ = tela.update(cx, |tela, cx| {
                if tela.projetos.edicao != edicao || tela.projetos.ocupado {
                    return;
                }
                let Some(editor) = tela.projetos.editor.as_mut() else {
                    return;
                };
                if caminho.extension().and_then(|ext| ext.to_str()) != Some("dome") {
                    tela.projetos.erro = Some("Selecione um arquivo .dome.".into());
                } else {
                    editor.conteudo =
                        Some(Conteudo::Arquivo(caminho.to_string_lossy().into_owned()));
                    editor.consulta_conteudo += 1;
                    editor.foto_pendente = false;
                    editor.previa = None;
                    editor.selecionados.clear();
                    tela.projetos.erro = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn abrir_editor_icone_projeto(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.projetos.editor.as_ref() {
            self.abrir_editor_icone(
                Destino::Projeto(self.projetos.edicao),
                editor.previa_foto.clone(),
                None,
                janela,
                cx,
            );
        }
    }

    pub(super) fn aplicar_icone_projeto(&mut self, edicao: u64, png: String) {
        if self.projetos.edicao == edicao {
            if let Some(editor) = self.projetos.editor.as_mut() {
                editor.previa_foto = imagem_data_url(&png);
                editor.foto = Some(png);
            }
        }
    }

    fn escolher_midia_projeto(&mut self, video: bool, janela: &mut Window, cx: &mut Context<Self>) {
        let edicao = self.projetos.edicao;
        let Some(editor) = self.projetos.editor.as_mut() else {
            return;
        };
        if self.projetos.ocupado || editor.anexando {
            return;
        }
        let selecao = editor.corpo.read(cx).selecao();
        editor.anexando = true;
        self.projetos.erro = None;
        cx.notify();
        let arquivos = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                if video {
                    "Anexar vídeo"
                } else {
                    "Anexar imagem"
                }
                .into(),
            ),
        });
        let runtime = self.runtime.clone();
        let servico = self.social_dome.servico.clone();
        cx.spawn_in(janela, async move |tela, cx| {
            let resultado = match arquivos.await {
                Ok(Ok(Some(caminhos))) => {
                    if let Some(caminho) = caminhos.into_iter().next() {
                        runtime.spawn(async move {
                            let extensao = caminho.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
                            if video && !matches!(extensao.as_str(), "mp4" | "webm") {
                                return Err("Escolha um vídeo MP4 ou WebM.".to_owned());
                            }
                            if !video && !matches!(extensao.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
                                return Err("Escolha uma imagem PNG, JPG, WebP ou GIF.".to_owned());
                            }
                            servico.token().await?;
                            let nome = caminho.file_name().and_then(|n| n.to_str()).unwrap_or("Anexo");
                            let nome = nome.replace(['[', ']', '\n', '\r'], "");
                            let dados = crate::comandos::social_launcher::modpacks_dome::enviar_midia_modpack_dome(
                                crate::dome_social::api_publica(), caminho.to_string_lossy().into_owned(),
                            ).await?;
                            let endereco = dados["url"].as_str().ok_or("Endereço do anexo ausente.")?;
                            Ok(format!("![{nome}](<{endereco}>)"))
                        }).await.map_err(|erro| erro.to_string()).and_then(|r| r).map(Some)
                    } else {
                        Ok(None)
                    }
                }
                Ok(Ok(None)) => Ok(None),
                _ => Err("Não foi possível abrir o seletor de arquivos.".into()),
            };
            let _ = cx.update(|janela, cx| {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.projetos.edicao != edicao { return; }
                    let Some(editor) = tela.projetos.editor.as_mut() else { return };
                    editor.anexando = false;
                    match resultado {
                        Ok(Some(valor)) => descricao::inserir_midia(&editor.corpo, selecao, &valor, janela, cx),
                        Ok(None) => {}
                        Err(erro) => tela.projetos.erro = Some(erro),
                    }
                    cx.notify();
                });
            });
        }).detach();
    }

    fn publicar_projeto(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let (Some(editor), Some(estado)) = (self.projetos.editor.as_ref(), self.estado.clone())
        else {
            return;
        };
        if !self.projetos.permitido() || self.projetos.ocupado || editor.anexando {
            return;
        }
        let versao = editor.nova_versao(cx);
        let apresentacao = editor
            .projeto
            .is_none()
            .then(|| editor.apresentacao(cx))
            .transpose();
        let (versao, apresentacao) = match versao.and_then(|v| apresentacao.map(|a| (v, a))) {
            Ok(valores) => valores,
            Err(erro) => {
                self.projetos.erro = Some(erro);
                cx.notify();
                return;
            }
        };
        let id = editor.projeto.as_ref().map(|projeto| projeto.id.clone());
        let sessao = self.projetos.sessao;
        let servico = self.social_dome.servico.clone();
        self.projetos.ocupado = true;
        self.projetos.erro = None;
        self.projetos.aviso = None;
        let tarefa = self
            .runtime
            .spawn(dados::publicar(servico, estado, id, apresentacao, versao));
        cx.spawn_in(janela, async move |tela, cx| {
            let resultado = tarefa.await;
            let _ = cx.update(|janela, cx| {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.projetos.sessao != sessao {
                        return;
                    }
                    tela.projetos.ocupado = false;
                    match resultado {
                        Ok(resultado) => {
                            if let Some(editor) = tela.projetos.editor.as_mut() {
                                if let Some(projeto) = resultado.projeto {
                                    editor.projeto = Some(projeto);
                                    editor.etapa = Etapa::Versoes;
                                    editor.foto = None;
                                    editor.nova_versao = true;
                                }
                                if resultado.versao_criada {
                                    editor.nova_versao = false;
                                    editor
                                        .numero
                                        .update(cx, |campo, cx| campo.set_value("", janela, cx));
                                    editor
                                        .notas
                                        .update(cx, |campo, cx| campo.set_value("", janela, cx));
                                    if let Some(projeto) = editor.projeto.as_mut() {
                                        projeto.estado = resultado
                                            .resultado
                                            .as_ref()
                                            .copied()
                                            .unwrap_or_default();
                                    }
                                    if resultado.resultado.is_err() {
                                        editor.etapa = Etapa::Configuracoes;
                                    }
                                }
                            }
                            match resultado.resultado {
                                Ok(EstadoProjeto::Publicado) => {
                                    tela.projetos.aviso = Some("Modpack publicado.".into())
                                }
                                Ok(_) => {
                                    tela.projetos.aviso =
                                        Some("Modpack enviado para análise.".into())
                                }
                                Err(erro) if resultado.versao_criada => {
                                    tela.projetos.erro = Some(format!(
                                        "Versão salva. O envio para análise falhou: {erro}"
                                    ))
                                }
                                Err(erro) => tela.projetos.erro = Some(erro),
                            }
                        }
                        Err(erro) => tela.projetos.erro = Some(erro.to_string()),
                    }
                    tela.carregar_projetos(cx);
                    tela.carregar_versoes_projeto_dome(cx);
                    tela.invalidar_catalogo_dome(cx);
                    cx.notify();
                });
            });
        })
        .detach();
        cx.notify();
    }
}

enum Depois {
    Atualizar,
    FecharServidor,
    FecharEditor,
    FecharModeracao,
}

impl Launcher {
    fn alterar_projeto(&mut self, alteracao: Confirmacao, depois: Depois, cx: &mut Context<Self>) {
        let moderacao = matches!(depois, Depois::FecharModeracao);
        let pode_moderar = self
            .projetos
            .lista
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .is_some_and(|l| l.pode_moderar);
        if self.projetos.ocupado
            || (moderacao && !pode_moderar)
            || (!moderacao && !self.projetos.permitido())
        {
            return;
        }
        self.projetos.erro = None;
        self.projetos.aviso = None;
        self.projetos.ocupado = true;
        let sessao = self.projetos.sessao;
        let servico = self.social_dome.servico.clone();
        let Confirmacao {
            acao,
            projeto_id,
            dados: corpo,
            aviso,
            ..
        } = alteracao;
        let tarefa = self.runtime.spawn(async move {
            servico.token().await?;
            let id = (!projeto_id.is_empty()).then_some(projeto_id);
            dados::consultar::<Value>(acao, id, corpo).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                if tela.projetos.sessao != sessao {
                    return;
                }
                tela.projetos.ocupado = false;
                match resultado {
                    Ok(resposta) => {
                        tela.projetos.confirmacao = None;
                        tela.projetos.aviso =
                            Some(if acao == "enviar" && resposta["publicado"] == true {
                                "Projeto publicado.".into()
                            } else {
                                aviso
                            });
                        match depois {
                            Depois::FecharServidor => tela.projetos.servidor = None,
                            Depois::FecharEditor => tela.limpar_editor_projetos(),
                            Depois::FecharModeracao => tela.projetos.moderar = None,
                            Depois::Atualizar => {
                                if let Some(editor) = tela.projetos.editor.as_mut() {
                                    if let Some(projeto) = editor.projeto.as_mut() {
                                        if let Ok(estado) = serde_json::from_value::<EstadoProjeto>(
                                            resposta["estado"].clone(),
                                        ) {
                                            projeto.estado = estado;
                                            projeto.motivo.clear();
                                        }
                                        if acao == "editar" {
                                            editor.foto = None;
                                        }
                                    }
                                }
                                tela.carregar_versoes_projeto_dome(cx);
                            }
                        }
                        tela.invalidar_catalogo_dome(cx);
                    }
                    Err(erro) => tela.projetos.erro = Some(erro),
                }
                tela.carregar_projetos(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn salvar_apresentacao(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.projetos.editor.as_ref() else {
            return;
        };
        let Some(projeto) = editor.projeto.as_ref() else {
            return;
        };
        if editor.anexando {
            return;
        }
        let apresentacao = match editor.apresentacao(cx) {
            Ok(valores) => valores,
            Err(erro) => {
                self.projetos.erro = Some(erro);
                cx.notify();
                return;
            }
        };
        let comando = Confirmacao {
            titulo: String::new(),
            descricao: String::new(),
            acao: "editar",
            projeto_id: projeto.id.clone(),
            dados: Some(json!(apresentacao)),
            aviso: "Alterações salvas. Envie o projeto para análise em Configurações.".into(),
        };
        self.alterar_projeto(comando, Depois::Atualizar, cx);
    }

    fn abrir_editor_servidor(
        &mut self,
        projeto: Option<Projeto>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dados = projeto.as_ref();
        let atual = dados.and_then(|p| p.modpack.clone());
        let mut opcoes = vec![OpcaoPacote(None, "Sem modpack".into())];
        if let Some(Ok(lista)) = &self.projetos.lista {
            for p in lista.projetos.iter().filter(|p| {
                p.dono == lista.perfil_id
                    && p.tipo != "servidor"
                    && p.estado == EstadoProjeto::Publicado
            }) {
                for v in p.versoes.iter().rev().filter(|v| !v.id.is_empty()) {
                    opcoes.push(OpcaoPacote(
                        Some(dados::Vinculo {
                            projeto: p.id.clone(),
                            versao: v.id.clone(),
                        }),
                        format!("{} · {} · Minecraft {}", p.nome, v.numero, v.minecraft).into(),
                    ));
                }
            }
        }
        let indice = opcoes.iter().position(|o| o.0 == atual).unwrap_or_else(|| {
            opcoes.push(OpcaoPacote(
                atual,
                "Versão indisponível · escolha outra".into(),
            ));
            opcoes.len() - 1
        });
        let pacote = cx.new(|cx| {
            gpui_component::select::SelectState::new(
                opcoes,
                Some(gpui_component::IndexPath::new(indice)),
                janela,
                cx,
            )
        });
        self.projetos.servidor = Some(EditorServidor {
            pacote,
            id: dados.map(|p| p.id.clone()),
            nome: campo(
                dados.map_or(String::new(), |p| p.nome.clone()),
                None,
                janela,
                cx,
            ),
            resumo: campo(
                dados.map_or(String::new(), |p| p.descricao.clone()),
                Some(3),
                janela,
                cx,
            ),
            endereco: campo(
                dados.and_then(|p| p.endereco.clone()).unwrap_or_default(),
                None,
                janela,
                cx,
            ),
        });
        self.projetos.erro = None;
        self.projetos.aviso = None;
        cx.notify();
    }

    fn salvar_servidor(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.projetos.servidor.as_ref() else {
            return;
        };
        let nome = editor.nome.read(cx).value().trim().to_owned();
        let descricao = editor.resumo.read(cx).value().trim().to_owned();
        let endereco = editor.endereco.read(cx).value().trim().to_owned();
        if let Err(erro) = dados::validar_nome_resumo(&nome, &descricao) {
            self.projetos.erro = Some(erro);
            cx.notify();
            return;
        }
        if endereco.is_empty() {
            self.projetos.erro = Some("Informe o endereço Minecraft Java.".into());
            cx.notify();
            return;
        }
        let comando = Confirmacao {
            titulo: String::new(),
            descricao: String::new(),
            acao: if editor.id.is_some() {
                "editar-servidor"
            } else {
                "criar-servidor"
            },
            projeto_id: editor.id.clone().unwrap_or_default(),
            dados: Some(
                json!({ "nome": nome, "descricao": descricao, "endereco": endereco, "modpack": editor.pacote.read(cx).selected_value() }),
            ),
            aviso: "Rascunho salvo.".into(),
        };
        self.alterar_projeto(comando, Depois::FecharServidor, cx);
    }

    fn revisar_versao(&mut self, projeto: String, versao: String, cx: &mut Context<Self>) {
        self.projetos.versao_revisada = Some(versao.clone());
        self.projetos.inventario = None;
        cx.notify();
        let consulta = self.projetos.consulta;
        let servico = self.social_dome.servico.clone();
        let dados = json!({"versaoId": versao});
        let tarefa = self.runtime.spawn(async move {
            servico.token().await?;
            dados::consultar::<Vec<String>>("revisar-versao", Some(projeto), Some(dados)).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                if tela.projetos.consulta == consulta
                    && tela.projetos.versao_revisada.as_ref() == Some(&versao)
                {
                    tela.projetos.inventario = Some(resultado);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn pedir_moderacao(
        &mut self,
        projeto: Projeto,
        decisao: Decisao,
        com_nota: bool,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.projetos.moderar = Some(Moderar {
            projeto,
            decisao,
            nota: com_nota.then(|| campo("", None, janela, cx)),
        });
        self.projetos.menu = None;
        self.projetos.erro = None;
        cx.notify();
    }

    fn moderar_projeto(&mut self, cx: &mut Context<Self>) {
        let Some(formulario) = self.projetos.moderar.as_ref() else {
            return;
        };
        let nota = formulario.nota.as_ref().map_or(String::new(), |nota| {
            nota.read(cx).value().trim().to_owned()
        });
        if nota.chars().count() > 512 {
            self.projetos.erro = Some("Use até 512 caracteres na nota.".into());
            cx.notify();
            return;
        }
        let comando = Confirmacao {
            titulo: String::new(),
            descricao: String::new(),
            acao: "moderar",
            projeto_id: formulario.projeto.id.clone(),
            dados: Some(json!({
                "acao": formulario.decisao.comando(), "motivo": nota, "revisao": formulario.projeto.revisao,
            })),
            aviso: formulario.decisao.concluida().into(),
        };
        self.alterar_projeto(comando, Depois::FecharModeracao, cx);
    }

    fn confirmar_trusted(&mut self, projeto: &Projeto, cx: &mut Context<Self>) {
        self.projetos.menu = None;
        let ativar = !projeto.trusted;
        let verbo = if ativar { "Conceder" } else { "Remover" };
        self.projetos.confirmacao = Some(Confirmacao {
            titulo: format!("{verbo} Trusted para {}?", projeto.autor),
            descricao: if ativar {
                "Os próximos envios de modpacks e servidores desta conta serão publicados sem análise.".into()
            } else {
                "Os próximos envios desta conta voltarão a passar pela análise.".into()
            },
            acao: "trusted",
            projeto_id: projeto.dono.clone(),
            dados: Some(json!({"trusted": ativar})),
            aviso: if ativar {
                "Trusted concedido."
            } else {
                "Trusted removido."
            }
            .into(),
        });
        cx.notify();
    }

    fn enviar_analise(&mut self, projeto: &Projeto, cx: &mut Context<Self>) {
        let rotulo = if projeto.tipo == "servidor" {
            "Servidor"
        } else {
            "Modpack"
        };
        let comando = Confirmacao {
            titulo: String::new(),
            descricao: String::new(),
            acao: "enviar",
            projeto_id: projeto.id.clone(),
            dados: None,
            aviso: format!("{rotulo} enviado para análise."),
        };
        self.alterar_projeto(comando, Depois::Atualizar, cx);
    }

    fn pedir_exclusao_projeto(
        &mut self,
        projeto: &Projeto,
        versao: Option<&Versao>,
        cx: &mut Context<Self>,
    ) {
        let confirmacao = match versao {
            Some(versao) => Confirmacao {
                titulo: format!("Excluir versão {}?", versao.numero),
                descricao: "A versão será removida do Explorar. As instalações existentes serão preservadas. Se for a última versão, o projeto voltará a rascunho. Esta ação é permanente.".into(),
                acao: "excluir-versao", projeto_id: projeto.id.clone(),
                dados: Some(json!({"versaoId": versao.id})), aviso: format!("Versão {} excluída.", versao.numero),
            },
            None => Confirmacao {
                titulo: format!("Excluir {}?", projeto.nome),
                descricao: "O projeto e as versões serão removidos do Explorar. As instalações existentes serão preservadas. Esta ação é permanente.".into(),
                acao: "excluir", projeto_id: projeto.id.clone(), dados: None,
                aviso: format!("Projeto {} excluído.", projeto.nome),
            },
        };
        self.projetos.confirmacao = Some(confirmacao);
        self.projetos.erro = None;
        cx.notify();
    }

    fn pedir_retirada_projeto(&mut self, projeto: &Projeto, cx: &mut Context<Self>) {
        self.projetos.confirmacao = Some(Confirmacao {
            titulo: format!("Retirar {} do Explorar?", projeto.nome),
            descricao: "As instalações existentes serão preservadas.".into(),
            acao: "retirar",
            projeto_id: projeto.id.clone(),
            dados: None,
            aviso: "Projeto retirado do Explorar.".into(),
        });
        cx.notify();
    }

    fn confirmar_projeto(&mut self, cx: &mut Context<Self>) {
        if self.projetos.ocupado {
            return;
        }
        if let Some(pedido) = self.projetos.confirmacao.clone() {
            let depois = if pedido.acao == "excluir" {
                Depois::FecharEditor
            } else {
                Depois::Atualizar
            };
            self.alterar_projeto(pedido, depois, cx);
        }
    }

    fn mover_etapa(&mut self, avanco: isize, cx: &mut Context<Self>) {
        let Some(editor) = self.projetos.editor.as_mut() else {
            return;
        };
        if self.projetos.ocupado || editor.anexando {
            return;
        }
        let validacao = if avanco < 0 {
            Ok(())
        } else {
            match editor.etapa {
                Etapa::Conteudo => editor.validar_conteudo().map(|_| ()),
                Etapa::Informacoes => editor.apresentacao(cx).map(|_| ()),
                Etapa::Versao => editor.nova_versao(cx).map(|_| ()),
                _ => Ok(()),
            }
        };
        if let Err(erro) = validacao {
            self.projetos.erro = Some(erro);
        } else {
            let etapas = editor.etapas();
            if let Some(indice) = etapas.iter().position(|e| *e == editor.etapa) {
                if let Some(etapa) = indice
                    .checked_add_signed(avanco)
                    .and_then(|i| etapas.get(i))
                {
                    self.videos_descricao.clear();
                    editor.corpo.update(cx, |c, _| c.interromper_video());
                    editor.etapa = *etapa;
                }
            }
            self.projetos.erro = None;
        }
        cx.notify();
    }

    fn limpar_editor_projetos(&mut self) {
        self.videos_descricao.clear();
        self.projetos.limpar_editor();
    }

    pub(super) fn fechar_janela_projetos(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(editor) = self.projetos.editor.as_mut().filter(|e| e.arquivos_abertos) {
            editor.arquivos_abertos = false;
            editor.pastas_abertas.clear();
            cx.notify();
            return true;
        }
        if self.projetos.confirmacao.is_none() && !self.projetos.modal {
            return false;
        }
        if !self.projetos.ocupado {
            if self.projetos.confirmacao.take().is_none() {
                self.limpar_editor_projetos();
            }
            cx.notify();
        }
        true
    }
}
