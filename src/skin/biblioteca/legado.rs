use std::path::Path;

use serde::Deserialize;

use crate::skin::{textura, Variante};

use super::SkinSalva;

const CHAVE_SKINS: &str = "dome-skins-salvas";
const MAXIMO_JSON: usize = 32 * 1024 * 1024;

#[derive(Deserialize)]
struct SkinTauri {
    nome: String,
    variant: Variante,
    bytes: Vec<u8>,
}

fn decodificar_json(bytes: &[u8]) -> Option<Vec<serde_json::Value>> {
    if bytes.len() > MAXIMO_JSON {
        return None;
    }
    if let Ok(skins) = serde_json::from_slice(bytes) {
        return Some(skins);
    }
    let texto = utf16(bytes)?;
    serde_json::from_str(texto.trim_start_matches('\u{feff}')).ok()
}

fn utf16(bytes: &[u8]) -> Option<String> {
    let (unidades, resto) = bytes.as_chunks::<2>();
    if !resto.is_empty() {
        return None;
    }
    let unidades: Vec<_> = unidades.iter().copied().map(u16::from_le_bytes).collect();
    String::from_utf16(&unidades).ok()
}

fn registros(dados: Vec<serde_json::Value>) -> Vec<SkinSalva> {
    dados
        .into_iter()
        .filter_map(|valor| {
            let skin: SkinTauri = serde_json::from_value(valor).ok()?;
            textura::decodificar_skin(&skin.bytes, skin.variant).ok()?;
            Some(SkinSalva::nova(skin.bytes, skin.variant, skin.nome))
        })
        .collect()
}

pub(super) fn encontrar() -> Option<Vec<SkinSalva>> {
    #[cfg(windows)]
    if let Some(pasta) = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER") {
        if let Some(skins) = encontrar_em(Path::new(&pasta)) {
            return Some(skins);
        }
    }
    let base = directories::BaseDirs::new()?;
    encontrar_em(&base.data_local_dir().join("com.dome.launcher"))
}

fn encontrar_em(pasta: &Path) -> Option<Vec<SkinSalva>> {
    #[cfg(target_os = "linux")]
    let dados = ler_webkit(pasta);
    #[cfg(windows)]
    let dados = ler_webview2(pasta);
    #[cfg(not(any(target_os = "linux", windows)))]
    let dados = {
        let _ = pasta;
        None
    };
    dados.map(registros)
}

#[cfg(any(target_os = "linux", test))]
fn ler_webkit(pasta: &Path) -> Option<Vec<serde_json::Value>> {
    use rusqlite::{Connection, OpenFlags};

    let pasta = pasta.join("localstorage");
    let mut dados = None;
    for origem in ["tauri_localhost_0", "http_localhost_1420"] {
        let arquivo = pasta.join(format!("{origem}.localstorage"));
        let Ok(conexao) = Connection::open_with_flags(arquivo, OpenFlags::SQLITE_OPEN_READ_ONLY)
        else {
            continue;
        };
        let itens = conexao.query_row(
            "SELECT CAST(value AS BLOB) FROM ItemTable WHERE key = ?1 AND length(value) <= ?2",
            rusqlite::params![CHAVE_SKINS, MAXIMO_JSON],
            |linha| linha.get::<_, Vec<u8>>(0),
        );
        if let Some(mut itens) = itens.ok().as_deref().and_then(decodificar_json) {
            dados.get_or_insert_with(Vec::new).append(&mut itens);
        }
    }
    dados
}

