use std::{
    io::Cursor,
    sync::{Arc, LazyLock, OnceLock},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, linear_color_stop, linear_gradient, px, rgb, rgba, AppContext, Background, Context,
    Div, FontWeight, Image, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, StyledImage, Window,
};
use image::{imageops, ImageFormat, Rgba, RgbaImage};
use rand::seq::IteratorRandom;
use rust_embed::RustEmbed;
use serde::Deserialize;

use super::{assets, Launcher};
use crate::{
    aplicacao::instancias_basicas,
    interface::{
        componentes::{acao, icone, painel, Dica},
        rolagem,
    },
};

#[derive(RustEmbed)]
#[folder = "assets/instance-icons/"]
struct Arquivos;

#[derive(Deserialize)]
struct Fundo<'a> {
    id: &'a str,
    nome: &'a str,
    topo: &'a str,
    base: &'a str,
}

impl Fundo<'_> {
    fn cores(&self) -> (u32, u32) {
        (cor_catalogo(self.topo), cor_catalogo(self.base))
    }

    fn gradiente(&self) -> Background {
        let (topo, base) = self.cores();
        linear_gradient(
            180.,
            linear_color_stop(rgb(topo), 0.),
            linear_color_stop(rgb(base), 1.),
        )
    }
}

fn cor_catalogo(cor: &str) -> u32 {
    u32::from_str_radix(cor.trim_start_matches('#'), 16).expect("cor do catálogo de ícones")
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Simbolo<'a> {
    id: &'a str,
    nome: &'a str,
    arquivo: &'a str,
    #[serde(default)]
    excluir_da_aleatorizacao: bool,
    #[serde(skip)]
    previa: OnceLock<Option<Arc<Image>>>,
}

impl Simbolo<'_> {
    fn previa(&self) -> Option<Arc<Image>> {
        self.previa
            .get_or_init(|| assets::formato_imagem(assets::simbolo(self.arquivo)?.to_vec()))
            .clone()
    }
}

#[derive(Deserialize)]
struct Catalogo<'a> {
    #[serde(borrow)]
    fundos: Vec<Fundo<'a>>,
    #[serde(borrow)]
    simbolos: Vec<Simbolo<'a>>,
    #[serde(borrow)]
    bloqueadas: Vec<&'a str>,
}

static CATALOGO: LazyLock<Catalogo<'static>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/catalogoIcones.json"))
        .expect("catálogo compartilhado de ícones")
});

#[derive(Clone, Copy, Eq, PartialEq)]
struct Combinacao {
    fundo: usize,
    simbolo: usize,
}

impl Default for Combinacao {
    fn default() -> Self {
        Self {
            fundo: CATALOGO.fundos.iter().position(|f| f.id == "roxo").unwrap(),
            simbolo: CATALOGO
                .simbolos
                .iter()
                .position(|s| s.id == "grass-block")
                .unwrap(),
        }
    }
}

impl Combinacao {
    fn aleatoria(self) -> Self {
        CATALOGO
            .fundos
            .iter()
            .enumerate()
            .flat_map(|(fundo, cor)| {
                CATALOGO
                    .simbolos
                    .iter()
                    .enumerate()
                    .filter(move |(_, simbolo)| {
                        !simbolo.excluir_da_aleatorizacao
                            && !CATALOGO
                                .bloqueadas
                                .contains(&format!("{}:{}", cor.id, simbolo.id).as_str())
                    })
                    .map(move |(simbolo, _)| Self { fundo, simbolo })
            })
            .filter(|opcao| *opcao != self)
            .choose(&mut rand::thread_rng())
            .unwrap_or(self)
    }

