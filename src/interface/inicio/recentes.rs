use super::*;
use crate::{
    comandos::{
        instancia_sistema::{self, ServerInfo},
        mundos_instancia,
    },
    interface::{instancia::endereco_servidor, Pagina},
    launcher::Instance,
};
use chrono::{DateTime, Datelike, Local, Utc};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

mod tela;

#[derive(Default)]
pub(in crate::interface) struct Recentes {
    cartoes: Vec<Cartao>,
    ocultos: HashMap<String, String>,
    status: HashMap<String, Estado>,
    consulta: u64,
    pub(in crate::interface) menu: Option<String>,
}

struct Estado {
    resposta: Result<ServerInfo, String>,
    atualizado: Instant,
    imagem: Option<Arc<gpui::Image>>,
}

struct Cartao {
    id: String,
    chave: String,
    partida: String,
    tipo: Tipo,
}

enum Tipo {
    Instancia,
    Mundo(String),
    Servidor(ServerInfo),
}

fn tempo_relativo(valor: &str, agora: DateTime<Utc>) -> String {
    let Ok(data) = DateTime::parse_from_rfc3339(valor) else {
        return "data indisponível".into();
    };
    let minutos = agora.signed_duration_since(data).num_minutes();
    match minutos {
        ..=0 => "agora".into(),
        1..=59 => format!("há {minutos} min"),
        60..=1439 => format!("há {}h", minutos / 60),
        1440..=2879 => "há 1 dia".into(),
        2880..=10079 => format!("há {} dias", minutos / 1440),
        10080..=20159 => "há 1 semana".into(),
        20160..=50399 => format!("há {} semanas", minutos / 10080),
        _ => {
            let data = data.with_timezone(&Local);
            let meses = [
                "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.",
                "nov.", "dez.",
            ];
            format!("{:02} de {}", data.day(), meses[data.month0() as usize])
        }
    }
}

fn montar(instancias: Vec<Instance>) -> Vec<Cartao> {
    let mut especificos = Vec::new();
    let mut demais = Vec::new();
    for i in instancias {
        let cartao = |tipo, chave| Cartao {
            id: i.id.clone(),
            chave,
            partida: i.last_played.clone().unwrap_or_default(),
            tipo,
        };
        let antes = especificos.len();
        if let Some(s) = instancia_sistema::servidores_da_instancia(&i)
            .ok()
            .and_then(|l| l.into_iter().next())
        {
            let chave = format!("servidor-{}-{}-{}", i.id, s.address, s.port);
            especificos.push(cartao(Tipo::Servidor(s), chave));
        }
        if let Some(pasta) = mundos_instancia::pastas_mundos(&i.path.join("saves"))
            .ok()
            .and_then(|l| l.into_iter().next())
        {
            let nome = pasta
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            especificos.push(cartao(
                Tipo::Mundo(nome),
                format!("mundo-{}-{}", i.id, pasta.display()),
            ));
        }
        if especificos.len() == antes {
            demais.push(cartao(Tipo::Instancia, format!("instancia-{}", i.id)));
        }
    }
    especificos.extend(demais);
    especificos
}

impl Recentes {
    fn caminho() -> std::path::PathBuf {
        crate::launcher::pasta_dados_launcher().join("volte-a-jogar.json")
    }
    pub(in crate::interface) fn carregar() -> Self {
        let ocultos = std::fs::read(Self::caminho())
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        Self {
            ocultos,
            ..Self::default()
        }
    }
    fn visiveis(&self) -> impl Iterator<Item = &Cartao> {
        self.cartoes
            .iter()
            .filter(|c| self.ocultos.get(&c.chave) != Some(&c.partida))
            .take(6)
    }
}

