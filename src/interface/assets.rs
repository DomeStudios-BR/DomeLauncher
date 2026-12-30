use gpui::{AssetSource, Image, ImageFormat, SharedString};
use serde::Deserialize;
use std::{borrow::Cow, collections::HashMap, sync::Arc, time::Duration};

#[derive(Deserialize)]
struct Icone {
    width: u16,
    height: u16,
    body: String,
}

pub(super) struct Assets(HashMap<String, Icone>);

impl Assets {
    pub fn carregar() -> anyhow::Result<Self> {
        let mut icones: HashMap<String, Icone> =
            serde_json::from_str(include_str!("../../assets/dadosIconesPixelados.json"))?;
        icones.extend(serde_json::from_str::<HashMap<String, Icone>>(
            include_str!("../../assets/editor-lucide.json"),
        )?);
        Ok(Self(icones))
    }
}

pub(super) fn simbolo(arquivo: &str) -> Option<&'static [u8]> {
    include!(concat!(env!("OUT_DIR"), "/miniaturas.rs"))
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let imagem: Option<&'static [u8]> = match path {
            "dome.png" => Some(include_bytes!("../../assets/icons/128x128@2x.png")),
            "grass-block.png" | "campfire.png" => simbolo(path),
            "perfil-banner.png" => Some(include_bytes!("../../assets/perfil-banner.png")),
            "perfil-avatar.svg" => Some(include_bytes!("../../assets/perfil-avatar.svg")),
            _ => None,
        };
        if let Some(imagem) = imagem {
            return Ok(Some(Cow::Borrowed(imagem)));
        }

        Ok(self.0.get(path).map(|icone| {
            Cow::Owned(
                format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}">{}</svg>"#,
                    icone.width, icone.height, icone.body
                )
                .into_bytes(),
            )
        }))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(self
            .0
            .keys()
            .filter(|nome| nome.starts_with(path))
            .cloned()
            .map(Into::into)
            .collect())
    }
}

pub(super) fn icone_dome() -> gpui::ImageSource {
    gpui::ImageSource::Resource(gpui::Resource::Embedded("dome.png".into()))
}

pub(super) fn fontes() -> Vec<Cow<'static, [u8]>> {
    [
        include_bytes!("../../assets/fonts/MinecraftSeven.ttf").as_slice(),
        include_bytes!("../../assets/fonts/MinecraftTen.ttf").as_slice(),
        include_bytes!("../../assets/fonts/Sora-Regular.ttf").as_slice(),
        include_bytes!("../../assets/fonts/Sora-Semibold.ttf").as_slice(),
        include_bytes!("../../assets/fonts/Sora-Bold.ttf").as_slice(),
    ]
    .into_iter()
    .map(Cow::Borrowed)
    .collect()
}

pub(super) fn formato_imagem(bytes: Vec<u8>) -> Option<Arc<Image>> {
    let formato = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ImageFormat::Png
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        ImageFormat::Jpeg
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        ImageFormat::Gif
    } else if bytes.get(8..12) == Some(b"WEBP") && bytes.starts_with(b"RIFF") {
        ImageFormat::Webp
    } else {
        return None;
    };
    Some(Arc::new(Image::from_bytes(formato, bytes)))
}

pub(super) fn cliente_http_imagens() -> Result<reqwest::Client, reqwest::Error> {
    static CLIENTE: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    if let Some(cliente) = CLIENTE.get() {
        return Ok(cliente.clone());
    }
    let cliente = reqwest::Client::builder()
        .pool_max_idle_per_host(2)
        .pool_idle_timeout(Duration::from_secs(6))
        .https_only(true)
        .timeout(Duration::from_secs(8))
        .build()?;
    Ok(CLIENTE.get_or_init(|| cliente).clone())
}

async fn baixar_bytes_imagem(cliente: &reqwest::Client, url: &str) -> anyhow::Result<Vec<u8>> {
    let mut resposta = cliente.get(url).send().await?.error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(parte) = resposta.chunk().await? {
        anyhow::ensure!(
            bytes.len() + parte.len() <= 8 * 1024 * 1024,
            "Imagem excede 8 MiB."
        );
        bytes.extend_from_slice(&parte);
    }
    Ok(bytes)
}