    fn exportar(self) -> Result<String, String> {
        const TAMANHO: u32 = 256;
        let (topo, base) = CATALOGO.fundos[self.fundo].cores();
        let cor = |deslocamento| {
            (
                ((topo >> deslocamento) & 0xff_u32) as f32,
                ((base >> deslocamento) & 0xff_u32) as f32,
            )
        };
        let [vermelho, verde, azul] = [cor(16), cor(8), cor(0)];
        let mut imagem = RgbaImage::from_fn(TAMANHO, TAMANHO, |_, y| {
            let posicao = (y as f32 + 0.5) / TAMANHO as f32;
            let misturar = |(a, b)| (a + (b - a) * posicao) as u8;
            Rgba([misturar(vermelho), misturar(verde), misturar(azul), 255])
        });
        let simbolo = &CATALOGO.simbolos[self.simbolo];
        let arquivo = Arquivos::get(simbolo.arquivo).ok_or("Símbolo indisponível.")?;
        let camada = image::load_from_memory_with_format(&arquivo.data, ImageFormat::Png)
            .map_err(|erro| erro.to_string())?
            .resize_exact(TAMANHO, TAMANHO, imageops::FilterType::Lanczos3)
            .into_rgba8();
        imageops::overlay(&mut imagem, &camada, 0, 0);

        let mut png = Vec::new();
        let mut codificador = png::Encoder::new(&mut png, TAMANHO, TAMANHO);
        codificador.set_color(png::ColorType::Rgba);
        let fundo = CATALOGO.fundos[self.fundo].id;
        codificador
            .add_text_chunk("DomeLauncherIcon".into(), format!("{fundo}:{}", simbolo.id))
            .map_err(|erro| erro.to_string())?;
        codificador
            .write_header()
            .and_then(|mut gravador| gravador.write_image_data(imagem.as_raw()))
            .map_err(|erro| erro.to_string())?;
        Ok(format!("data:image/png;base64,{}", STANDARD.encode(png)))
    }

    fn do_png(fonte: &str) -> Option<Self> {
        let bytes = STANDARD
            .decode(fonte.strip_prefix("data:image/png;base64,")?)
            .ok()?;
        let leitor = png::Decoder::new(Cursor::new(bytes)).read_info().ok()?;
        let combinacao = leitor
            .info()
            .uncompressed_latin1_text
            .iter()
            .find(|texto| texto.keyword == "DomeLauncherIcon")?;
        let (fundo, simbolo) = combinacao.text.split_once(':')?;
        Some(Self {
            fundo: CATALOGO.fundos.iter().position(|opcao| opcao.id == fundo)?,
            simbolo: CATALOGO
                .simbolos
                .iter()
                .position(|opcao| opcao.id == simbolo)?,
        })
    }
}

pub(super) fn gerar_icone_aleatorio() -> Result<String, String> {
    Combinacao::default().aleatoria().exportar()
}

pub(super) fn imagem_data_url(url: &str) -> Option<Arc<Image>> {
    let (_, dados) = url.split_once(";base64,")?;
    assets::formato_imagem(STANDARD.decode(dados).ok()?)
}

#[derive(Clone)]
pub(super) enum Destino {
    Projeto(u64),
    Criacao(gpui::EntityId),
    Instancia(String),
}

pub(super) struct EditorIcone {
    id: uuid::Uuid,
    destino: Destino,
    ocupado: bool,
    combinacao: Combinacao,
    imagem: Option<Arc<Image>>,
    usando_imagem: bool,
    arquivo: Option<String>,
    erro: Option<String>,
}

impl EditorIcone {
    fn novo(destino: Destino, imagem: Option<Arc<Image>>, fonte: Option<&str>) -> Self {
        let combinacao = if matches!(destino, Destino::Instancia(_)) {
            fonte.and_then(Combinacao::do_png)
        } else {
            None
        };
        Self {
            id: uuid::Uuid::new_v4(),
            destino,
            ocupado: false,
            combinacao: combinacao.unwrap_or_default(),
            usando_imagem: combinacao.is_none() && (imagem.is_some() || fonte.is_some()),
            imagem,
            arquivo: None,
            erro: None,
        }
    }

