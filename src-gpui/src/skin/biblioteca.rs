use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::launcher::pasta_dados_launcher;

use super::{CosmeticosSkin, Variante};

const LIMITE_SKINS: usize = 12;

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct SkinSalva {
    pub id: String,
    pub nome: String,
    pub variante: Variante,
    pub bytes: Vec<u8>,
}

impl SkinSalva {
    pub fn nova(bytes: Vec<u8>, variante: Variante, nome: String) -> Self {
        let id = identificar(&bytes, variante);
        Self {
            id,
            nome,
            variante,
            bytes,
        }
    }
}

pub(crate) fn identificar(bytes: &[u8], variante: Variante) -> String {
    let mut sha = Sha256::new();
    sha.update(variante.codigo());
    sha.update(bytes);
    format!("{:x}", sha.finalize())
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct PreviaSalva {
    pub cosmeticos: CosmeticosSkin,
    pub bytes: Vec<u8>,
    pub atualizado_em: i64,
}

pub(crate) fn abrir() -> Result<Vec<SkinSalva>, String> {
    let conexao = conexao()?;
    ler_json(&conexao, "biblioteca").map(Option::unwrap_or_default)
}

pub(crate) fn salvar(
    skin: SkinSalva,
    anterior: Option<&str>,
    atual: Option<&str>,
    preservar_nome: bool,
) -> Result<Vec<SkinSalva>, String> {
    editar(|lista| {
        if preservar_nome && lista.iter().any(|salva| salva.id == skin.id) {
            return;
        }
        lista.retain(|salva| {
            salva.id != skin.id
                && (Some(salva.id.as_str()) != anterior || Some(salva.id.as_str()) == atual)
        });
        lista.insert(0, skin);
        lista.truncate(LIMITE_SKINS);
    })
}

pub(crate) fn excluir(id: &str) -> Result<Vec<SkinSalva>, String> {
    editar(|lista| lista.retain(|skin| skin.id != id))
}

pub(crate) fn carregar_previa(uuid: &str) -> Result<Option<PreviaSalva>, String> {
    ler_json(&conexao()?, &format!("conta:{uuid}"))
}

pub(crate) fn salvar_previa(uuid: &str, previa: &PreviaSalva) -> Result<(), String> {
    gravar_json(&conexao()?, &format!("conta:{uuid}"), previa)
}

fn editar(alterar: impl FnOnce(&mut Vec<SkinSalva>)) -> Result<Vec<SkinSalva>, String> {
    let mut conexao = conexao()?;
    let transacao = conexao
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(erro_sql)?;
    let mut skins = ler_json(&transacao, "biblioteca")?.unwrap_or_default();
    alterar(&mut skins);
    gravar_json(&transacao, "biblioteca", &skins)?;
    transacao.commit().map_err(erro_sql)?;
    Ok(skins)
}

fn conexao() -> Result<Connection, String> {
    let pasta = pasta_dados_launcher();
    std::fs::create_dir_all(&pasta).map_err(|erro| erro.to_string())?;
    let conexao = Connection::open(pasta.join("skins-gpui.sqlite")).map_err(erro_sql)?;
    conexao
        .execute(
            "CREATE TABLE IF NOT EXISTS skins (chave TEXT PRIMARY KEY, dados BLOB NOT NULL)",
            [],
        )
        .map_err(erro_sql)?;
    Ok(conexao)
}

fn ler_json<T: serde::de::DeserializeOwned>(
    conexao: &Connection,
    chave: &str,
) -> Result<Option<T>, String> {
    let dados: Option<Vec<u8>> = conexao
        .query_row(
            "SELECT dados FROM skins WHERE chave = ?1",
            [chave],
            |linha| linha.get(0),
        )
        .optional()
        .map_err(erro_sql)?;
    dados
        .map(|dados| serde_json::from_slice(&dados).map_err(|erro| erro.to_string()))
        .transpose()
}

fn gravar_json(conexao: &Connection, chave: &str, dados: &impl Serialize) -> Result<(), String> {
    let valor = serde_json::to_vec(dados).map_err(|erro| erro.to_string())?;
    conexao.execute(
        "INSERT INTO skins (chave, dados) VALUES (?1, ?2) ON CONFLICT(chave) DO UPDATE SET dados = excluded.dados",
        params![chave, valor],
    ).map_err(erro_sql)?;
    Ok(())
}

fn erro_sql(erro: rusqlite::Error) -> String {
    format!("Não foi possível acessar a biblioteca de skins. {erro}")
}
