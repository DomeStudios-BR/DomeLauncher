use std::time::Duration;

use cargo_packager_updater::{
    Config, Update, UpdateFormat, UpdaterBuilder, WindowsConfig, WindowsUpdateInstallMode,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, Context, Div, FontWeight, InteractiveElement, ParentElement,
    StatefulInteractiveElement, Styled,
};

use super::{
    componentes::{acao, painel},
    Launcher,
};

const MANIFESTO: &str =
    "https://github.com/DomeStudios-BR/DomeLauncher/releases/download/gpui-latest/latest.json";
const CHAVE_PUBLICA: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDMzQUVGRTFGODhFNDgzMUEKUldRYWcrU0lILzZ1TTVUQW9IWEdpU2FNdEhsQjhkWGJZWFd1cm82S3NranZ5RGMveWtramdDQUIK";
const ORIGEM_ARTEFATOS: &str = "/DomeStudios-BR/DomeLauncher/releases/download/";

#[derive(Default)]
pub(super) struct Estado {
    oferta: Option<Update>,
    progresso: Option<String>,
    erro: Option<String>,
    reiniciar: bool,
}

impl Estado {
    pub(super) fn instalando(&self) -> bool {
        self.progresso.is_some()
    }
}

fn formato_local() -> Option<UpdateFormat> {
    if cfg!(debug_assertions) {
        return None;
    }
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("APPIMAGE").map(|_| UpdateFormat::AppImage)
    }
    #[cfg(target_os = "windows")]
    {
        Some(UpdateFormat::Nsis)
    }
}

