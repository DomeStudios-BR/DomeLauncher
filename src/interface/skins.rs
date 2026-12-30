use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

use gpui::{
    AppContext, Context, Entity, PathPromptOptions, Pixels, Point, PromptLevel, RenderImage, Window,
};
use gpui_component::input::InputState;
use image::RgbaImage;

use crate::{
    auth,
    launcher::MinecraftAccount,
    skin::{
        self,
        biblioteca::{self, PreviaSalva, SkinSalva},
        textura::{self, SKINS_PADRAO},
        CosmeticosSkin, Variante,
    },
};

use super::{Launcher, Pagina};

mod previa;
mod tela;

struct Visual {
    fonte: PreviaSalva,
    skin: Arc<RgbaImage>,
    variante: Variante,
    id: String,
}

impl Visual {
    fn nova(fonte: PreviaSalva) -> Result<Self, String> {
        let variante = if fonte.cosmeticos.variant == "slim" {
            Variante::Slim
        } else {
            Variante::Classica
        };
        let skin = textura::decodificar_skin(&fonte.bytes, variante)?.into();
        let id = biblioteca::identificar(&fonte.bytes, variante);
        Ok(Self {
            fonte,
            skin,
            variante,
            id,
        })
    }

    fn capa_ativa(&self) -> Option<String> {
        self.fonte
            .cosmeticos
            .capes
            .iter()
            .find(|capa| capa.state.eq_ignore_ascii_case("active"))
            .map(|capa| capa.id.clone())
    }
}

struct TexturaCapa {
    pixels: Arc<RgbaImage>,
    miniatura: Arc<RenderImage>,
}

struct CartaoSkin {
    registro: SkinSalva,
    miniatura: Arc<RenderImage>,
}

static MINIATURAS_PADRAO: LazyLock<Vec<Option<Arc<RenderImage>>>> = LazyLock::new(|| {
    SKINS_PADRAO
        .iter()
        .map(|skin| {
            textura::decodificar_skin(&skin.png, skin.variant)
                .ok()
                .map(|pixels| textura::miniatura_skin(&pixels, skin.variant))
        })
        .collect()
});

#[derive(Clone, Copy, PartialEq)]
enum ModoEditor {
    Skin,
    Capa,
}

struct ArquivoSkin {
    bytes: Vec<u8>,
    nome: String,
}

struct Editor {
    modo: ModoEditor,
    variante: Variante,
    arquivo: Option<ArquivoSkin>,
    salva: Option<String>,
    capa: Option<String>,
    erro: Option<String>,
}

pub(super) struct TelaSkins {
    conta: Option<String>,
    ultima_consulta: Option<Instant>,
    revisao_consulta: u64,
    visual: Option<Visual>,
    capas: HashMap<String, TexturaCapa>,
    biblioteca: Vec<CartaoSkin>,
    editor: Option<Editor>,
    menu: Option<(String, Point<Pixels>)>,
    nome: Entity<InputState>,
    previa: Entity<previa::Previa>,
    previa_editor: Entity<previa::Previa>,
    consultando: bool,
    pub(super) operacao: Option<String>,
    mensagem: Option<String>,
    erro: Option<String>,
    arquivo_pendente: bool,
    revisao_arquivo: u64,
}

impl TelaSkins {
    pub fn nova(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        Self {
            conta: None,
            ultima_consulta: None,
            revisao_consulta: 0,
            visual: None,
            capas: HashMap::new(),
            biblioteca: Vec::new(),
            editor: None,
            menu: None,
            nome: cx.new(|cx| InputState::new(janela, cx).placeholder("Minha skin")),
            previa: cx.new(|cx| previa::Previa::nova((240, 400), cx)),
            previa_editor: cx.new(|cx| previa::Previa::nova((302, 390), cx)),
            consultando: false,
            operacao: None,
            mensagem: None,
            erro: None,
            arquivo_pendente: false,
            revisao_arquivo: 0,
        }
    }
}

impl Launcher {
    pub(super) fn liberar_skins_ocultas(&mut self, cx: &mut Context<Self>) {
        if self.pagina == Pagina::Skins
            || self.skins.operacao.is_some()
            || self.skins.editor.is_some()
            || self.skins.conta.is_none()
        {
            return;
        }
        self.skins.revisao_consulta += 1;
        self.skins.consultando = false;
        self.skins.ultima_consulta = None;
        self.skins.conta = None;
        self.skins.visual = None;
        self.limpar_capas(cx);
        self.substituir_biblioteca_skins(Vec::new(), cx);
        self.atualizar_previas_skin(cx);
    }