impl Launcher {
    pub(in crate::interface) fn carregar_recentes(&mut self, cx: &mut Context<Self>) {
        self.recentes.menu = None;
        self.recentes.consulta += 1;
        if self.pagina != Pagina::Inicio {
            return;
        }
        let revisao = self.recentes.consulta;
        let mut instancias: Vec<_> = self
            .instancias
            .iter()
            .filter(|i| i.last_played.is_some())
            .collect();
        instancias.sort_by_cached_key(|i| {
            std::cmp::Reverse(
                i.last_played
                    .as_deref()
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok()),
            )
        });
        let instancias = instancias.into_iter().take(6).cloned().collect();
        let tarefa = self.runtime.spawn_blocking(move || montar(instancias));
        cx.spawn(async move |tela, cx| {
            let Ok(cartoes) = tarefa.await else { return };
            let _ = tela.update(cx, |t, cx| {
                if t.recentes.consulta != revisao {
                    return;
                }
                t.recentes
                    .status
                    .retain(|k, _| cartoes.iter().any(|c| &c.chave == k));
                t.recentes.cartoes = cartoes;
                t.consultar_recentes(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::interface) fn acompanhar_recentes(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |tela, cx| loop {
            cx.background_executor()
                .timer(Duration::from_secs(30))
                .await;
            if tela
                .update(cx, |t, cx| {
                    if t.pagina == Pagina::Inicio {
                        t.consultar_recentes(cx);
                        if !t.recentes.cartoes.is_empty() {
                            cx.notify()
                        }
                    }
                })
                .is_err()
            {
                break;
            }
        })
        .detach();
    }

    fn consultar_recentes(&self, cx: &mut Context<Self>) {
        for c in self.recentes.visiveis() {
            let Tipo::Servidor(s) = &c.tipo else { continue };
            if self
                .recentes
                .status
                .get(&c.chave)
                .is_some_and(|estado| estado.atualizado.elapsed() < Duration::from_secs(15))
            {
                continue;
            }
            let chave = c.chave.clone();
            let revisao = self.recentes.consulta;
            let endereco = endereco_servidor(s);
            let icone = s.icon.clone();
            let runtime = self.runtime.clone();
            let tarefa = self.runtime.spawn(async move {
                // A consulta do protocolo Minecraft usa sockets bloqueantes.
                let ping = tokio::task::spawn_blocking(move || {
                    runtime.block_on(instancia_sistema::ping_server(endereco))
                });
                let resposta = match tokio::time::timeout(Duration::from_secs(7), ping).await {
                    Ok(Ok(r)) => r,
                    Ok(Err(e)) => Err(e.to_string()),
                    Err(_) => Err("Tempo esgotado ao verificar servidor".into()),
                };
                let fonte = resposta
                    .as_ref()
                    .ok()
                    .and_then(|s| s.icon.as_ref())
                    .or(icone.as_ref());
                let imagem = match fonte {
                    Some(valor) if valor.starts_with("data:image/") => {
                        assets::imagem_instancia(valor).await
                    }
                    _ => None,
                };
                Estado {
                    resposta,
                    atualizado: Instant::now(),
                    imagem,
                }
            });
            cx.spawn(async move |tela, cx| {
                let Ok(estado) = tarefa.await else { return };
                let _ = tela.update(cx, |t, cx| {
                    if t.recentes.consulta == revisao {
                        t.recentes.status.insert(chave, estado);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    fn remover_recente(&mut self, chave: String, partida: String, cx: &mut Context<Self>) {
        self.recentes.menu = None;
        self.recentes.ocultos.insert(chave, partida);
        let caminho = Recentes::caminho();
        if let Err(e) = serde_json::to_vec(&self.recentes.ocultos)
            .map_err(std::io::Error::other)
            .and_then(|v| std::fs::write(caminho, v))
        {
            self.mostrar_erro(format!("Erro ao salvar itens ocultos: {e}"), cx);
        }
        self.consultar_recentes(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn ocultacao_expira_quando_joga_novamente() {
        let mut r = Recentes::default();
        r.cartoes.push(Cartao {
            id: "i".into(),
            chave: "mundo-i-m".into(),
            partida: "ontem".into(),
            tipo: Tipo::Mundo("m".into()),
        });
        r.ocultos.insert("mundo-i-m".into(), "ontem".into());
        assert_eq!(r.visiveis().count(), 0);
        r.cartoes[0].partida = "hoje".into();
        assert_eq!(r.visiveis().count(), 1);
    }
    #[test]
    fn tempo_da_ultima_partida() {
        let base = "2026-01-01T12:00:00Z";
        let agora = base.parse::<DateTime<Utc>>().unwrap();
        for (min, esperado) in [
            (0, "agora"),
            (59, "há 59 min"),
            (60, "há 1h"),
            (1440, "há 1 dia"),
            (10080, "há 1 semana"),
            (20160, "há 2 semanas"),
        ] {
            assert_eq!(
                tempo_relativo(base, agora + chrono::Duration::minutes(min)),
                esperado
            );
        }
    }
}