    fn previa(&self, tamanho: f32, raio: f32) -> Div {
        let fundo = &CATALOGO.fundos[self.combinacao.fundo];
        let imagem = if self.usando_imagem {
            self.imagem.clone()
        } else {
            CATALOGO.simbolos[self.combinacao.simbolo].previa()
        };
        div()
            .size(px(tamanho))
            .flex_shrink_0()
            .rounded(px(raio))
            .border_1()
            .border_color(rgba(0xffffff26))
            .overflow_hidden()
            .when(!self.usando_imagem, |previa| previa.bg(fundo.gradiente()))
            .children(imagem.map(|imagem| img(imagem).size_full().object_fit(ObjectFit::Cover)))
    }
}

impl Launcher {
    pub(super) fn abrir_editor_icone(
        &mut self,
        destino: Destino,
        imagem: Option<Arc<Image>>,
        fonte: Option<String>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editor_icone.is_some() {
            return;
        }
        let editor = EditorIcone::novo(destino, imagem, fonte.as_deref());
        let id = editor.id;
        if let Some(fonte) = fonte.filter(|_| editor.usando_imagem && editor.imagem.is_none()) {
            let tarefa = self
                .runtime
                .spawn(async move { assets::imagem_instancia(&fonte).await });
            cx.spawn(async move |tela, cx| {
                if let Ok(Some(imagem)) = tarefa.await {
                    let _ = tela.update(cx, |tela, cx| {
                        if let Some(editor) = tela
                            .editor_icone
                            .as_mut()
                            .filter(|editor| editor.id == id && editor.arquivo.is_none())
                        {
                            editor.imagem = Some(imagem);
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
        }
        self.editor_icone = Some(editor);
        self.foco.focus(janela);
        cx.notify();
    }

    pub(super) fn fechar_editor_icone(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(editor) = &self.editor_icone else {
            return false;
        };
        if !editor.ocupado {
            self.editor_icone = None;
            cx.notify();
        }
        true
    }

    fn editar_icone(&mut self, editar: impl FnOnce(&mut EditorIcone), cx: &mut Context<Self>) {
        if let Some(editor) = self.editor_icone.as_mut().filter(|editor| !editor.ocupado) {
            editar(editor);
            editor.erro = None;
            cx.notify();
        }
    }

    fn escolher_imagem_icone(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_icone.as_mut().filter(|editor| !editor.ocupado) else {
            return;
        };
        let id = editor.id;
        let limite = (!matches!(editor.destino, Destino::Projeto(_))).then_some(8 * 1024 * 1024);
        editor.ocupado = true;
        editor.erro = None;
        let arquivos = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Escolher imagem do ícone".into()),
        });
        let runtime = self.runtime.clone();
        cx.spawn(async move |tela, cx| {
            let resultado = match arquivos.await {
                Ok(Ok(Some(caminhos))) => {
                    if let Some(caminho) = caminhos.into_iter().next() {
                        runtime
                            .spawn_blocking(move || {
                                let arquivo = std::fs::File::open(caminho)
                                    .map_err(|erro| erro.to_string())?;
                                use std::io::Read as _;
                                let maximo = limite.unwrap_or(u64::MAX);
                                let mut bytes = Vec::new();
                                arquivo
                                    .take(maximo.saturating_add(1))
                                    .read_to_end(&mut bytes)
                                    .map_err(|erro| erro.to_string())?;
                                if bytes.len() as u64 > maximo {
                                    return Err("A imagem deve ter no máximo 8 MB.".into());
                                }
                                foto_png(&bytes).map(Some)
                            })
                            .await
                            .map_err(|erro| erro.to_string())
                            .and_then(|r| r)
                    } else {
                        Ok(None)
                    }
                }
                Ok(Ok(None)) => Ok(None),
                _ => Err("Não foi possível abrir o seletor de arquivos.".into()),
            };
            let _ = tela.update(cx, |tela, cx| {
                if let Some(editor) = tela.editor_icone.as_mut().filter(|editor| editor.id == id) {
                    editor.ocupado = false;
                    match resultado {
                        Ok(Some(arquivo)) => {
                            editor.imagem = imagem_data_url(&arquivo);
                            editor.arquivo = Some(arquivo);
                            editor.usando_imagem = true;
                        }
                        Ok(None) => {}
                        Err(erro) => editor.erro = Some(erro),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn salvar_icone(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_icone.as_mut().filter(|editor| !editor.ocupado) else {
            return;
        };
        let id = editor.id;
        let combinado = (!editor.usando_imagem).then_some(editor.combinacao);
        let arquivo = editor.arquivo.clone();
        if combinado.is_none() && arquivo.is_none() {
            self.fechar_editor_icone(cx);
            return;
        }
        let destino = editor.destino.clone();
        let estado = self.estado.clone();
        editor.ocupado = true;
        editor.erro = None;
        let tarefa = self.runtime.spawn(async move {
            let png = match combinado {
                Some(combinacao) => tokio::task::spawn_blocking(move || combinacao.exportar())
                    .await
                    .map_err(|erro| erro.to_string())??,
                None => arquivo.ok_or("Nenhuma imagem selecionada.")?,
            };
            if let Destino::Instancia(id) = &destino {
                let estado = estado.ok_or("Os dados do launcher ainda não estão disponíveis.")?;
                instancias_basicas::update_instance_icon(&estado, id.clone(), png.clone()).await?;
            }
            Ok::<_, String>((destino, png))
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let ativo = tela
                    .editor_icone
                    .as_ref()
                    .is_some_and(|editor| editor.id == id);
                match resultado {
                    Ok((destino, png)) => {
                        match destino {
                            Destino::Projeto(edicao) => tela.aplicar_icone_projeto(edicao, png),
                            Destino::Criacao(id) => {
                                if let Some(criacao) = tela
                                    .criacao
                                    .as_mut()
                                    .filter(|criacao| criacao.nome.entity_id() == id)
                                {
                                    criacao.aplicar_icone(png);
                                }
                            }
                            Destino::Instancia(_) => tela.recarregar_instancias(cx),
                        }
                        if ativo {
                            tela.editor_icone = None;
                        }
                    }
                    Err(erro) => {
                        if let Some(editor) =
                            tela.editor_icone.as_mut().filter(|editor| editor.id == id)
                        {
                            editor.ocupado = false;
                            editor.erro = Some(erro);
                        } else {
                            tela.mostrar_erro(erro, cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn modal_icone(
        &self,
        janela: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let estado = self.editor_icone.as_ref()?;
        let livre = !estado.ocupado;
        let tamanho = janela.viewport_size();
        let largura = (tamanho.width - px(32.)).min(px(1040.));
        let colunas = if tamanho.width < px(1060.) { 5 } else { 6 };
        let lado = (largura - px(264.) - px(10.) * f32::from(colunas - 1)) / f32::from(colunas);
        let tela = cx.entity().downgrade();
        let fechar = move |_: &gpui::ClickEvent, _: &mut Window, app: &mut gpui::App| {
            let _ = tela.update(app, |tela, cx| tela.fechar_editor_icone(cx));
        };
        let destaque = |selecionado| {
            if selecionado {
                self.acento().claro()
            } else {
                rgba(0xffffff1a)
            }
        };

        let fundos = CATALOGO
            .fundos
            .iter()
            .enumerate()
            .map(|(indice, fundo)| {
                let ativo = !estado.usando_imagem && estado.combinacao.fundo == indice;
                div()
                    .id(fundo.id)
                    .size(px(86.))
                    .flex_shrink_0()
                    .relative()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(destaque(ativo))
                    .bg(fundo.gradiente())
                    .when(ativo, |opcao| opcao.child(marca_selecao()))
                    .tooltip(move |_, app| app.new(|_| Dica(fundo.nome)).into())
                    .when(livre, |opcao| {
                        opcao
                            .cursor_pointer()
                            .on_click(cx.listener(move |tela, _, _, cx| {
                                tela.editar_icone(
                                    |estado| {
                                        estado.combinacao.fundo = indice;
                                        estado.usando_imagem = false;
                                    },
                                    cx,
                                );
                            }))
                    })
            })
            .collect::<Vec<_>>();
        let simbolos = CATALOGO
            .simbolos
            .iter()
            .enumerate()
            .map(|(indice, simbolo)| {
                let ativo = !estado.usando_imagem && estado.combinacao.simbolo == indice;
                div()
                    .id(simbolo.id)
                    .h(lado)
                    .relative()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(destaque(ativo))
                    .bg(rgb(0x151515))
                    .overflow_hidden()
                    .children(
                        simbolo
                            .previa()
                            .map(|imagem| img(imagem).size_full().object_fit(ObjectFit::Cover)),
                    )
                    .when(ativo, |opcao| opcao.child(marca_selecao()))
                    .tooltip(move |_, app| app.new(|_| Dica(simbolo.nome)).into())
                    .when(livre, |opcao| {
                        opcao
                            .cursor_pointer()
                            .on_click(cx.listener(move |tela, _, _, cx| {
                                tela.editar_icone(
                                    |estado| {
                                        estado.combinacao.simbolo = indice;
                                        estado.usando_imagem = false;
                                    },
                                    cx,
                                );
                            }))
                    })
            })
            .collect::<Vec<_>>();
        let opcoes = div()
            .min_w_0()
            .min_h_0()
            .flex_1()
            .bg(rgb(0x101010))
            .child(rolagem::suave(
                "simbolos-icone-projeto",
                div()
                    .h_full()
                    .child(
                        div()
                            .p_4()
                            .border_b_1()
                            .border_color(rgba(0xffffff1a))
                            .child(titulo("Fundo"))
                            .child(rolagem::suave_horizontal(
                                "fundos-icone-projeto",
                                div().w_full().flex().gap_2p5().pb_2().children(fundos),
                            )),
                    )
                    .child(
                        div()
                            .p_4()
                            .child(titulo("Símbolo"))
                            .child(div().grid().grid_cols(colunas).gap_2p5().children(simbolos)),
                    ),
            ));

        Some(
            div()
                .id("editor-icone")
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x000000cc))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id("fundo-editor-icone")
                        .absolute()
                        .inset_0()
                        .on_click(fechar.clone()),
                )
                .child(
                    painel()
                        .occlude()
                        .w(largura)
                        .h((tamanho.height - px(32.)).min(px(760.)))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .bg(rgb(0x151515))
                        .child(
                            div()
                                .h(px(64.))
                                .flex_shrink_0()
                                .px_5()
                                .flex()
                                .items_center()
                                .justify_between()
                                .border_b_1()
                                .border_color(rgba(0xffffff1a))
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .child("Editor de ícone"),
                                )
                                .child(
                                    acao("fechar-editor-icone", "Fechar", "fechar")
                                        .on_click(fechar.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_h_0()
                                .child(
                                    div()
                                        .w(px(230.))
                                        .flex_shrink_0()
                                        .flex()
                                        .flex_col()
                                        .gap_3()
                                        .p_5()
                                        .border_r_1()
                                        .border_color(rgba(0xffffff1a))
                                        .bg(rgb(0x121212))
                                        .child(
                                            painel()
                                                .p_4()
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap_3()
                                                .bg(rgb(0x181818))
                                                .child(estado.previa(132., 8.))
                                                .child(
                                                    div().flex().items_center().gap_2p5().children(
                                                        [40., 30., 20.]
                                                            .map(|size| estado.previa(size, 4.)),
                                                    ),
                                                ),
                                        )
                                        .child(
                                            acao("aleatorizar-icone", "Aleatorizar", "recarregar")
                                                .when(livre, |botao| {
                                                    botao.on_click(cx.listener(|tela, _, _, cx| {
                                                        tela.editar_icone(
                                                            |estado| {
                                                                estado.combinacao =
                                                                    estado.combinacao.aleatoria();
                                                                estado.usando_imagem = false;
                                                            },
                                                            cx,
                                                        );
                                                    }))
                                                }),
                                        )
                                        .child(acao("arquivo-icone", "Usar imagem", "upload").when(
                                            livre,
                                            |botao| {
                                                botao.on_click(cx.listener(|tela, _, _, cx| {
                                                    tela.escolher_imagem_icone(cx)
                                                }))
                                            },
                                        ))
                                        .children(estado.erro.as_ref().map(|erro| {
                                            div()
                                                .text_color(rgb(0xfca5a5))
                                                .text_xs()
                                                .child(SharedString::from(erro.clone()))
                                        })),
                                )
                                .child(opcoes),
                        )
                        .child(
                            div()
                                .min_h(px(62.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_2()
                                .px_5()
                                .py_3()
                                .border_t_1()
                                .border_color(rgba(0xffffff1a))
                                .bg(rgb(0x181818))
                                .child(
                                    acao("cancelar-icone", "Cancelar", "fechar").on_click(fechar),
                                )
                                .child(
                                    acao(
                                        "salvar-icone",
                                        if livre {
                                            "Salvar ícone"
                                        } else {
                                            "Preparando…"
                                        },
                                        "salvar",
                                    )
                                    .bg(self.acento().normal())
                                    .text_color(rgb(0))
                                    .when(!livre, |botao| botao.opacity(0.55))
                                    .when(livre, |botao| {
                                        botao.on_click(
                                            cx.listener(|tela, _, _, cx| tela.salvar_icone(cx)),
                                        )
                                    }),
                                ),
                        )
                        .map(|painel| {
                            crate::interface::animacoes::painel(
                                "abrir-icone",
                                painel,
                                largura,
                                0.04,
                                14.,
                            )
                        }),
                ),
        )
    }
}

fn titulo(rotulo: &'static str) -> Div {
    div().mb_3().font_weight(FontWeight::BOLD).child(rotulo)
}

fn marca_selecao() -> Div {
    div()
        .absolute()
        .top_2()
        .right_2()
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(0x34d399))
        .text_color(rgb(0))
        .child(icone("checagem", 13.))
}

pub(super) fn foto_png(imagem: &[u8]) -> Result<String, String> {
    use image::{imageops::FilterType, ImageFormat, ImageReader};
    let original = ImageReader::new(std::io::Cursor::new(imagem))
        .with_guessed_format()
        .map_err(|erro| erro.to_string())?;
    if !matches!(
        original.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ) {
        return Err("Escolha uma imagem PNG, JPEG ou WebP.".into());
    }
    let imagem = original
        .decode()
        .map_err(|erro| format!("Não foi possível ler a imagem: {erro}"))?;
    let mut saida = std::io::Cursor::new(Vec::new());
    imagem
        .resize_to_fill(256, 256, FilterType::Lanczos3)
        .write_to(&mut saida, ImageFormat::Png)
        .map_err(|erro| erro.to_string())?;
    Ok(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(saida.into_inner())
    ))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn carrega_os_simbolos_originais_e_exporta_icones_no_formato_da_api() {
        for simbolo in &CATALOGO.simbolos {
            let previa = simbolo.previa().unwrap();
            let tamanho = image::ImageReader::new(Cursor::new(&previa.bytes))
                .with_guessed_format()
                .unwrap()
                .into_dimensions()
                .unwrap();
            assert_eq!(tamanho, (192, 192), "{}", simbolo.arquivo);
        }
        let padrao = Combinacao::default();
        let png = padrao.exportar().unwrap();
        assert!(Combinacao::do_png(&png) == Some(padrao));
        let bytes = STANDARD
            .decode(png.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let imagem = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
            .unwrap()
            .into_rgba8();
        assert_eq!(imagem.dimensions(), (256, 256));
        assert_eq!(imagem.get_pixel(0, 0).0, [71, 57, 255, 255]);
        assert_ne!(imagem.get_pixel(128, 0), imagem.get_pixel(128, 128));
    }
}