    pub(super) fn atualizar_skins(&mut self, forcar: bool, cx: &mut Context<Self>) {
        if self.pagina != Pagina::Skins {
            return;
        }
        let conta = self.estado.as_ref().and_then(auth::check_auth_status);
        if self.skins.conta.as_deref() != conta.as_ref().map(|conta| conta.uuid.as_str()) {
            self.skins.conta = conta.as_ref().map(|conta| conta.uuid.clone());
            self.skins.visual = None;
            self.skins.ultima_consulta = None;
            self.skins.revisao_consulta += 1;
            self.skins.consultando = false;
            self.skins.mensagem = None;
            self.skins.erro = None;
            self.limpar_capas(cx);
            self.fechar_skin(cx);
            self.atualizar_previas_skin(cx);
        }
        let Some(conta) = conta else { return };
        if self.skins.consultando
            || !forcar
                && self
                    .skins
                    .ultima_consulta
                    .is_some_and(|inicio| inicio.elapsed() < Duration::from_secs(60))
        {
            return;
        }
        self.skins.consultando = true;
        self.skins.revisao_consulta += 1;
        let revisao = self.skins.revisao_consulta;
        self.skins.ultima_consulta = Some(Instant::now());
        let uuid = conta.uuid.clone();
        let chave = uuid.clone();
        let runtime = self.runtime.clone();
        let local = runtime.spawn_blocking(move || {
            let biblioteca = biblioteca::abrir().map(cartoes);
            let cache = biblioteca::carregar_previa(&chave)
                .and_then(|cache| cache.map(Visual::nova).transpose());
            (biblioteca, cache)
        });

        cx.spawn(async move |tela, cx| {
            let mut cache_fresco = false;
            if let Ok((biblioteca, cache)) = local.await {
                cache_fresco = cache
                    .as_ref()
                    .ok()
                    .and_then(|cache| cache.as_ref())
                    .is_some_and(|cache| {
                        chrono::Utc::now()
                            .timestamp()
                            .saturating_sub(cache.fonte.atualizado_em)
                            < 60
                    });
                let carregar_capas = tela
                    .update(cx, |tela, cx| {
                        if tela.skins.revisao_consulta != revisao {
                            return None;
                        }
                        if let Ok(biblioteca) = biblioteca {
                            tela.substituir_biblioteca_skins(biblioteca, cx);
                        }
                        if tela.skins.visual.is_none() {
                            if let Ok(Some(cache)) = cache {
                                let capas = cache.fonte.cosmeticos.capes.clone();
                                tela.skins.visual = Some(cache);
                                tela.atualizar_previas_skin(cx);
                                return Some(capas);
                            }
                        }
                        cx.notify();
                        None
                    })
                    .ok()
                    .flatten();
                if let Some(capas) = carregar_capas {
                    let _ = tela.update(cx, |tela, cx| {
                        tela.carregar_texturas_capas(uuid.clone(), capas, cx)
                    });
                }
            }
            let vigente = tela
                .update(cx, |tela, _| tela.skins.revisao_consulta == revisao)
                .unwrap_or(false);
            if !vigente {
                return;
            }
            let resultado = if forcar || !cache_fresco {
                let tarefa = runtime.spawn(consultar_visual(conta));
                Some(
                    tarefa
                        .await
                        .map_err(|erro| erro.to_string())
                        .and_then(|resultado| resultado),
                )
            } else {
                None
            };
            let _ = tela.update(cx, |tela, cx| {
                if tela.skins.revisao_consulta != revisao {
                    return;
                }
                tela.skins.consultando = false;
                match resultado {
                    Some(Ok(visual)) => {
                        let conta = uuid.clone();
                        let fonte = visual.fonte.clone();
                        tela.runtime
                            .spawn_blocking(move || biblioteca::salvar_previa(&conta, &fonte));
                        let capas = visual.fonte.cosmeticos.capes.clone();
                        tela.skins.visual = Some(visual);
                        tela.skins.erro = None;
                        tela.atualizar_previas_skin(cx);
                        tela.carregar_texturas_capas(uuid, capas, cx);
                    }
                    Some(Err(erro)) => {
                        tela.skins.erro = Some(if tela.skins.visual.is_some() {
                            format!("{erro} Exibindo a última skin carregada.")
                        } else {
                            erro
                        })
                    }
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn carregar_texturas_capas(
        &mut self,
        uuid: String,
        capas: Vec<skin::CapaMinecraft>,
        cx: &mut Context<Self>,
    ) {
        let (enviar, mut imagens) = tokio::sync::mpsc::channel(4);
        let pendentes: Vec<_> = capas
            .into_iter()
            .filter(|capa| !self.skins.capas.contains_key(&capa.id))
            .collect();
        use futures::StreamExt;
        self.runtime.spawn(
            futures::stream::iter(pendentes).for_each_concurrent(4, move |capa| {
                let enviar = enviar.clone();
                async move {
                    if let Ok(bytes) = skin::baixar_textura_minecraft(capa.url).await {
                        if let Ok(pixels) = textura::decodificar_capa(&bytes) {
                            let miniatura = textura::miniatura_capa(&pixels);
                            let _ = enviar
                                .send((
                                    capa.id,
                                    TexturaCapa {
                                        pixels: pixels.into(),
                                        miniatura,
                                    },
                                ))
                                .await;
                        }
                    }
                }
            }),
        );
        cx.spawn(async move |tela, cx| {
            while let Some((id, textura)) = imagens.recv().await {
                let Ok(continuar) = tela.update(cx, |tela, cx| {
                    if tela.skins.conta.as_deref() != Some(&uuid) {
                        return false;
                    }
                    let ativa = tela.skins.visual.as_ref().and_then(Visual::capa_ativa);
                    let selecionada = tela
                        .skins
                        .editor
                        .as_ref()
                        .and_then(|editor| editor.capa.as_ref());
                    let atualizar = ativa.as_ref() == Some(&id) || selecionada == Some(&id);
                    if let Some(anterior) = tela.skins.capas.insert(id, textura) {
                        cx.drop_image(anterior.miniatura, None);
                    }
                    if atualizar {
                        tela.atualizar_previas_skin(cx);
                    }
                    cx.notify();
                    true
                }) else {
                    break;
                };
                if !continuar {
                    break;
                }
            }
        })
        .detach();
    }

    fn substituir_biblioteca_skins(&mut self, nova: Vec<CartaoSkin>, cx: &mut Context<Self>) {
        for anterior in std::mem::replace(&mut self.skins.biblioteca, nova) {
            cx.drop_image(anterior.miniatura, None);
        }
    }

    fn limpar_capas(&mut self, cx: &mut Context<Self>) {
        for (_, capa) in self.skins.capas.drain() {
            cx.drop_image(capa.miniatura, None);
        }
    }

    fn atualizar_previas_skin(&mut self, cx: &mut Context<Self>) {
        let estado = &self.skins;
        let skin = estado.visual.as_ref().map(|visual| visual.skin.clone());
        let variante = estado
            .visual
            .as_ref()
            .map_or(Variante::Classica, |visual| visual.variante);
        let capa = estado
            .visual
            .as_ref()
            .and_then(Visual::capa_ativa)
            .and_then(|id| estado.capas.get(&id))
            .map(|capa| capa.pixels.clone());
        estado
            .previa
            .update(cx, |previa, cx| previa.definir(skin, capa, variante, cx));
        self.atualizar_previa_editor(cx);
    }

    fn atualizar_previa_editor(&self, cx: &mut Context<Self>) {
        let estado = &self.skins;
        let skin = estado.editor.as_ref().and_then(|editor| {
            if let Some(arquivo) = &editor.arquivo {
                textura::decodificar_skin(&arquivo.bytes, editor.variante)
                    .ok()
                    .map(Arc::new)
            } else {
                estado.visual.as_ref().map(|visual| visual.skin.clone())
            }
        });
        let variante = estado
            .editor
            .as_ref()
            .map_or(Variante::Classica, |editor| editor.variante);
        let capa = estado
            .editor
            .as_ref()
            .and_then(|editor| editor.capa.as_ref())
            .and_then(|id| estado.capas.get(id))
            .map(|capa| capa.pixels.clone());
        estado
            .previa_editor
            .update(cx, |previa, cx| previa.definir(skin, capa, variante, cx));
    }

    fn abrir_editor_skin(
        &mut self,
        modo: ModoEditor,
        salva: Option<SkinSalva>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.skins.operacao.is_some() {
            return;
        }
        self.skins.revisao_arquivo += 1;
        self.skins.arquivo_pendente = false;
        self.skins.menu = None;
        let nome = salva
            .as_ref()
            .map_or("Minha skin", |skin| skin.nome.as_str())
            .to_owned();
        self.skins
            .nome
            .update(cx, |campo, cx| campo.set_value(nome, janela, cx));
        self.skins.editor = Some(Editor {
            modo,
            variante: salva
                .as_ref()
                .map(|skin| skin.variante)
                .or_else(|| self.skins.visual.as_ref().map(|visual| visual.variante))
                .unwrap_or_default(),
            salva: salva.as_ref().map(|skin| skin.id.clone()),
            arquivo: salva.map(|skin| ArquivoSkin {
                nome: format!("{}.png", skin.nome),
                bytes: skin.bytes,
            }),
            capa: self.skins.visual.as_ref().and_then(Visual::capa_ativa),
            erro: None,
        });
        self.atualizar_previa_editor(cx);
        cx.notify();
    }

    pub(super) fn fechar_skin(&mut self, cx: &mut Context<Self>) -> bool {
        let havia_editor = self.skins.editor.take().is_some();
        let havia_menu = self.skins.menu.take().is_some();
        if havia_editor {
            self.skins.revisao_arquivo += 1;
            self.skins.arquivo_pendente = false;
            self.atualizar_previa_editor(cx);
        }
        cx.notify();
        havia_editor || havia_menu
    }

    fn selecionar_png(&mut self, janela: &Window, cx: &mut Context<Self>) {
        let revisao = self.skins.revisao_arquivo;
        let caminho = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Escolher PNG da skin".into()),
        });
        cx.spawn_in(janela, async move |tela, cx| {
            let resultado = caminho.await;
            let _ = cx.update(|janela, cx| {
                tela.update(cx, |tela, cx| {
                    if tela.skins.revisao_arquivo != revisao {
                        return;
                    }
                    match resultado {
                        Ok(Ok(Some(arquivos))) => {
                            if let Some(arquivo) = arquivos.into_iter().next() {
                                tela.receber_arquivo_skin(arquivo, janela, cx);
                            }
                        }
                        Ok(Err(erro)) => tela.mostrar_erro(erro.to_string(), cx),
                        _ => {}
                    }
                })
            });
        })
        .detach();
    }

    fn receber_arquivo_skin(
        &mut self,
        caminho: PathBuf,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.skins.operacao.is_some() {
            return;
        }
        if self.skins.editor.is_none() {
            self.abrir_editor_skin(ModoEditor::Skin, None, janela, cx);
        }
        let Some(editor) = self.skins.editor.as_mut() else {
            return;
        };
        if editor.modo != ModoEditor::Skin {
            return;
        }
        editor.erro = None;
        self.skins.revisao_arquivo += 1;
        let revisao = self.skins.revisao_arquivo;
        self.skins.arquivo_pendente = true;
        let tarefa = self.runtime.spawn_blocking(move || ler_png(&caminho));
        cx.spawn_in(janela, async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = cx.update(|janela, cx| {
                tela.update(cx, |tela, cx| {
                    if tela.skins.revisao_arquivo != revisao {
                        return;
                    }
                    tela.skins.arquivo_pendente = false;
                    let Some(editor) = tela.skins.editor.as_mut() else {
                        return;
                    };
                    match resultado {
                        Ok(arquivo) => {
                            if arquivo.bytes.get(20..24) == Some(&32_u32.to_be_bytes()) {
                                editor.variante = Variante::Classica;
                            }
                            if let Some(nome) = Path::new(&arquivo.nome)
                                .file_stem()
                                .and_then(|nome| nome.to_str())
                            {
                                tela.skins.nome.update(cx, |campo, cx| {
                                    campo.set_value(nome.to_owned(), janela, cx)
                                });
                            }
                            editor.arquivo = Some(arquivo);
                            tela.atualizar_previa_editor(cx);
                        }
                        Err(erro) => editor.erro = Some(erro),
                    }
                    cx.notify();
                })
            });
        })
        .detach();
        cx.notify();
    }

    fn aplicar_padrao(&mut self, indice: usize, cx: &mut Context<Self>) {
        let Some(skin) = SKINS_PADRAO.get(indice) else {
            return;
        };
        self.operar_skin(
            format!("padrao:{indice}"),
            Acao::Aplicar {
                bytes: skin.png.to_vec(),
                variante: skin.variant,
                salvar: None,
                mensagem: format!("Skin {} aplicada com sucesso.", skin.name),
            },
            cx,
        );
    }

    fn aplicar_salva(&mut self, skin: SkinSalva, cx: &mut Context<Self>) {
        self.operar_skin(
            skin.id,
            Acao::Aplicar {
                bytes: skin.bytes,
                variante: skin.variante,
                salvar: None,
                mensagem: "Skin salva aplicada.".into(),
            },
            cx,
        );
    }

    fn salvar_editor_skin(&mut self, cx: &mut Context<Self>) {
        if self.skins.arquivo_pendente {
            return;
        }
        let Some(editor) = self.skins.editor.as_ref() else {
            return;
        };
        let visualizar = self.skins.visual.as_ref();
        let acao = if editor.modo == ModoEditor::Capa {
            if editor.capa == visualizar.and_then(Visual::capa_ativa) {
                self.fechar_skin(cx);
                return;
            }
            Acao::Capa(editor.capa.clone())
        } else {
            let nome = self.skins.nome.read(cx).value();
            let nome = nome.trim();
            let nome: String = if nome.is_empty() { "Minha skin" } else { nome }
                .chars()
                .take(40)
                .collect();
            if let Some(arquivo) = &editor.arquivo {
                let registro = SkinSalva::nova(arquivo.bytes.clone(), editor.variante, nome);
                if let Some(anterior) = &editor.salva {
                    Acao::Editar {
                        registro,
                        anterior: anterior.clone(),
                        atual: visualizar.map(|visual| visual.id.clone()),
                    }
                } else {
                    Acao::Aplicar {
                        bytes: registro.bytes.clone(),
                        variante: editor.variante,
                        salvar: Some(registro),
                        mensagem: "Visual atualizado.".into(),
                    }
                }
            } else if let Some(visual) =
                visualizar.filter(|visual| visual.variante != editor.variante)
            {
                Acao::Aplicar {
                    bytes: visual.fonte.bytes.clone(),
                    variante: editor.variante,
                    salvar: None,
                    mensagem: "Visual atualizado.".into(),
                }
            } else {
                self.fechar_skin(cx);
                return;
            }
        };
        self.operar_skin("editor".into(), acao, cx);
    }

    fn operar_skin(&mut self, id: String, acao: Acao, cx: &mut Context<Self>) {
        let Some(conta) = self.estado.as_ref().and_then(auth::check_auth_status) else {
            return;
        };
        if self.skins.operacao.is_some() {
            return;
        }
        self.skins.menu = None;
        self.skins.erro = None;
        self.skins.mensagem = None;
        self.skins.operacao = Some(id.clone());
        self.skins.revisao_consulta += 1;
        self.skins.consultando = false;
        if let Some(editor) = self.skins.editor.as_mut() {
            editor.erro = None;
        }
        let uuid = conta.uuid.clone();
        let revisao = self.skins.revisao_arquivo;
        let anterior = self
            .skins
            .visual
            .as_ref()
            .map(|visual| visual.fonte.clone());
        let tarefa = self.runtime.spawn(executar_acao(acao, conta, anterior));
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.skins.operacao = None;
                if tela.skins.conta.as_deref() != Some(&uuid) {
                    return;
                }
                match resultado {
                    Ok(resultado) => {
                        if let Some(colecao) = resultado.colecao {
                            tela.substituir_biblioteca_skins(colecao, cx);
                        }
                        if let Some(visual) = resultado.visual {
                            tela.skins.visual = Some(visual);
                            tela.atualizar_previas_skin(cx);
                        }
                        tela.skins.mensagem = Some(resultado.mensagem);
                        tela.skins.erro = resultado.aviso;
                        if id == "editor" && tela.skins.revisao_arquivo == revisao {
                            tela.fechar_skin(cx);
                        }
                        if resultado.reconsultar {
                            tela.atualizar_skins(true, cx);
                        }
                    }
                    Err(erro) => {
                        if let Some(editor) = tela.skins.editor.as_mut() {
                            editor.erro = Some(erro);
                        } else {
                            tela.skins.erro = Some(erro);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn confirmar_excluir_skin(
        &mut self,
        registro: SkinSalva,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.skins.menu = None;
        if self
            .skins
            .visual
            .as_ref()
            .is_some_and(|visual| visual.id == registro.id)
        {
            return;
        }
        let resposta = janela.prompt(
            PromptLevel::Warning,
            "Excluir da lista de skins?",
            Some(&registro.nome),
            &["Cancelar", "Excluir"],
            cx,
        );
        cx.spawn(async move |tela, cx| {
            if resposta.await == Ok(1) {
                let _ = tela.update(cx, |tela, cx| {
                    tela.operar_skin(registro.id.clone(), Acao::Excluir(registro.id), cx)
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn exportar_skin(&mut self, registro: SkinSalva, cx: &mut Context<Self>) {
        self.skins.menu = None;
        let pasta = directories::UserDirs::new()
            .and_then(|pastas| pastas.download_dir().map(Path::to_path_buf));
        let Some(pasta) = pasta.or_else(|| std::env::current_dir().ok()) else {
            return;
        };
        let nome: String = registro
            .nome
            .chars()
            .map(|c| {
                if "/\\:<>|\"?*".contains(c) || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let destino = cx.prompt_for_new_path(&pasta, Some(&format!("{nome}.png")));
        let runtime = self.runtime.clone();
        cx.spawn(async move |tela, cx| {
            let erro = match destino.await {
                Ok(Ok(Some(destino))) => runtime
                    .spawn_blocking(move || std::fs::write(destino, registro.bytes))
                    .await
                    .map_err(|erro| erro.to_string())
                    .and_then(|resultado| resultado.map_err(|erro| erro.to_string()))
                    .err(),
                Ok(Err(erro)) => Some(erro.to_string()),
                _ => None,
            };
            if let Some(erro) = erro {
                let _ = tela.update(cx, |tela, cx| {
                    tela.mostrar_erro(format!("Não foi possível salvar o PNG. {erro}"), cx)
                });
            }
        })
        .detach();
        cx.notify();
    }
}

fn ler_png(caminho: &Path) -> Result<ArquivoSkin, String> {
    use std::io::Read;
    if !std::fs::metadata(caminho)
        .map_err(|erro| erro.to_string())?
        .is_file()
    {
        return Err("Selecione um arquivo PNG de skin.".into());
    }
    let arquivo = std::fs::File::open(caminho).map_err(|erro| erro.to_string())?;
    let mut bytes = Vec::new();
    arquivo
        .take(textura::LIMITE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|erro| erro.to_string())?;
    textura::decodificar_skin(&bytes, Variante::Classica)?;
    let nome = caminho
        .file_name()
        .map(|nome| nome.to_string_lossy().into_owned())
        .unwrap_or_else(|| "skin.png".into());
    Ok(ArquivoSkin { bytes, nome })
}

async fn consultar_visual(conta: MinecraftAccount) -> Result<Visual, String> {
    let cosmeticos = skin::obter_cosmeticos_skin(conta.access_token).await?;
    let url = cosmeticos
        .skin_url
        .clone()
        .ok_or("O perfil não possui uma skin ativa.")?;
    let bytes = skin::baixar_textura_minecraft(url).await?;
    let fonte = PreviaSalva {
        cosmeticos,
        bytes,
        atualizado_em: chrono::Utc::now().timestamp(),
    };
    tokio::task::spawn_blocking(move || Visual::nova(fonte))
        .await
        .map_err(|erro| erro.to_string())?
}

fn cartoes(skins: Vec<SkinSalva>) -> Vec<CartaoSkin> {
    skins
        .into_iter()
        .filter_map(|registro| {
            let pixels = textura::decodificar_skin(&registro.bytes, registro.variante).ok()?;
            let miniatura = textura::miniatura_skin(&pixels, registro.variante);
            Some(CartaoSkin {
                registro,
                miniatura,
            })
        })
        .collect()
}

enum Acao {
    Aplicar {
        bytes: Vec<u8>,
        variante: Variante,
        salvar: Option<SkinSalva>,
        mensagem: String,
    },
    Editar {
        registro: SkinSalva,
        anterior: String,
        atual: Option<String>,
    },
    Capa(Option<String>),
    Excluir(String),
}

struct Resultado {
    mensagem: String,
    colecao: Option<Vec<CartaoSkin>>,
    visual: Option<Visual>,
    aviso: Option<String>,
    reconsultar: bool,
}

async fn executar_acao(
    acao: Acao,
    conta: MinecraftAccount,
    mut anterior: Option<PreviaSalva>,
) -> Result<Resultado, String> {
    let mut resultado = Resultado {
        mensagem: String::new(),
        colecao: None,
        visual: None,
        aviso: None,
        reconsultar: false,
    };
    match acao {
        Acao::Aplicar {
            bytes,
            variante,
            salvar,
            mensagem,
        } => {
            let id = biblioteca::identificar(&bytes, variante);
            let atual = skin::baixar_skin_atual(conta.access_token.clone())
                .await
                .ok();
            let preservar = atual
                .map(|atual| PreviaSalva {
                    cosmeticos: CosmeticosSkin {
                        variant: atual.variant,
                        skin_url: None,
                        capes: anterior
                            .as_ref()
                            .map_or_else(Vec::new, |visual| visual.cosmeticos.capes.clone()),
                    },
                    bytes: atual.bytes,
                    atualizado_em: 0,
                })
                .or_else(|| anterior.clone());
            if let Some(visual) = preservar {
                let variante_antiga = if visual.cosmeticos.variant == "slim" {
                    Variante::Slim
                } else {
                    Variante::Classica
                };
                let registro = SkinSalva::nova(
                    visual.bytes,
                    variante_antiga,
                    format!("Skin de {}", chrono::Local::now().format("%d/%m/%Y")),
                );
                if registro.id != id {
                    match editar_biblioteca(move || biblioteca::salvar(registro, None, None, true))
                        .await
                    {
                        Ok(colecao) => resultado.colecao = Some(colecao),
                        Err(erro) => resultado.aviso = Some(erro),
                    }
                }
            }
            skin::upload_skin(conta.access_token, variante.codigo().into(), bytes.clone()).await?;
            let cosmeticos = anterior.take().map(|visual| visual.cosmeticos);
            let fonte = PreviaSalva {
                cosmeticos: CosmeticosSkin {
                    variant: variante.codigo().into(),
                    skin_url: None,
                    capes: cosmeticos.map_or_else(Vec::new, |cosmeticos| cosmeticos.capes),
                },
                bytes,
                atualizado_em: 0,
            };
            resultado.visual = Some(Visual::nova(fonte)?);
            if let Some(registro) = salvar {
                match editar_biblioteca(move || biblioteca::salvar(registro, None, None, false))
                    .await
                {
                    Ok(colecao) => resultado.colecao = Some(colecao),
                    Err(erro) => resultado.aviso = Some(erro),
                }
            }
            resultado.mensagem = mensagem;
            resultado.reconsultar = true;
        }
        Acao::Editar {
            registro,
            anterior,
            atual,
        } => {
            textura::decodificar_skin(&registro.bytes, registro.variante)?;
            resultado.colecao = Some(
                editar_biblioteca(move || {
                    biblioteca::salvar(registro, Some(&anterior), atual.as_deref(), false)
                })
                .await?,
            );
            resultado.mensagem = "Skin salva atualizada.".into();
        }
        Acao::Capa(capa) => {
            skin::equipar_capa(conta.access_token, capa.clone()).await?;
            if let Some(mut visual) = anterior {
                for atual in &mut visual.cosmeticos.capes {
                    atual.state = if Some(&atual.id) == capa.as_ref() {
                        "ACTIVE"
                    } else {
                        "INACTIVE"
                    }
                    .into();
                }
                visual.atualizado_em = 0;
                resultado.visual = Some(Visual::nova(visual)?);
            }
            resultado.mensagem = "Visual atualizado.".into();
            resultado.reconsultar = true;
        }
        Acao::Excluir(id) => {
            resultado.colecao = Some(editar_biblioteca(move || biblioteca::excluir(&id)).await?);
            resultado.mensagem = "Skin excluída da lista.".into();
        }
    }
    if let Some(visual) = &resultado.visual {
        let uuid = conta.uuid;
        let fonte = visual.fonte.clone();
        let _ = tokio::task::spawn_blocking(move || biblioteca::salvar_previa(&uuid, &fonte)).await;
    }
    Ok(resultado)
}

async fn editar_biblioteca(
    editar: impl FnOnce() -> Result<Vec<SkinSalva>, String> + Send + 'static,
) -> Result<Vec<CartaoSkin>, String> {
    tokio::task::spawn_blocking(move || editar().map(cartoes))
        .await
        .map_err(|erro| erro.to_string())?
}
