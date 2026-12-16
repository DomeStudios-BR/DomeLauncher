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

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let imagem: Option<&'static [u8]> = match path {
            "dome.png" => Some(include_bytes!("../../assets/icons/icon.png")),
            "grass-block.png" => Some(include_bytes!(
                "../../public/perfil-comunidade/assets/icons/grass-block.png"
            )),
            "campfire.png" => Some(include_bytes!(
                "../../public/perfil-comunidade/assets/icons/campfire.png"
            )),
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
    reqwest::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(8))
        .build()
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

pub(super) async fn baixar_imagem(url: &str) -> Option<Arc<Image>> {
    let client = cliente_http_imagens().ok()?;
    formato_imagem(baixar_bytes_imagem(&client, url).await.ok()?)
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
        return baixar_imagem(fonte).await;
    }
    imagem_embutida(fonte)
}

pub(super) fn imagem_embutida(fonte: &str) -> Option<Arc<Image>> {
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
    formato_imagem(STANDARD.decode(dados).ok()?)
}
