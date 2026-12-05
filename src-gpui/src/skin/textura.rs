use std::io::Cursor;
use std::sync::{Arc, LazyLock};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use gpui::RenderImage;
use image::{imageops, Frame, ImageFormat, ImageReader, RgbaImage};
use serde::Deserialize;

use super::Variante;

pub(crate) const LIMITE_BYTES: usize = 1024 * 1024;

#[derive(Deserialize)]
pub(crate) struct SkinPadrao {
    pub name: String,
    pub variant: Variante,
    #[serde(rename = "textureUrl", deserialize_with = "textura_embutida")]
    pub png: Arc<[u8]>,
}

fn textura_embutida<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Arc<[u8]>, D::Error> {
    let url = String::deserialize(d)?;
    let codificado = url
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(|| serde::de::Error::custom("Textura padrão inválida"))?;
    STANDARD
        .decode(codificado)
        .map(Into::into)
        .map_err(serde::de::Error::custom)
}

pub(crate) static SKINS_PADRAO: LazyLock<Vec<SkinPadrao>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/assets/skinsPadrao.json"))
        .expect("A coleção de skins padrão faz parte do launcher")
});

fn png(bytes: &[u8]) -> Result<RgbaImage, String> {
    if bytes.len() > LIMITE_BYTES {
        return Err("A textura deve ter no máximo 1 MB.".into());
    }
    let mut leitor = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let mut limites = image::Limits::default();
    limites.max_image_width = Some(1024);
    limites.max_image_height = Some(1024);
    limites.max_alloc = Some(8 * 1024 * 1024);
    leitor.limits(limites);
    leitor
        .decode()
        .map(|imagem| imagem.to_rgba8())
        .map_err(|_| "Não foi possível ler a textura PNG.".into())
}

pub(crate) fn decodificar_skin(bytes: &[u8], variante: Variante) -> Result<RgbaImage, String> {
    let imagem = png(bytes)?;
    if imagem.dimensions() == (64, 64) {
        return Ok(imagem);
    }
    if imagem.dimensions() != (64, 32) || variante == Variante::Slim {
        return Err(
            "A skin deve ser PNG de 64 × 64 pixels. O modelo normal também aceita 64 × 32 pixels."
                .into(),
        );
    }

    // Skins antigas têm uma metade da textura. Os membros esquerdos espelham os direitos.
    let mut expandida = RgbaImage::new(64, 64);
    imageops::replace(&mut expandida, &imagem, 0, 0);
    for (origem, destino) in [([0, 16], [16, 48]), ([40, 16], [32, 48])] {
        for (x, y, sx, sy, largura, altura) in [
            (4, 0, 4, 0, 4, 4),
            (8, 0, 8, 0, 4, 4),
            (0, 4, 8, 4, 4, 12),
            (4, 4, 4, 4, 4, 12),
            (8, 4, 0, 4, 4, 12),
            (12, 4, 12, 4, 4, 12),
        ] {
            let face = imageops::crop_imm(&imagem, origem[0] + sx, origem[1] + sy, largura, altura)
                .to_image();
            imageops::replace(
                &mut expandida,
                &imageops::flip_horizontal(&face),
                i64::from(destino[0] + x),
                i64::from(destino[1] + y),
            );
        }
    }
    Ok(expandida)
}

pub(crate) fn decodificar_capa(bytes: &[u8]) -> Result<RgbaImage, String> {
    let imagem = png(bytes)?;
    if imagem.width() < 64 || imagem.width() != imagem.height() * 2 {
        return Err("As dimensões da textura da capa são inválidas.".into());
    }
    Ok(imagem)
}

pub(crate) fn para_gpui(mut imagem: RgbaImage) -> Arc<RenderImage> {
    for pixel in imagem.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(imagem)]))
}

pub(crate) fn miniatura_capa(capa: &RgbaImage) -> Arc<RenderImage> {
    let escala = capa.width() / 64;
    let face = imageops::crop_imm(capa, 12 * escala, escala, 10 * escala, 16 * escala).to_image();
    para_gpui(imageops::resize(
        &face,
        60,
        96,
        imageops::FilterType::Nearest,
    ))
}

pub(crate) fn miniatura_skin(skin: &RgbaImage, variante: Variante) -> Arc<RenderImage> {
    let mut miniatura = RgbaImage::new(64, 128);
    let braco = if variante == Variante::Slim { 3 } else { 4 };
    let partes = [
        ([8, 8], [40, 8], [4, 0], [8, 8]),
        ([20, 20], [20, 36], [4, 8], [8, 12]),
        ([4, 20], [4, 36], [4, 20], [4, 12]),
        ([20, 52], [4, 52], [8, 20], [4, 12]),
        ([44, 20], [44, 36], [4 - braco, 8], [braco, 12]),
        ([36, 52], [52, 52], [12, 8], [braco, 12]),
    ];
    for camada in [false, true] {
        for (base, exterior, destino, dimensoes) in partes {
            let [x, y] = if camada { exterior } else { base };
            let [largura, altura] = dimensoes;
            let [dx, dy]: [u32; 2] = destino.map(|valor| valor * 4);
            let margem = if camada { 2 } else { 0 };
            let origem_x = dx.saturating_sub(margem);
            let origem_y = dy.saturating_sub(margem);
            let w = (dx + largura * 4 + margem).min(64) - origem_x;
            let h = (dy + altura * 4 + margem).min(128) - origem_y;
            let parte = imageops::crop_imm(skin, x, y, largura, altura).to_image();
            let parte = imageops::resize(&parte, w, h, imageops::FilterType::Nearest);
            imageops::overlay(&mut miniatura, &parte, origem_x.into(), origem_y.into());
        }
    }
    para_gpui(miniatura)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn carrega_as_nove_texturas_originais() {
        assert_eq!(SKINS_PADRAO.len(), 9);
        for skin in SKINS_PADRAO.iter() {
            let pixels = decodificar_skin(&skin.png, skin.variant).unwrap();
            assert_eq!(pixels.dimensions(), (64, 64));
            let miniatura = miniatura_skin(&pixels, skin.variant);
            assert_eq!(miniatura.as_bytes(0).unwrap().len(), 64 * 128 * 4);
        }
    }

    #[test]
    fn espelha_os_membros_da_skin_classica_legada() {
        let mut imagem = RgbaImage::new(64, 32);
        imagem.put_pixel(44, 20, image::Rgba([255, 0, 0, 255]));
        let mut arquivo = Cursor::new(Vec::new());
        imagem.write_to(&mut arquivo, ImageFormat::Png).unwrap();

        let moderna = decodificar_skin(arquivo.get_ref(), Variante::Classica).unwrap();
        assert_eq!(moderna.get_pixel(39, 52).0, [255, 0, 0, 255]);
        assert!(decodificar_skin(arquivo.get_ref(), Variante::Slim).is_err());
    }
}