// A galeria, a busca e as notícias podem enviar os pixels diretamente ao GPUI.
// Os componentes que ainda recebem Image precisam da versão compactada.
static VAGAS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

fn gif(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

// O decodificador padrão mantém todos os quadros na resolução original.
// Preserve os tempos da animação e use uma capa estática se exceder o orçamento.
fn previa_gif(bytes: &[u8], lado: u32) -> Option<Arc<gpui::RenderImage>> {
    use image::{codecs::gif::GifDecoder, AnimationDecoder, Frame, ImageDecoder};

    let mut gif = GifDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let mut limites = image::Limits::default();
    limites.max_alloc = Some(64 * 1024 * 1024);
    gif.set_limits(limites).ok()?;
    let mut restantes = if lado <= 128 { 2 } else { 6 } * 1024 * 1024;
    let mut quadros = Vec::new();
    for quadro in gif.into_frames() {
        let quadro = quadro.ok()?;
        let atraso = quadro.delay();
        let mut pixels = quadro.into_buffer();
        if pixels.width().max(pixels.height()) > lado {
            pixels = image::DynamicImage::ImageRgba8(pixels)
                .thumbnail(lado, lado)
                .into_rgba8();
        }
        if pixels.len() > restantes || quadros.len() >= 512 {
            quadros.truncate(1);
            break;
        }
        restantes -= pixels.len();
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        quadros.push(Frame::from_parts(pixels, 0, 0, atraso));
    }
    (!quadros.is_empty()).then(|| Arc::new(gpui::RenderImage::new(quadros)))
}

fn pixels_miniatura(bytes: &[u8], lado: u32) -> Option<image::DynamicImage> {
    let mut leitor = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limites = image::Limits::default();
    limites.max_alloc = Some(96 * 1024 * 1024);
    leitor.limits(limites);
    let imagem = leitor.decode().ok()?;
    Some(if imagem.width().max(imagem.height()) <= lado {
        imagem
    } else {
        imagem.thumbnail(lado, lado)
    })
}

fn miniatura(bytes: Vec<u8>, lado: u32) -> Option<Arc<Image>> {
    use std::io::Cursor;
    let (w, h) = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    if w.max(h) <= lado && !gif(&bytes) {
        return formato_imagem(bytes);
    }
    if gif(&bytes) && w.max(h) <= lado {
        // GPUI conserva todos os quadros de Image. Preserve só animações leves.
        use image::{codecs::gif::GifDecoder, AnimationDecoder, ImageDecoder};
        let mut decoder = GifDecoder::new(Cursor::new(&bytes)).ok()?;
        let mut limites = image::Limits::default();
        limites.max_alloc = Some(16 * 1024 * 1024);
        decoder.set_limits(limites).ok()?;
        let maximo = (2 * 1024 * 1024 / (w as usize * h as usize * 4).max(1)).min(256);
        if decoder.into_frames().take(maximo + 1).count() <= maximo {
            return formato_imagem(bytes);
        }
    }
    let reduzida = pixels_miniatura(&bytes, lado)?;
    let mut png = Cursor::new(Vec::new());
    reduzida.write_to(&mut png, image::ImageFormat::Png).ok()?;
    formato_imagem(png.into_inner())
}

async fn reduzir(bytes: Vec<u8>, lado: u32) -> Option<Arc<Image>> {
    let vaga = VAGAS.acquire().await.ok()?;
    tokio::task::spawn_blocking(move || {
        let _vaga = vaga;
        miniatura(bytes, lado)
    })
    .await
    .ok()?
}

pub(super) async fn baixar_miniatura(url: &str, lado: u32) -> Option<Arc<Image>> {
    let cliente = cliente_http_imagens().ok()?;
    reduzir(baixar_bytes_imagem(&cliente, url).await.ok()?, lado).await
}

type TarefaMiniatura<K> = tokio::task::JoinHandle<(K, Option<Arc<gpui::RenderImage>>)>;

pub(super) fn carregador_miniaturas<K: Send + 'static>(
    runtime: tokio::runtime::Handle,
    lado: u32,
) -> impl Fn((K, String)) -> TarefaMiniatura<K> + 'static {
    move |(chave, url)| {
        runtime.spawn(async move {
            let carregar = async {
                let cliente = cliente_http_imagens().ok()?;
                let bytes = baixar_bytes_imagem(&cliente, &url).await.ok()?;
                let vaga = VAGAS.acquire().await.ok()?;
                tokio::task::spawn_blocking(move || {
                    let _vaga = vaga;
                    if gif(&bytes) {
                        return previa_gif(&bytes, lado);
                    }
                    let pixels = pixels_miniatura(&bytes, lado)?.into_rgba8();
                    Some(crate::skin::textura::para_gpui(pixels))
                })
                .await
                .ok()?
            };
            (chave, carregar.await)
        })
    }
}

