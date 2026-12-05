use std::sync::OnceLock;

use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use glam::{Mat4, Quat, Vec2, Vec3};
use gltf::animation::util::ReadOutputs;
use image::{Rgba, RgbaImage};

use super::Variante;

#[derive(Clone, Copy)]
pub(crate) struct Camera {
    pub giro: f32,
    pub altura: f32,
    pub distancia: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            giro: 0.,
            altura: (0.1_f32 / 4.2).atan(),
            distancia: 4.2_f32.hypot(0.1),
        }
    }
}

struct Vertice {
    posicao: Vec3,
    normal: Vec3,
    uv: Vec2,
}

struct Malha {
    vertices: Vec<Vertice>,
    indices: Vec<usize>,
    capa: bool,
    camada: bool,
}

#[derive(Clone, Copy)]
struct Transformacao {
    translacao: Vec3,
    rotacao: Quat,
    escala: Vec3,
}

struct No {
    transformacao: Transformacao,
    malhas: Vec<Malha>,
    filhos: Vec<usize>,
}

enum Chaves {
    Translacao(Vec<Vec3>),
    Rotacao(Vec<Quat>),
}

struct Canal {
    no: usize,
    tempos: Vec<f32>,
    chaves: Chaves,
}

struct Animacao {
    canais: Vec<Canal>,
    duracao: f32,
}

struct Modelo {
    nos: Vec<No>,
    raizes: Vec<usize>,
    repouso: Animacao,
    interacao: Animacao,
}

fn modelo(variante: Variante) -> Result<&'static Modelo> {
    static CLASSICO: OnceLock<Result<Modelo, String>> = OnceLock::new();
    static SLIM: OnceLock<Result<Modelo, String>> = OnceLock::new();

    let (cache, dados) = match variante {
        Variante::Classica => (
            &CLASSICO,
            include_bytes!("../../../src/assets/models/classic-player.gltf").as_slice(),
        ),
        Variante::Slim => (
            &SLIM,
            include_bytes!("../../../src/assets/models/slim-player.gltf").as_slice(),
        ),
    };
    cache
        .get_or_init(|| Modelo::carregar(dados).map_err(|erro| format!("{erro:#}")))
        .as_ref()
        .map_err(|erro| anyhow::anyhow!("{erro}"))
}

