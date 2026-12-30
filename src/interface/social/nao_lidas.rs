use std::{collections::HashMap, path::Path};

use rusqlite::{params, Connection};
use tokio::{
    runtime::Handle,
    sync::{mpsc, oneshot, watch},
};

pub(super) type Contagem = HashMap<String, u32>;
pub(super) type Atualizacao = Option<(u64, Contagem)>;

pub(super) struct Persistencia(mpsc::UnboundedSender<Comando>);

enum Comando {
    Ativar(Option<String>, u64),
    Receber(String),
    Ler(String),
    Encerrar(oneshot::Sender<()>),
}

impl Persistencia {
    pub(super) fn nova(runtime: &Handle) -> (Self, watch::Receiver<Atualizacao>) {
        let (enviar, receber) = mpsc::unbounded_channel();
        let (atualizar, atualizacoes) = watch::channel(None);
        runtime.spawn_blocking(move || {
            let pasta = crate::launcher::pasta_dados_launcher();
            let banco = std::fs::create_dir_all(&pasta)
                .map_err(|erro| erro.to_string())
                .and_then(|()| {
                    abrir(&pasta.join("social-nao-lidas.sqlite")).map_err(|erro| erro.to_string())
                });
            if let Err(erro) = &banco {
                eprintln!("Dome Launcher: não foi possível abrir a contagem de mensagens: {erro}");
            }
            processar(banco.ok(), receber, atualizar);
        });
        (Self(enviar), atualizacoes)
    }

    pub(super) fn ativar(&self, perfil: Option<String>, geracao: u64) {
        let _ = self.0.send(Comando::Ativar(perfil, geracao));
    }

    pub(super) fn receber(&self, amigo: String) {
        let _ = self.0.send(Comando::Receber(amigo));
    }

    pub(super) fn ler(&self, amigo: &str) {
        let _ = self.0.send(Comando::Ler(amigo.into()));
    }

    pub(super) fn encerrar(&self) -> oneshot::Receiver<()> {
        let (confirmar, aguardar) = oneshot::channel();
        let _ = self.0.send(Comando::Encerrar(confirmar));
        aguardar
    }
}

fn processar(
    banco: Option<Connection>,
    mut comandos: mpsc::UnboundedReceiver<Comando>,
    atualizar: watch::Sender<Atualizacao>,
) {
    let mut perfil = None;
    let mut geracao = 0;
    let mut contagem = Contagem::new();
    while let Some(comando) = comandos.blocking_recv() {
        let alteracao = match comando {
            Comando::Encerrar(confirmar) => {
                let _ = confirmar.send(());
                break;
            }
            Comando::Ativar(novo, numero) => {
                perfil = novo;
                geracao = numero;
                contagem = perfil
                    .as_deref()
                    .and_then(|perfil| {
                        banco
                            .as_ref()
                            .and_then(|banco| relatar(carregar(banco, perfil)))
                    })
                    .unwrap_or_default();
                None
            }
            Comando::Receber(amigo) if perfil.is_some() => {
                let quantidade = contagem.entry(amigo.clone()).or_default();
                *quantidade = quantidade.saturating_add(1);
                Some((amigo, *quantidade))
            }
            Comando::Ler(amigo) if contagem.remove(&amigo).is_some() => Some((amigo, 0)),
            _ => continue,
        };
        if let (Some(banco), Some(perfil), Some((amigo, total))) = (&banco, &perfil, alteracao) {
            relatar(gravar(banco, perfil, &amigo, total));
        }
        atualizar.send_replace(Some((geracao, contagem.clone())));
    }
}

fn relatar<T>(resultado: rusqlite::Result<T>) -> Option<T> {
    resultado
        .inspect_err(|erro| eprintln!("Dome Launcher: erro na contagem de mensagens: {erro}"))
        .ok()
}

fn abrir(caminho: &Path) -> rusqlite::Result<Connection> {
    let banco = Connection::open(caminho)?;
    banco.execute_batch(
        "CREATE TABLE IF NOT EXISTS nao_lidas (
            perfil TEXT NOT NULL,
            amigo TEXT NOT NULL,
            total INTEGER NOT NULL,
            PRIMARY KEY (perfil, amigo)
        );",
    )?;
    Ok(banco)
}

fn carregar(banco: &Connection, perfil: &str) -> rusqlite::Result<Contagem> {
    let mut consulta = banco.prepare("SELECT amigo, total FROM nao_lidas WHERE perfil = ?1")?;
    let linhas = consulta.query_map([perfil], |linha| Ok((linha.get(0)?, linha.get(1)?)))?;
    linhas.collect()
}

fn gravar(banco: &Connection, perfil: &str, amigo: &str, total: u32) -> rusqlite::Result<()> {
    if total == 0 {
        banco.execute(
            "DELETE FROM nao_lidas WHERE perfil = ?1 AND amigo = ?2",
            params![perfil, amigo],
        )?;
    } else {
        banco.execute(
            "INSERT INTO nao_lidas (perfil, amigo, total) VALUES (?1, ?2, ?3)
             ON CONFLICT(perfil, amigo) DO UPDATE SET total = excluded.total",
            params![perfil, amigo, total],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn restaura_contagens_por_perfil_e_persiste_a_leitura() {
        let caminho =
            std::env::temp_dir().join(format!("dome-nao-lidas-{}.sqlite", uuid::Uuid::new_v4()));
        let banco = abrir(&caminho).unwrap();
        let (enviar, receber) = mpsc::unbounded_channel();
        let (atualizar, atualizacoes) = watch::channel(None);
        enviar
            .send(Comando::Ativar(Some("levi".into()), 1))
            .unwrap();
        enviar.send(Comando::Receber("amigo".into())).unwrap();
        enviar.send(Comando::Receber("amigo".into())).unwrap();
        enviar
            .send(Comando::Ativar(Some("outro-perfil".into()), 2))
            .unwrap();
        enviar.send(Comando::Receber("amigo".into())).unwrap();
        drop(enviar);
        processar(Some(banco), receber, atualizar);
        assert_eq!(
            *atualizacoes.borrow(),
            Some((2, Contagem::from([("amigo".into(), 1)])))
        );

        let banco = abrir(&caminho).unwrap();
        assert_eq!(carregar(&banco, "levi").unwrap().get("amigo"), Some(&2));
        assert_eq!(
            carregar(&banco, "outro-perfil").unwrap().get("amigo"),
            Some(&1)
        );
        let (enviar, receber) = mpsc::unbounded_channel();
        let (atualizar, _) = watch::channel(None);
        enviar
            .send(Comando::Ativar(Some("levi".into()), 1))
            .unwrap();
        enviar.send(Comando::Ler("amigo".into())).unwrap();
        let (confirmar, aguardar) = oneshot::channel();
        enviar.send(Comando::Encerrar(confirmar)).unwrap();
        processar(Some(banco), receber, atualizar);
        aguardar.blocking_recv().unwrap();

        let banco = abrir(&caminho).unwrap();
        assert!(carregar(&banco, "levi").unwrap().is_empty());
        assert_eq!(carregar(&banco, "outro-perfil").unwrap().len(), 1);
        drop(banco);
        std::fs::remove_file(caminho).unwrap();
    }
}
