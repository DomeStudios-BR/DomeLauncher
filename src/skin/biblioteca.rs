use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::launcher::pasta_dados_launcher;

use super::{CosmeticosSkin, Variante};

mod legado;

const LIMITE_SKINS: usize = 12;
const MIGRACAO_WEBVIEW: &str = "migracao-webview";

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
    let mut conexao = conexao()?;
    importar_webview(&mut conexao, legado::encontrar)?;
    ler_json(&conexao, "biblioteca").map(Option::unwrap_or_default)
}

fn importar_webview(
    conexao: &mut Connection,
    ler_legado: impl FnOnce() -> Option<Vec<SkinSalva>>,
) -> Result<(), String> {
    if ler_json::<bool>(conexao, MIGRACAO_WEBVIEW)?.unwrap_or(false) {
        return Ok(());
    }
    let Some(legado) = ler_legado() else {
        return Ok(());
    };
    let transacao = conexao
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(erro_sql)?;
    if ler_json::<bool>(&transacao, MIGRACAO_WEBVIEW)?.unwrap_or(false) {
        return Ok(());
    }
    let mut biblioteca: Vec<SkinSalva> = ler_json(&transacao, "biblioteca")?.unwrap_or_default();
    for skin in legado {
        if biblioteca.len() >= LIMITE_SKINS {
            break;
        }
        if biblioteca.iter().all(|existente| existente.id != skin.id) {
            biblioteca.push(skin);
        }
    }
    gravar_json(&transacao, "biblioteca", &biblioteca)?;
    gravar_json(&transacao, MIGRACAO_WEBVIEW, &true)?;
    transacao.commit().map_err(erro_sql)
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
    abrir_banco(&pasta.join("skins-gpui.sqlite"))
}

fn abrir_banco(caminho: &std::path::Path) -> Result<Connection, String> {
    let conexao = Connection::open(caminho).map_err(erro_sql)?;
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

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn preserva_colecao_gpui_e_nao_reimporta_apos_excluir() {
        let mut conexao = abrir_banco(std::path::Path::new(":memory:")).unwrap();
        let local = SkinSalva::nova(vec![1], Variante::Classica, "Nome no GPUI".into());
        gravar_json(&conexao, "biblioteca", &vec![local]).unwrap();
        importar_webview(&mut conexao, || {
            Some(vec![
                SkinSalva::nova(vec![1], Variante::Classica, "Nome antigo".into()),
                SkinSalva::nova(vec![2], Variante::Slim, "Skin antiga".into()),
            ])
        })
        .unwrap();
        let mut biblioteca: Vec<SkinSalva> = ler_json(&conexao, "biblioteca").unwrap().unwrap();
        assert_eq!(
            biblioteca
                .iter()
                .map(|skin| skin.nome.as_str())
                .collect::<Vec<_>>(),
            ["Nome no GPUI", "Skin antiga"]
        );
        biblioteca.pop();
        gravar_json(&conexao, "biblioteca", &biblioteca).unwrap();
        importar_webview(&mut conexao, || panic!("coleção já migrada")).unwrap();
    }
}