impl Launcher {
    pub(super) fn consultar_atualizacao(&mut self, cx: &mut Context<Self>) {
        let Some(formato) = formato_local() else {
            return;
        };
        let tarefa = self.runtime.spawn_blocking(move || buscar(formato));
        cx.spawn(async move |tela, cx| {
            if let Ok(Ok(Some(oferta))) = tarefa.await {
                let _ = tela.update(cx, |tela, cx| {
                    tela.atualizacao.oferta = Some(oferta);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn pode_instalar_atualizacao(&self) -> bool {
        !self.atualizacao.instalando()
            && self.operacao.is_none()
            && !self.configuracoes_pendentes()
            && self.relato.is_none()
            && !self.social_dome.operacao_social_em_andamento()
    }

    fn instalar_atualizacao(&mut self, cx: &mut Context<Self>) {
        if !self.pode_instalar_atualizacao() {
            return;
        }
        let Some(oferta) = self.atualizacao.oferta.clone() else {
            return;
        };
        self.atualizacao.erro = None;
        self.atualizacao.progresso = Some("Baixando atualização…".into());
        self.operacao = Some("atualizacao-launcher".into());
        let (enviar, mut receber) = tokio::sync::watch::channel(String::new());
        let tarefa = self.runtime.spawn_blocking(move || {
            let baixados = std::cell::Cell::new(0u64);
            let pacote = oferta.download_extended(
                |parte, total| {
                    let valor = baixados.get().saturating_add(parte as u64);
                    baixados.set(valor);
                    if let Some(total) = total.filter(|total| *total > 0) {
                        let porcentagem = valor.saturating_mul(100).saturating_div(total).min(100);
                        enviar.send_if_modified(|texto| {
                            let atual = format!("Baixando atualização… {porcentagem}%");
                            if *texto == atual {
                                return false;
                            }
                            *texto = atual;
                            true
                        });
                    }
                },
                || {
                    let _ = enviar.send("Conferindo assinatura…".into());
                },
            )?;
            let _ = enviar.send("Instalando atualização…".into());
            let arquivo =
                super::novidades::Novidades::preparar(&oferta.version, oferta.body.as_deref()).ok();
            let resultado = oferta.install(pacote);
            if resultado.is_err() {
                if let Some(arquivo) = arquivo {
                    let _ = std::fs::remove_file(arquivo);
                }
            }
            resultado
        });
        cx.spawn(async move |tela, cx| {
            while receber.changed().await.is_ok() {
                let texto = receber.borrow_and_update().clone();
                let _ = tela.update(cx, |tela, cx| {
                    tela.atualizacao.progresso = Some(texto);
                    cx.notify();
                });
            }
            let resposta = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r.map_err(|erro| erro.to_string()));
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                tela.atualizacao.progresso = None;
                match resposta {
                    Ok(()) => tela.atualizacao.reiniciar = true,
                    Err(erro) => {
                        tela.atualizacao.erro = Some(format!("Não foi possível atualizar. {erro}"))
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn banner_atualizacao(&self, cx: &mut Context<Self>) -> Option<Div> {
        let oferta = self.atualizacao.oferta.as_ref()?;
        let reiniciar = self.atualizacao.reiniciar;
        let instalando = self.atualizacao.instalando();
        let habilitado = self.pode_instalar_atualizacao();
        Some(
            div()
                .absolute()
                .inset_0()
                .when(instalando, |area| area.occlude().bg(gpui::rgba(0x00000080)))
                .when(!instalando, |area| area.h(px(0.)))
                .px_6()
                .pt(px(84.))
                .child(
                    painel()
                        .id("atualizacao-launcher")
                        .occlude()
                        .mx_auto()
                        .max_w(px(760.))
                        .p_4()
                        .bg(rgb(0x101010))
                        .border_color(self.acento().fundo(100))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BLACK)
                                .text_color(self.acento().claro())
                                .child(if reiniciar {
                                    "ATUALIZAÇÃO INSTALADA"
                                } else {
                                    "ATUALIZAÇÃO DISPONÍVEL"
                                }),
                        )
                        .child(div().text_sm().child(format!(
                            "A versão {} do launcher já está pronta.",
                            oferta.version
                        )))
                        .children(
                            self.atualizacao
                                .progresso
                                .as_ref()
                                .map(|texto| div().text_xs().child(texto.clone())),
                        )
                        .children(self.atualizacao.erro.as_ref().map(|erro| {
                            div()
                                .text_color(rgb(0xfca5a5))
                                .text_xs()
                                .child(erro.clone())
                        }))
                        .when(!instalando, |painel| {
                            painel.child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .when(!reiniciar, |linha| {
                                        linha.child(
                                            acao("adiar-atualizacao", "Depois", "fechar").on_click(
                                                cx.listener(|tela, _, _, cx| {
                                                    tela.atualizacao.oferta = None;
                                                    tela.atualizacao.erro = None;
                                                    cx.notify();
                                                }),
                                            ),
                                        )
                                    })
                                    .child(
                                        acao(
                                            "instalar-atualizacao",
                                            if reiniciar {
                                                "Reiniciar"
                                            } else {
                                                "Atualizar agora"
                                            },
                                            "download",
                                        )
                                        .when(!reiniciar && !habilitado, |b| b.opacity(0.45))
                                        .when(
                                            reiniciar || habilitado,
                                            |b| {
                                                b.text_color(self.acento().claro()).on_click(
                                                    cx.listener(move |tela, _, _, cx| {
                                                        if reiniciar {
                                                            #[cfg(target_os = "linux")]
                                        REINICIAR.store(true, std::sync::atomic::Ordering::Relaxed);
                                                            cx.quit();
                                                        } else {
                                                            tela.instalar_atualizacao(cx);
                                                        }
                                                    }),
                                                )
                                            },
                                        ),
                                    ),
                            )
                        }),
                ),
        )
    }
}

fn buscar(formato: UpdateFormat) -> anyhow::Result<Option<Update>> {
    let config = Config {
        endpoints: vec![MANIFESTO.parse()?],
        pubkey: CHAVE_PUBLICA.into(),
        windows: Some(WindowsConfig {
            install_mode: Some(WindowsUpdateInstallMode::Quiet),
            ..Default::default()
        }),
    };
    let versao = env!("CARGO_PKG_VERSION").parse()?;
    let oferta = UpdaterBuilder::new(versao, config)
        .timeout(Duration::from_secs(30))
        .build()?
        .check()?;
    Ok(oferta
        .filter(|oferta| {
            matches!(
                (formato, oferta.format),
                (UpdateFormat::AppImage, UpdateFormat::AppImage)
                    | (UpdateFormat::Nsis, UpdateFormat::Nsis)
            ) && oferta.download_url.scheme() == "https"
                && oferta.download_url.domain() == Some("github.com")
                && oferta
                    .download_url
                    .path()
                    .strip_prefix(ORIGEM_ARTEFATOS)
                    .and_then(|resto| resto.split_once('/'))
                    .is_some_and(|(tag, _)| tag.starts_with("gpui-v"))
        })
        .map(|mut oferta| {
            oferta.timeout = Some(Duration::from_secs(600));
            oferta
        }))
}

#[cfg(target_os = "linux")]
static REINICIAR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(target_os = "linux")]
pub(super) fn reiniciar_appimage() -> anyhow::Result<()> {
    if !REINICIAR.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(());
    }
    use std::os::unix::process::CommandExt;
    let imagem =
        std::env::var_os("APPIMAGE").ok_or_else(|| anyhow::anyhow!("AppImage não identificado"))?;
    Err(std::process::Command::new(imagem)
        .env_remove("APPDIR")
        .env_remove("APPIMAGE")
        .env_remove("ARGV0")
        .exec()
        .into())
}

#[cfg(test)]
mod testes {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };

    use super::*;

    const CHAVE_TESTE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDVFNzQzRDU5NDVDMTk0M0QKUldROWxNRkZXVDEwWHYrZy9hMHB5bzBEV21qNE9mSjZsaFdFSEpjdTlRZ1lvcXVpNmZQZmtHRkUK";
    const ASSINATURA_TESTE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIGNhcmdvLXBhY2thZ2VyIHNlY3JldCBrZXkKUlVROWxNRkZXVDEwWG1tZ0tINWFJTDhpOXZmdG94VjcrbHlTejNqYlAxQzJiclRhT3QzSWhwcTdKYlQ2UFROcDRyRDQ5WXZtOEptaVJUWE1LdWoySmpaYTJycGJyc3kvYUFRPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk2NTIzODQzCWZpbGU6cGFjb3RlLkFwcEltYWdlClRnZEE5aFlKWnU2L1pHSXYrbkZxQjJsckROeVJOMlMyV29rbDhFcWZIZ1l2eGFrbG1hb1V0a0JrL0xMTVJzVzd0bGNPSVRXYzU5dDBnb2hHSHZTckNRPT0K";
    const PACOTE_TESTE: &str = "Dome GPUI — pacote de teste";

    fn baixar_fixture(pacote: &'static str) -> cargo_packager_updater::Result<Vec<u8>> {
        let servidor = TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = format!("http://{}", servidor.local_addr().unwrap());
        let manifesto = serde_json::json!({
            "version": "9.0.0",
            "platforms": {
                "dome-teste": {
                    "signature": ASSINATURA_TESTE,
                    "url": format!("{endereco}/pacote.AppImage"),
                    "format": "appimage",
                }
            }
        })
        .to_string();
        let servir = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut conexao, _) = servidor.accept().unwrap();
                let mut primeira = String::new();
                let mut entrada = BufReader::new(&mut conexao);
                entrada.read_line(&mut primeira).unwrap();
                for linha in entrada.lines() {
                    if linha.unwrap().is_empty() {
                        break;
                    }
                }
                let (tipo, corpo) = if primeira.contains("/latest.json ") {
                    ("application/json", manifesto.as_bytes())
                } else {
                    ("application/octet-stream", pacote.as_bytes())
                };
                write!(conexao, "HTTP/1.1 200 OK\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corpo.len()).unwrap();
                conexao.write_all(corpo).unwrap();
            }
        });
        let atualizacao = UpdaterBuilder::new(
            "1.0.0".parse().unwrap(),
            Config {
                endpoints: vec![format!("{endereco}/latest.json").parse().unwrap()],
                pubkey: CHAVE_TESTE.into(),
                ..Config::default()
            },
        )
        .target("dome-teste")
        .timeout(Duration::from_secs(4))
        .build()?
        .check()?
        .unwrap();
        let resultado = atualizacao.download();
        servir.join().unwrap();
        resultado
    }

    #[test]
    fn aceita_pacote_assinado_e_rejeita_alteracao_antes_de_instalar() {
        assert_eq!(
            baixar_fixture(PACOTE_TESTE).unwrap(),
            PACOTE_TESTE.as_bytes()
        );
        assert!(baixar_fixture("Pacote alterado").is_err());
    }
}
