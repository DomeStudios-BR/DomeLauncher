use gpui::{App, Asset, ImageAssetLoader, ImageCacheError, ImageSource, RenderImage, Resource};
use std::future::Future;
use std::sync::Arc;

// O maior avatar do menu mede 46 px. Use a mesma prévia em todas as linhas,
// inclusive com escala 2x, sem guardar o original no cache global do GPUI.
const LADO: u32 = 96;
struct Miniatura;

pub(super) fn fonte(url: String) -> ImageSource {
    let recurso = Resource::Uri(url.into());
    ImageSource::Custom(Arc::new(move |janela, cx| {
        janela.use_asset::<Miniatura>(&recurso, cx)
    }))
}

impl Asset for Miniatura {
    type Source = Resource;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(source: Resource, cx: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        let carregar = ImageAssetLoader::load(source, cx);
        async move {
            let imagem = carregar.await?;
            Ok(reduzir(&imagem).unwrap_or(imagem))
        }
    }
}

fn reduzir(imagem: &RenderImage) -> Option<Arc<RenderImage>> {
    use image::{Frame, ImageBuffer, Rgba};
    let tamanho = imagem.size(0);
    let largura = u32::from(tamanho.width);
    let altura = u32::from(tamanho.height);
    let maior = largura.max(altura);
    if maior <= LADO || largura == 0 || altura == 0 {
        return None;
    }
    let dimensao = |v: u32| ((v as u64 * LADO as u64 / maior as u64) as u32).max(1);
    let mut frames = Vec::with_capacity(imagem.frame_count());
    for i in 0..imagem.frame_count() {
        // O redimensionamento preserva a ordem BGRA e o tempo de cada quadro.
        let original = ImageBuffer::<Rgba<u8>, _>::from_raw(largura, altura, imagem.as_bytes(i)?)?;
        let pixels = image::imageops::thumbnail(&original, dimensao(largura), dimensao(altura));
        frames.push(Frame::from_parts(pixels, 0, 0, imagem.delay(i)));
    }
    Some(Arc::new(RenderImage::new(frames)))
}

#[test]
fn reduz_sem_trocar_canais_proporcao_ou_duracao() {
    use image::{Delay, Frame, Rgba, RgbaImage};
    let frames: Vec<_> = [40, 75]
        .map(|ms| {
            Frame::from_parts(
                RgbaImage::from_pixel(256, 128, Rgba([20, 80, 90, 255])),
                0,
                0,
                Delay::from_numer_denom_ms(ms, 1),
            )
        })
        .into();
    let original = RenderImage::new(frames);
    let previa = reduzir(&original).unwrap();
    assert_eq!(previa.frame_count(), 2);
    assert_eq!(previa.size(0), gpui::size(96.into(), 48.into()));
    assert_eq!(previa.delay(1), original.delay(1));
    assert_eq!(&previa.as_bytes(0).unwrap()[..4], &[20, 80, 90, 255]);
    assert!(reduzir(&previa).is_none());
}