#[cfg(any(windows, test))]
fn ler_webview2(pasta: &Path) -> Option<Vec<serde_json::Value>> {
    use rusty_leveldb::{Options, DB};
    use std::fs;

    let original = pasta
        .join("EBWebView")
        .join("Default")
        .join("Local Storage")
        .join("leveldb");
    // O leitor LevelDB pode fazer recuperação do log. Limite essa escrita à cópia temporária.
    let snapshot = tempfile::tempdir().ok()?;
    for item in fs::read_dir(original).ok()? {
        let item = item.ok()?;
        let nome = item.file_name();
        let texto = nome.to_str()?;
        if item.file_type().ok()?.is_file()
            && (texto == "CURRENT"
                || texto.starts_with("MANIFEST-")
                || ["ldb", "sst", "log"].contains(
                    &item
                        .path()
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .unwrap_or_default(),
                ))
        {
            fs::copy(item.path(), snapshot.path().join(nome)).ok()?;
        }
    }
    let opcoes = Options {
        create_if_missing: false,
        ..Options::default()
    };
    let mut db = DB::open(snapshot.path(), opcoes).ok()?;
    let mut dados = None;
    for origem in [
        "http://tauri.localhost",
        "https://tauri.localhost",
        "http://localhost:1420",
    ] {
        let chave = format!("_{origem}\0\x01{CHAVE_SKINS}");
        let Some(valor) = db.get(chave.as_bytes()).filter(|v| v.len() <= MAXIMO_JSON) else {
            continue;
        };
        let texto = match valor.split_first() {
            Some((0, bytes)) => utf16(bytes),
            Some((1, bytes)) => Some(bytes.iter().map(|&b| char::from(b)).collect()),
            _ => None,
        };
        if let Some(mut itens) = texto.and_then(|texto| serde_json::from_str::<Vec<_>>(&texto).ok())
        {
            dados.get_or_insert_with(Vec::new).append(&mut itens);
        }
    }
    dados
}

#[cfg(test)]
mod testes {
    use super::*;

    fn dados() -> serde_json::Value {
        let skin = &textura::SKINS_PADRAO[0];
        serde_json::json!([
            {"id":"tauri", "nome":"Minha skin", "variant":skin.variant, "bytes":skin.png.as_ref()},
            {"nome":"Inválida", "variant":"slim", "bytes":[1,2,3]},
        ])
    }

    #[test]
    fn importa_utf16_do_webkit_e_ignora_skins_invalidas() {
        let pasta = tempfile::tempdir().unwrap();
        let localstorage = pasta.path().join("localstorage");
        std::fs::create_dir(&localstorage).unwrap();
        let banco = rusqlite::Connection::open(localstorage.join("tauri_localhost_0.localstorage"))
            .unwrap();
        banco
            .execute(
                "CREATE TABLE ItemTable (key TEXT PRIMARY KEY, value BLOB)",
                [],
            )
            .unwrap();
        let valor: Vec<_> = dados()
            .to_string()
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        banco
            .execute(
                "INSERT INTO ItemTable VALUES (?1, ?2)",
                rusqlite::params![CHAVE_SKINS, valor],
            )
            .unwrap();
        let skins = registros(ler_webkit(pasta.path()).unwrap());
        assert_eq!(skins.len(), 1);
        assert_eq!(skins[0].nome, "Minha skin");
        assert_ne!(skins[0].id, "tauri");
    }

    #[test]
    fn importa_webview2_da_origem_dome_e_respeita_exclusoes() {
        let pasta = tempfile::tempdir().unwrap();
        let caminho = pasta
            .path()
            .join("EBWebView")
            .join("Default")
            .join("Local Storage")
            .join("leveldb");
        std::fs::create_dir_all(&caminho).unwrap();
        let mut db = rusty_leveldb::DB::open(&caminho, rusty_leveldb::Options::default()).unwrap();
        let chave = format!("_http://tauri.localhost\0\x01{CHAVE_SKINS}");
        let mut valor = vec![0];
        valor.extend(
            dados()
                .to_string()
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        db.put(chave.as_bytes(), &valor).unwrap();
        db.flush().unwrap();
        assert_eq!(registros(ler_webview2(pasta.path()).unwrap()).len(), 1);
        db.delete(chave.as_bytes()).unwrap();
        db.flush().unwrap();
        assert!(ler_webview2(pasta.path()).is_none());
    }
}
