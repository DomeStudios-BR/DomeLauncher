use std::{
    collections::HashMap,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use futures::{stream, StreamExt};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::{
    aplicacao::conteudo_instalado::ConteudoInstaladoDetalhado,
    favoritos::ProjetoFavorito,
    interface::projeto::dados::Versao,
    launcher::{pasta_dados_launcher, Instance},
};

use super::super::versoes::{consultar_conteudo_compativel, projeto_item};

const JANELA_CACHE: u64 = 6 * 60 * 60;
const CONSULTAS_SIMULTANEAS: usize = 4;
static VAGAS: Semaphore = Semaphore::const_new(CONSULTAS_SIMULTANEAS);

#[derive(Clone, Deserialize, Serialize)]
pub(in crate::interface::instancia) struct Sugestao {
    pub(in crate::interface::instancia) versao_id: String,
    pub(in crate::interface::instancia) rotulo: String,
}

struct Consulta {
    chave: String,
    item: ConteudoInstaladoDetalhado,
    projeto: ProjetoFavorito,
}

fn nome_original(nome: &str) -> String {
    let nome = nome.to_lowercase();
    nome.strip_suffix(".disabled").unwrap_or(&nome).to_owned()
}

fn selecionar_sugestao(
    versoes: &[Versao],
    tipo: &str,
    item: &ConteudoInstaladoDetalhado,
) -> Option<Sugestao> {
    let original = nome_original(&item.file_name);
    let atual = item
        .identificacao
        .as_ref()
        .and_then(|identificacao| identificacao.version_id.as_deref())
        .and_then(|id| versoes.iter().position(|v| v.id == id))
        .or_else(|| {
            versoes.iter().position(|v| {
                v.files
                    .iter()
                    .any(|arquivo| arquivo.filename.eq_ignore_ascii_case(&original))
            })
        });
    let alvo = versoes[..atual.unwrap_or(versoes.len())]
        .iter()
        .find(|v| v.version_type.as_deref() == Some("release"))?;
    let arquivo = alvo.arquivo(tipo)?;
    if arquivo.filename.eq_ignore_ascii_case(&original) {
        return None;
    }
    Some(Sugestao {
        versao_id: alvo.id.clone(),
        rotulo: alvo.version_number.clone(),
    })
}

pub(in crate::interface::instancia) async fn buscar_sugestoes(
    instancia: Instance,
    tipo: &'static str,
    itens: std::sync::Arc<[ConteudoInstaladoDetalhado]>,
) -> HashMap<String, Sugestao> {
    let carregamento = tokio::task::spawn_blocking(move || {
        let instante = agora();
        let cache = abrir_cache().ok();
        let mut sugestoes = HashMap::new();
        let mut consultas = HashMap::<String, Vec<Consulta>>::new();
        let loader = instancia
            .loader_type
            .as_deref()
            .unwrap_or(&instancia.mc_type);
        for item in itens.iter() {
            let Some(projeto) = projeto_item(tipo, item).filter(|p| p.source == "modrinth") else {
                continue;
            };
            let versao = item
                .identificacao
                .as_ref()
                .and_then(|i| i.version_id.as_deref());
            let chave = serde_json::json!([
                &projeto.id,
                &projeto.tipo,
                &instancia.version,
                loader.to_lowercase(),
                versao,
                nome_original(&item.file_name)
            ])
            .to_string();
            match cache
                .as_ref()
                .and_then(|db| ler_sugestao(db, &chave, instante))
            {
                Some(Some(sugestao)) => {
                    sugestoes.insert(item.file_name.clone(), sugestao);
                }
                Some(None) => {}
                None => consultas
                    .entry(projeto.chave())
                    .or_default()
                    .push(Consulta {
                        chave,
                        item: item.clone(),
                        projeto,
                    }),
            }
        }
        (instancia, sugestoes, consultas)
    });
    let Ok((instancia, mut sugestoes, consultas)) = carregamento.await else {
        return HashMap::new();
    };
    let instancia = &instancia;
    let recentes: Vec<_> = stream::iter(consultas.into_values())
        .map(|grupo| async move {
            let _vaga = VAGAS.acquire().await.ok()?;
            let primeira = grupo.first()?;
            let versoes = consultar_conteudo_compativel(&primeira.projeto, instancia)
                .await
                .ok()?;
            Some(
                grupo
                    .into_iter()
                    .map(|consulta| {
                        let nova =
                            selecionar_sugestao(&versoes, &consulta.projeto.tipo, &consulta.item);
                        (consulta.chave, consulta.item.file_name, nova)
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .buffer_unordered(CONSULTAS_SIMULTANEAS)
        .filter_map(|grupo| async { grupo })
        .flat_map(stream::iter)
        .collect()
        .await;
    for (_, nome, sugestao) in &recentes {
        if let Some(sugestao) = sugestao {
            sugestoes.insert(nome.clone(), sugestao.clone());
        }
    }
    if !recentes.is_empty() {
        let _ = tokio::task::spawn_blocking(move || gravar_sugestoes(recentes)).await;
    }
    sugestoes
}

fn agora() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn abrir_cache() -> rusqlite::Result<Connection> {
    let db = Connection::open(pasta_dados_launcher().join("atualizacoes-conteudo-v1.sqlite"))?;
    db.busy_timeout(Duration::from_secs(2))?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS sugestoes (
        chave TEXT PRIMARY KEY, consultado_em INTEGER NOT NULL, resposta TEXT NOT NULL
    );",
    )?;
    Ok(db)
}

fn ler_sugestao(db: &Connection, chave: &str, agora: u64) -> Option<Option<Sugestao>> {
    let resposta = db
        .query_row(
            "SELECT resposta FROM sugestoes WHERE chave = ?1 AND consultado_em BETWEEN ?2 AND ?3",
            params![chave, agora.saturating_sub(JANELA_CACHE), agora],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()?;
    serde_json::from_str(&resposta).ok()
}

fn gravar_sugestoes(recentes: Vec<(String, String, Option<Sugestao>)>) -> rusqlite::Result<()> {
    let mut db = abrir_cache()?;
    let tx = db.transaction()?;
    let instante = agora();
    {
        let mut inserir = tx.prepare("INSERT OR REPLACE INTO sugestoes VALUES (?1, ?2, ?3)")?;
        for (chave, _, sugestao) in recentes {
            if let Ok(resposta) = serde_json::to_string(&sugestao) {
                inserir.execute(params![chave, instante, resposta])?;
            }
        }
    }
    tx.execute(
        "DELETE FROM sugestoes WHERE consultado_em < ?1",
        [instante.saturating_sub(JANELA_CACHE)],
    )?;
    tx.commit()
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn sugere_so_release_anterior_ao_item_instalado_na_ordem_cronologica_inversa() {
        let versoes: Vec<Versao> = [("beta", "beta"), ("nova", "release"), ("atual", "release")]
            .into_iter().map(|(id, tipo)| {
                serde_json::from_value(json!({
                    "id": id, "version_number": id, "version_type": tipo,
                    "files": [{"url": "https://example.com/pacote.zip", "filename": format!("{id}.zip")}]
                })).unwrap()
            }).collect();
        let mut instalado = ConteudoInstaladoDetalhado {
            file_name: "ATUAL.ZIP.disabled".into(),
            name: "Fixture".into(),
            version: "atual".into(),
            author: String::new(),
            icon: None,
            enabled: false,
            identificadores: vec![],
            dependencias: vec![],
            identificacao: None,
        };
        assert_eq!(
            selecionar_sugestao(&versoes, "resourcepack", &instalado)
                .unwrap()
                .versao_id,
            "nova"
        );
        instalado.file_name = "nova.zip".into();
        assert!(selecionar_sugestao(&versoes, "resourcepack", &instalado).is_none());
    }
}
