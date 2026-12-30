use serde::{Deserialize, Serialize};
use url::Url;

pub const ARGUMENTO: &str = "--janela-oauth";
const LIMITE_MENSAGEM: u64 = 32 * 1024;

#[derive(Clone, Copy, Deserialize, Serialize)]
pub enum Provedor {
    Microsoft,
    Discord,
}

impl Provedor {
    fn titulo(self) -> &'static str {
        match self {
            Self::Microsoft => "Entrar na Microsoft",
            Self::Discord => "Entrar com Discord",
        }
    }

    fn altura(self) -> f64 {
        match self {
            Self::Microsoft => 600.,
            Self::Discord => 650.,
        }
    }

    fn host_login(self) -> &'static str {
        match self {
            Self::Microsoft => "login.live.com",
            Self::Discord => "discord.com",
        }
    }
}

#[derive(Deserialize, Serialize)]
struct Pedido {
    provedor: Provedor,
    login: String,
    retorno: String,
}

fn https(url: &Url) -> bool {
    url.scheme() == "https" && url.username().is_empty() && url.password().is_none()
}

fn e_retorno(url: &Url, destino: &Url) -> bool {
    https(url) && url.origin() == destino.origin() && url.path() == destino.path()
}

/// Abre a página oficial em um processo auxiliar. URLs e códigos só passam pelos pipes.
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub async fn autenticar(provedor: Provedor, login: Url, retorno: Url) -> Result<Url, String> {
    use std::process::Stdio;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::process::Command;

    let processo = || "Não foi possível abrir a janela de autenticação.".to_owned();
    let pedido = Pedido {
        provedor,
        login: login.into(),
        retorno: retorno.to_string(),
    };
    let mut mensagem = serde_json::to_vec(&pedido).map_err(|_| processo())?;
    mensagem.push(b'\n');
    let executavel = std::env::current_exe().map_err(|_| processo())?;
    #[cfg(all(target_os = "linux", feature = "oauth-externo"))]
    let executavel = executavel.with_file_name("dome-oauth");
    let mut filho = Command::new(executavel)
        .arg(ARGUMENTO)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| processo())?;
    let mut entrada = filho.stdin.take().ok_or_else(processo)?;
    entrada.write_all(&mensagem).await.map_err(|_| processo())?;

    let mut resposta = Vec::new();
    filho
        .stdout
        .take()
        .ok_or_else(processo)?
        .take(LIMITE_MENSAGEM + 1)
        .read_to_end(&mut resposta)
        .await
        .map_err(|_| processo())?;
    if resposta.len() as u64 > LIMITE_MENSAGEM {
        return Err("A resposta da autenticação excedeu o limite esperado.".into());
    }
    let status = filho.wait().await.map_err(|_| processo())?;
    drop(entrada);
    if !status.success() {
        return Err(processo());
    }
    if resposta.is_empty() {
        return Err("O login foi cancelado.".into());
    }
    let url = serde_json::from_slice::<String>(&resposta)
        .ok()
        .and_then(|texto| Url::parse(&texto).ok())
        .filter(|url| e_retorno(url, &retorno));
    url.ok_or_else(|| "O endereço de retorno da autenticação é inválido.".into())
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub fn executar() -> anyhow::Result<()> {
    use anyhow::ensure;
    use std::io::{self, BufRead, BufReader, Read, Write};
    use tao::{
        dpi::LogicalSize,
        event::{Event, WindowEvent},
        event_loop::{ControlFlow, EventLoopBuilder},
        platform::run_return::EventLoopExtRunReturn,
        window::WindowBuilder,
    };
    use wry::{NewWindowResponse, WebViewBuilder};

    enum Evento {
        Retorno(String),
        Navegar(String),
        Encerrar,
    }

    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
    {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }

    let mut entrada = BufReader::new(io::stdin());
    let mut mensagem = Vec::new();
    (&mut entrada)
        .take(LIMITE_MENSAGEM + 1)
        .read_until(b'\n', &mut mensagem)?;
    ensure!(mensagem.len() as u64 <= LIMITE_MENSAGEM);
    let pedido: Pedido = serde_json::from_slice(&mensagem)?;
    let login = Url::parse(&pedido.login)?;
    let destino = Url::parse(&pedido.retorno)?;
    ensure!(
        https(&login)
            && https(&destino)
            && login.host_str() == Some(pedido.provedor.host_login())
            && login.port_or_known_default() == Some(443)
    );

    let mut eventos = EventLoopBuilder::<Evento>::with_user_event().build();
    let janela = WindowBuilder::new();
    #[cfg(windows)]
    let janela = {
        use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
        let icone = tao::window::Icon::from_resource(1, None).ok();
        janela
            .with_window_icon(icone.clone())
            .with_taskbar_icon(icone)
    };
    let janela = janela
        .with_title(pedido.provedor.titulo())
        .with_inner_size(LogicalSize::new(500., pedido.provedor.altura()))
        .build(&eventos)?;
    let navegar = eventos.create_proxy();
    let concluir = eventos.create_proxy();
    let vigiar = eventos.create_proxy();
    let builder = WebViewBuilder::new()
        .with_url(login.as_str())
        .with_incognito(true)
        .with_devtools(false)
        .with_navigation_handler(move |texto| {
            let Ok(url) = Url::parse(&texto) else {
                return false;
            };
            if e_retorno(&url, &destino) {
                let _ = concluir.send_event(Evento::Retorno(texto));
                return false;
            }
            https(&url)
        })
        .with_new_window_req_handler(move |url, _| {
            if Url::parse(&url).is_ok_and(|url| https(&url)) {
                let _ = navegar.send_event(Evento::Navegar(url));
            }
            NewWindowResponse::Deny
        })
        .with_download_started_handler(|_, _| false);

    #[cfg(target_os = "linux")]
    let webview = {
        use anyhow::Context as _;
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(
            janela
                .default_vbox()
                .context("Janela de login indisponível")?,
        )?
    };
    #[cfg(target_os = "windows")]
    let webview = builder.build(&janela)?;

    // Se o launcher fechar, o pipe se fecha e a janela de autenticação o acompanha.
    std::thread::spawn(move || {
        let _ = entrada.read(&mut [0]);
        let _ = vigiar.send_event(Evento::Encerrar);
    });

    let mut retorno = None;
    eventos.run_return(|evento, _, fluxo| {
        *fluxo = ControlFlow::Wait;
        match evento {
            Event::UserEvent(Evento::Retorno(url)) => {
                retorno = Some(url);
                *fluxo = ControlFlow::Exit;
            }
            Event::UserEvent(Evento::Navegar(url)) => {
                let _ = webview.load_url(&url);
            }
            Event::UserEvent(Evento::Encerrar)
            | Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *fluxo = ControlFlow::Exit;
            }
            _ => {}
        }
    });
    if let Some(retorno) = retorno {
        let mut saida = io::stdout().lock();
        serde_json::to_writer(&mut saida, &retorno)?;
        saida.flush()?;
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn executar() -> anyhow::Result<()> {
    anyhow::bail!("Janela de autenticação indisponível nesta plataforma.")
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub async fn autenticar(_: Provedor, _: Url, _: Url) -> Result<Url, String> {
    Err("Janela de autenticação indisponível nesta plataforma.".into())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn limita_retorno_a_origem_e_ao_caminho_configurados() {
        let destino = Url::parse("https://login.live.com/oauth20_desktop.srf").unwrap();
        for texto in [
            "http://login.live.com/oauth20_desktop.srf?code=ok",
            "https://login.live.com:8443/oauth20_desktop.srf?code=ok",
            "https://login.live.com.example.org/oauth20_desktop.srf?code=ok",
            "https://login.live.com/ppsecure/post.srf?code=ok",
            "https://user@login.live.com/oauth20_desktop.srf?code=ok",
        ] {
            assert!(!e_retorno(&Url::parse(texto).unwrap(), &destino));
        }
        assert!(e_retorno(
            &Url::parse("https://login.live.com/oauth20_desktop.srf?code=ok").unwrap(),
            &destino,
        ));
    }
}
