use std::{
    fs::File,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use gpui::Image;
use image::{ImageFormat, ImageReader};

use crate::launcher::Instance;

use super::assets;

pub(super) const LIMITE_MIDIA: u64 = 12 * 1024 * 1024;
const LIMITE_CAPTURA: u64 = 8 * 1024 * 1024;
pub(super) const TAMANHO_PAGINA: usize = 12;
const LIMITE_TOTAL: usize = 240;

pub(super) struct ImagemLocal {
    pub dados: String,
    pub previa: Arc<Image>,
}

#[derive(Clone)]
pub(super) struct Captura {
    pub id: String,
    pub nome: String,
    pub instancia_nome: String,
    pub criada_em: Option<SystemTime>,
    caminho: PathBuf,
}

impl Captura {
    pub(super) fn ler(&self) -> Result<ImagemLocal, String> {
        ler_imagem(&self.caminho, LIMITE_CAPTURA)
    }

    pub(super) fn previa(&self) -> Result<Arc<gpui::RenderImage>, String> {
        let (_, bytes) = bytes_imagem(&self.caminho, LIMITE_CAPTURA)?;
        let imagem = image::load_from_memory(&bytes).map_err(|_| "Imagem inválida.")?;
        let previa = if imagem.width().max(imagem.height()) > 480 {
            imagem.thumbnail(480, 480)
        } else {
            imagem
        };
        Ok(crate::skin::textura::para_gpui(previa.into_rgba8()))
    }
}

pub(super) fn ler_imagem(caminho: &Path, limite: u64) -> Result<ImagemLocal, String> {
    let (mime, bytes) = bytes_imagem(caminho, limite)?;
    let dados = format!("data:{mime};base64,{}", STANDARD.encode(&bytes));
    let previa = assets::formato_imagem(bytes).ok_or("Imagem inválida.")?;
    Ok(ImagemLocal { dados, previa })
}

fn bytes_imagem(caminho: &Path, limite: u64) -> Result<(&'static str, Vec<u8>), String> {
    if !caminho.metadata().is_ok_and(|arquivo| arquivo.is_file()) {
        return Err("Não foi possível localizar o arquivo de imagem.".into());
    }
    let arquivo = File::open(caminho).map_err(|erro| format!("Falha ao abrir imagem: {erro}"))?;
    let mut bytes = Vec::new();
    arquivo
        .take(limite + 1)
        .read_to_end(&mut bytes)
        .map_err(|erro| format!("Falha ao ler imagem: {erro}"))?;
    let imagem = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|_| "Não foi possível identificar o formato da imagem.")?;
    let mime = match imagem.format() {
        Some(ImageFormat::Png) => "image/png",
        Some(ImageFormat::Jpeg) => "image/jpeg",
        Some(ImageFormat::WebP) => "image/webp",
        _ => return Err("Escolha uma imagem PNG, JPEG ou WebP.".into()),
    };
    if bytes.len() as u64 > limite {
        return Err(format!(
            "A imagem deve ter até {} MiB.",
            limite / 1024 / 1024
        ));
    }
    let (largura, altura) = imagem.into_dimensions().map_err(|_| "Imagem inválida.")?;
    if u64::from(largura) * u64::from(altura) > 32_000_000 {
        return Err("A imagem é grande demais. Reduza a resolução.".into());
    }
    Ok((mime, bytes))
}

pub(super) fn capturas(instancias: &[Instance]) -> Vec<Captura> {
    let mut capturas = Vec::new();
    for instancia in instancias {
        let pasta = instancia.path.join("screenshots");
        if !pasta.symlink_metadata().is_ok_and(|pasta| pasta.is_dir()) {
            continue;
        }
        let Ok(entradas) = pasta.read_dir() else {
            continue;
        };
        for entrada in entradas.flatten() {
            let caminho = entrada.path();
            let extensao = caminho
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            if !matches!(
                extensao.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg"
            ) {
                continue;
            }
            let Ok(meta) = caminho.symlink_metadata() else {
                continue;
            };
            if !meta.is_file() || meta.len() > LIMITE_CAPTURA {
                continue;
            }
            let Some(nome) = caminho.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            capturas.push(Captura {
                id: format!("{}:{nome}", instancia.id),
                nome: nome.into(),
                instancia_nome: instancia.name.clone(),
                criada_em: meta.modified().ok(),
                caminho,
            });
        }
    }
    capturas.sort_by(|a, b| {
        b.criada_em
            .cmp(&a.criada_em)
            .then(a.caminho.cmp(&b.caminho))
    });
    let mut ids = std::collections::HashSet::new();
    capturas.retain(|captura| ids.insert(captura.id.clone()));
    capturas.truncate(LIMITE_TOTAL);
    capturas
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn galeria_reduz_apenas_a_previa_da_captura() {
        let pasta = tempfile::tempdir().unwrap();
        let caminho = pasta.path().join("mundo.png");
        image::RgbImage::new(1920, 1080).save(&caminho).unwrap();
        let original = std::fs::read(&caminho).unwrap();
        let captura = Captura {
            id: "mundo".into(),
            nome: "mundo".into(),
            instancia_nome: "teste".into(),
            criada_em: None,
            caminho,
        };
        let previa = captura.previa().unwrap();
        assert_eq!(previa.as_bytes(0).unwrap().len(), 480 * 270 * 4);
        let envio = captura.ler().unwrap();
        assert_eq!(
            envio.dados,
            format!("data:image/png;base64,{}", STANDARD.encode(original))
        );
    }
}