pub(super) struct ClienteImagens {
    pub runtime: tokio::runtime::Handle,
    pub cliente: reqwest::Client,
}

impl gpui::http_client::HttpClient for ClienteImagens {
    fn type_name(&self) -> &'static str {
        "ClienteImagens"
    }

    fn user_agent(&self) -> Option<&gpui::http_client::http::HeaderValue> {
        None
    }

    fn proxy(&self) -> Option<&reqwest::Url> {
        None
    }

    fn send(
        &self,
        requisicao: gpui::http_client::Request<gpui::http_client::AsyncBody>,
    ) -> futures::future::BoxFuture<
        'static,
        anyhow::Result<gpui::http_client::Response<gpui::http_client::AsyncBody>>,
    > {
        use gpui::http_client::{Method, Response};
        let cliente = self.cliente.clone();
        let tarefa = self.runtime.spawn(async move {
            anyhow::ensure!(
                requisicao.method() == Method::GET,
                "Requisição de imagem inválida."
            );
            let bytes = baixar_bytes_imagem(&cliente, &requisicao.uri().to_string()).await?;
            Ok(Response::new(bytes.into()))
        });
        Box::pin(async move { tarefa.await? })
    }
}

pub(super) async fn imagem_instancia(fonte: &str) -> Option<Arc<Image>> {
    if fonte.starts_with("https://") {
        return baixar_miniatura(fonte, 192).await;
    }
    reduzir(bytes_embutidos(fonte)?, 192).await
}

pub(super) fn imagem_embutida(fonte: &str) -> Option<Arc<Image>> {
    miniatura(bytes_embutidos(fonte)?, 128)
}

fn bytes_embutidos(fonte: &str) -> Option<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let (tipo, dados) = fonte.split_once(',')?;
    if !matches!(
        tipo,
        "data:image/png;base64" | "data:image/jpeg;base64" | "data:image/webp;base64"
    ) {
        return None;
    }
    if dados.len() > 12 * 1024 * 1024 {
        return None;
    }
    STANDARD.decode(dados).ok()
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn limita_quadros_do_gif_sem_apagar_animacoes_pequenas() {
        use image::{codecs::gif::GifEncoder, Frame, RgbaImage};
        for (total, esperado) in [(3, 3), (33, 1)] {
            let mut bytes = Vec::new();
            GifEncoder::new(&mut bytes)
                .encode_frames((0..total).map(|_| Frame::new(RgbaImage::new(128, 128))))
                .unwrap();
            let imagem = previa_gif(&bytes, 128).unwrap();
            assert_eq!(imagem.frame_count(), esperado);
            let mini = miniatura(bytes.clone(), 128).unwrap();
            assert_eq!(gif(&mini.bytes), total == 3);
            let reduzida = miniatura(bytes.clone(), 64).unwrap();
            assert_eq!(
                image::load_from_memory(&reduzida.bytes).unwrap().width(),
                64
            );
            assert_eq!(
                previa_gif(&bytes, 64).unwrap().as_bytes(0).unwrap().len(),
                64 * 64 * 4
            );
        }
    }

    #[test]
    fn miniatura_preserva_proporcao_transparencia_e_imagens_pequenas() {
        let original = image::RgbaImage::from_pixel(640, 360, image::Rgba([20, 40, 60, 128]));
        let mut png = Cursor::new(Vec::new());
        original
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let bytes = png.into_inner();
        assert_eq!(miniatura(bytes.clone(), 768).unwrap().bytes, bytes);
        let previa = miniatura(bytes, 192).unwrap();
        let pixels = image::load_from_memory(&previa.bytes).unwrap().into_rgba8();
        assert_eq!(pixels.dimensions(), (192, 108));
        assert_eq!(pixels.get_pixel(0, 0)[3], 128);
        assert!(miniatura(vec![0; 10], 128).is_none());
    }
}