impl Modelo {
    fn carregar(arquivo: &[u8]) -> Result<Self> {
        // O exportador inclui uma animação vazia da câmera. Só lemos as duas animações do jogador.
        let documento = gltf::Gltf::from_slice_without_validation(arquivo)?.document;
        let buffer = documento
            .buffers()
            .next()
            .context("O modelo não tem geometria")?;
        let gltf::buffer::Source::Uri(uri) = buffer.source() else {
            bail!("O modelo não tem um buffer embutido");
        };
        let (_, dados) = uri.split_once(',').context("Buffer glTF inválido")?;
        let bytes = STANDARD.decode(dados)?;
        let buffer = |buffer: gltf::Buffer<'_>| (buffer.index() == 0).then_some(bytes.as_slice());

        let nos = documento
            .nodes()
            .map(|no| {
                let (translacao, rotacao, escala) = no.transform().decomposed();
                let transformacao = Transformacao {
                    translacao: translacao.into(),
                    rotacao: Quat::from_array(rotacao).normalize(),
                    escala: escala.into(),
                };
                let mut malhas = Vec::new();
                if let Some(malha) = no.mesh() {
                    let camada = no.name().is_some_and(|nome| nome.ends_with("_Layer"));
                    for primitiva in malha.primitives() {
                        let leitor = primitiva.reader(buffer);
                        let posicoes = leitor.read_positions().context("Modelo sem posições")?;
                        let normais = leitor.read_normals().context("Modelo sem normais")?;
                        let uvs = leitor
                            .read_tex_coords(0)
                            .context("Modelo sem coordenadas UV")?
                            .into_f32();
                        let indices = leitor
                            .read_indices()
                            .context("Modelo sem índices")?
                            .into_u32()
                            .map(|indice| indice as usize)
                            .collect();
                        let vertices = posicoes
                            .zip(normais)
                            .zip(uvs)
                            .map(|((p, n), uv)| Vertice {
                                posicao: p.into(),
                                normal: n.into(),
                                uv: uv.into(),
                            })
                            .collect();
                        malhas.push(Malha {
                            vertices,
                            indices,
                            capa: primitiva.material().name() == Some("cape"),
                            camada,
                        });
                    }
                }
                Ok(No {
                    transformacao,
                    malhas,
                    filhos: no.children().map(|filho| filho.index()).collect(),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let raizes = documento
            .default_scene()
            .or_else(|| documento.scenes().next())
            .context("Modelo sem cena")?
            .nodes()
            .map(|no| no.index())
            .collect();

        let carregar_animacao = |nome| -> Result<Animacao> {
            let animacao = documento
                .animations()
                .find(|animacao| animacao.name() == Some(nome))
                .with_context(|| format!("Modelo sem animação {nome}"))?;
            let mut duracao = 0_f32;
            let canais = animacao
                .channels()
                .map(|canal| {
                    let leitor = canal.reader(buffer);
                    let tempos: Vec<_> = leitor
                        .read_inputs()
                        .context("Animação sem tempos")?
                        .collect();
                    duracao = duracao.max(*tempos.last().context("Animação vazia")?);
                    let chaves = match leitor.read_outputs().context("Animação sem valores")? {
                        ReadOutputs::Translations(valores) => {
                            Chaves::Translacao(valores.map(Vec3::from).collect())
                        }
                        ReadOutputs::Rotations(valores) => Chaves::Rotacao(
                            valores
                                .into_f32()
                                .map(|q| Quat::from_array(q).normalize())
                                .collect(),
                        ),
                        _ => bail!("Tipo de animação inesperado"),
                    };
                    Ok(Canal {
                        no: canal.target().node().index(),
                        tempos,
                        chaves,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Animacao { canais, duracao })
        };

        Ok(Self {
            nos,
            raizes,
            repouso: carregar_animacao("idle")?,
            interacao: carregar_animacao("interact")?,
        })
    }

    fn transformacoes(&self, tempo: f32, interagindo: bool) -> Vec<Transformacao> {
        let mut atual: Vec<_> = self.nos.iter().map(|no| no.transformacao).collect();
        let animacao = if interagindo {
            &self.interacao
        } else {
            &self.repouso
        };
        let tempo = if interagindo {
            tempo.min(animacao.duracao)
        } else {
            tempo % animacao.duracao
        };
        for canal in &animacao.canais {
            let fim = canal
                .tempos
                .partition_point(|chave| *chave <= tempo)
                .min(canal.tempos.len() - 1);
            let inicio = fim.saturating_sub(1);
            let intervalo = canal.tempos[fim] - canal.tempos[inicio];
            let fator = if intervalo > 0. {
                ((tempo - canal.tempos[inicio]) / intervalo).clamp(0., 1.)
            } else {
                0.
            };
            match &canal.chaves {
                Chaves::Translacao(valores) => {
                    atual[canal.no].translacao = valores[inicio].lerp(valores[fim], fator)
                }
                Chaves::Rotacao(valores) => {
                    atual[canal.no].rotacao = valores[inicio].slerp(valores[fim], fator)
                }
            }
        }
        atual
    }
}

#[derive(Clone, Copy)]
struct PontoProjetado {
    tela: Vec2,
    profundidade: f32,
    inverso_w: f32,
    uv: Vec2,
}

struct Quadro {
    imagem: RgbaImage,
    profundidades: Vec<f32>,
    projecao: Mat4,
    luz: Vec3,
}

impl Quadro {
    fn desenhar_no(
        &mut self,
        modelo: &Modelo,
        indice: usize,
        anterior: Mat4,
        transformacoes: &[Transformacao],
        skin: &RgbaImage,
        capa: Option<&RgbaImage>,
    ) {
        let no = &modelo.nos[indice];
        let atual = transformacoes[indice];
        let mundo = anterior
            * Mat4::from_scale_rotation_translation(atual.escala, atual.rotacao, atual.translacao);
        let matriz = self.projecao * mundo;
        for malha in &no.malhas {
            let textura = if malha.capa { capa } else { Some(skin) };
            let Some(textura) = textura else { continue };
            let pontos: Vec<_> = malha
                .vertices
                .iter()
                .map(|vertice| {
                    let coordenadas = matriz * vertice.posicao.extend(1.);
                    let inverso_w = coordenadas.w.recip();
                    let normalizadas = coordenadas.truncate() * inverso_w;
                    PontoProjetado {
                        tela: Vec2::new(
                            (normalizadas.x + 1.) * self.imagem.width() as f32 * 0.5,
                            (1. - normalizadas.y) * self.imagem.height() as f32 * 0.5,
                        ),
                        profundidade: normalizadas.z,
                        inverso_w,
                        uv: vertice.uv,
                    }
                })
                .collect();
            for indice in malha.indices.as_chunks::<3>().0 {
                let [a, b, c] = [pontos[indice[0]], pontos[indice[1]], pontos[indice[2]]];
                let normal = mundo
                    .transform_vector3(malha.vertices[indice[0]].normal)
                    .normalize_or_zero();
                let intensidade = (1.5 + 1.5 * normal.dot(self.luz).max(0.)) / std::f32::consts::PI;
                self.triangulo([a, b, c], textura, intensidade, malha);
            }
        }
        for filho in &no.filhos {
            self.desenhar_no(modelo, *filho, mundo, transformacoes, skin, capa);
        }
    }

    fn triangulo(
        &mut self,
        [a, b, c]: [PontoProjetado; 3],
        textura: &RgbaImage,
        luz: f32,
        malha: &Malha,
    ) {
        if a.inverso_w <= 0. || b.inverso_w <= 0. || c.inverso_w <= 0. {
            return;
        }
        let area = (b.tela - a.tela).perp_dot(c.tela - a.tela);
        if area.abs() < 0.001 || (!malha.capa && area > 0.) {
            return;
        }
        let sombreamento = luz.powf(1. / 2.2);
        let minimo = a.tela.min(b.tela).min(c.tela).floor().max(Vec2::ZERO);
        let maximo = a.tela.max(b.tela).max(c.tela).ceil().min(Vec2::new(
            self.imagem.width() as f32,
            self.imagem.height() as f32,
        ));
        for y in minimo.y as u32..maximo.y as u32 {
            for x in minimo.x as u32..maximo.x as u32 {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let wb = (p - a.tela).perp_dot(c.tela - a.tela) / area;
                let wc = (b.tela - a.tela).perp_dot(p - a.tela) / area;
                let wa = 1. - wb - wc;
                if wa < 0. || wb < 0. || wc < 0. {
                    continue;
                }
                let z = wa * a.profundidade + wb * b.profundidade + wc * c.profundidade;
                let indice = (y * self.imagem.width() + x) as usize;
                if !(-1. ..=1.).contains(&z) || z >= self.profundidades[indice] {
                    continue;
                }

                let wa = wa * a.inverso_w;
                let wb = wb * b.inverso_w;
                let wc = wc * c.inverso_w;
                let uv = (wa * a.uv + wb * b.uv + wc * c.uv) / (wa + wb + wc);
                let px = ((uv.x * textura.width() as f32) as u32).min(textura.width() - 1);
                let py = ((uv.y * textura.height() as f32) as u32).min(textura.height() - 1);
                let cor = textura.get_pixel(px, py).0;
                if cor[3] < 26 {
                    continue;
                }
                let cor = Rgba([
                    (f32::from(cor[0]) * sombreamento) as u8,
                    (f32::from(cor[1]) * sombreamento) as u8,
                    (f32::from(cor[2]) * sombreamento) as u8,
                    if malha.camada || malha.capa {
                        cor[3]
                    } else {
                        255
                    },
                ]);
                image::Pixel::blend(self.imagem.get_pixel_mut(x, y), &cor);
                self.profundidades[indice] = z;
            }
        }
    }
}

pub(crate) fn renderizar(
    variante: Variante,
    skin: &RgbaImage,
    capa: Option<&RgbaImage>,
    camera: Camera,
    tamanho: (u32, u32),
    tempo: f32,
    interagindo: bool,
) -> Result<RgbaImage> {
    anyhow::ensure!(skin.width() > 0 && skin.height() > 0);
    let modelo = modelo(variante)?;
    let (largura, altura) = tamanho;
    let alvo = Vec3::Y;
    let plano = camera.distancia * camera.altura.cos();
    let posicao = alvo
        + Vec3::new(
            plano * camera.giro.sin(),
            camera.distancia * camera.altura.sin(),
            plano * camera.giro.cos(),
        );
    let projecao = Mat4::perspective_rh_gl(
        45_f32.to_radians(),
        largura as f32 / altura as f32,
        0.1,
        100.,
    );
    let visao = Mat4::look_at_rh(posicao, alvo, Vec3::Y);
    let mut quadro = Quadro {
        imagem: RgbaImage::new(largura, altura),
        profundidades: vec![f32::INFINITY; (largura * altura) as usize],
        projecao: projecao * visao,
        luz: Vec3::new(-3., 5., 4.).normalize(),
    };
    let transformacoes = modelo.transformacoes(tempo, interagindo);
    for raiz in &modelo.raizes {
        quadro.desenhar_no(
            modelo,
            *raiz,
            Mat4::from_rotation_y(std::f32::consts::PI / 8.),
            &transformacoes,
            skin,
            capa,
        );
    }
    Ok(quadro.imagem)
}

pub(crate) fn duracao_interacao(variante: Variante) -> f32 {
    modelo(variante).map_or(0., |modelo| modelo.interacao.duracao)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn renderiza_os_modelos_embutidos_com_capa_e_animacao() {
        let skin = RgbaImage::from_pixel(64, 64, Rgba([192, 160, 128, 255]));
        let capa = RgbaImage::from_pixel(64, 32, Rgba([255, 0, 0, 255]));
        let camera = Camera {
            giro: std::f32::consts::PI,
            ..Camera::default()
        };
        for variante in [Variante::Classica, Variante::Slim] {
            let modelo =
                renderizar(variante, &skin, Some(&capa), camera, (240, 400), 0., false).unwrap();
            let sem_capa =
                renderizar(variante, &skin, None, camera, (240, 400), 0., false).unwrap();
            let animado = renderizar(variante, &skin, None, camera, (240, 400), 0.5, true).unwrap();
            let vermelhos = modelo
                .pixels()
                .filter(|pixel| pixel[0] > 120 && pixel[1] == 0 && pixel[3] > 0)
                .count();
            assert!(vermelhos > 300, "Capa invisível para {variante:?}");
            assert!(sem_capa.pixels().filter(|pixel| pixel[3] != 0).count() > 2_000);
            assert_ne!(sem_capa, animado);
        }
    }
}
