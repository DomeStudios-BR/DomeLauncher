use base64::engine::general_purpose::STANDARD as BASE64_PADRAO;
use base64::Engine;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

static BLOQUEIO_ARQUIVOS_INSTANCIA: Mutex<()> = Mutex::new(());

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VersionEntry {
    pub id: String,
    pub r#type: String,
    pub url: String,
    pub time: String,
    pub release_time: String,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DownloadEntry {
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Artifact {
    pub path: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub url: String,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LibraryDownloads {
    pub artifact: Option<Artifact>,
    pub classifiers: Option<serde_json::Value>, // Simplificado para Value por enquanto
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Library {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    pub rules: Option<Vec<Rule>>,
    pub natives: Option<serde_json::Value>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Rule {
    pub action: String,
    pub os: Option<OsRule>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OsRule {
    pub name: String,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionEntry>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VersionDetail {
    pub id: String,
    pub r#type: String,
    pub downloads: Downloads,
    pub main_class: String,
    pub libraries: Vec<Library>,
    pub assets: String,
    pub asset_index: AssetIndex,
    pub compliance_level: Option<u32>,
    pub java_version: Option<JavaVersion>,
    pub arguments: Option<serde_json::Value>,
    pub minecraft_arguments: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub component: String,
    pub major_version: u32,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndex {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
    pub total_size: Option<u64>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Downloads {
    pub client: DownloadEntry,
    pub server: Option<DownloadEntry>,
    pub windows_server: Option<DownloadEntry>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(alias = "mc_type")]
    pub mc_type: String,
    #[serde(alias = "loader_type")]
    pub loader_type: Option<String>,
    #[serde(alias = "loader_version")]
    pub loader_version: Option<String>,
    pub icon: Option<String>,
    pub path: PathBuf,
    pub created: String,
    #[serde(alias = "last_played")]
    pub last_played: Option<String>,
    #[serde(default, alias = "total_playtime_seconds")]
    pub tempo_total_jogado_segundos: u64,
    #[serde(
        default,
        alias = "session_started_at",
        skip_serializing_if = "Option::is_none"
    )]
    pub sessao_iniciada_em: Option<String>,
    #[serde(alias = "java_args")]
    pub java_args: Option<String>,
    #[serde(alias = "mc_args")]
    pub mc_args: Option<String>,
    pub memory: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum LoaderType {
    Fabric,
    Forge,
    NeoForge,
    Quilt,
    Vanilla,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ModPlatform {
    CurseForge,
    Modrinth,
    #[serde(rename = "ftb")]
    Ftb,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub download_url: String,
    pub file_name: String,
    pub platform: ModPlatform,
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub version_id: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModPack {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub minecraft_version: String,
    pub loader_type: LoaderType,
    pub loader_version: String,
    pub download_url: String,
    pub file_name: String,
    pub icon: Option<String>,
    pub image: Option<String>,
    pub screenshots: Vec<String>,
    pub mods: Vec<ModInfo>,
    pub resource_packs: Vec<String>,
    pub shader_packs: Vec<String>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ResourcePack {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub download_url: String,
    pub file_name: String,
    pub icon: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ShaderPack {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub download_url: String,
    pub file_name: String,
    pub icon: Option<String>,
}

#[allow(dead_code)]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MinecraftAccount {
    pub id: String,
    pub uuid: String,
    pub name: String,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<u64>,
    pub token_type: String,
}

const PREFIXO_ARQUIVO_PROTEGIDO: &str = "DOME-DPAPI-v1:";

#[cfg(target_os = "windows")]
pub(crate) fn proteger_bytes_sistema(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let entrada = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut saida = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };

    let sucesso = unsafe {
        CryptProtectData(
            &entrada,
            null(),
            null_mut(),
            null_mut(),
            null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut saida,
        )
    };

    if sucesso == 0 {
        return Err(format!(
            "Erro ao proteger dados da conta: {}",
            std::io::Error::last_os_error()
        ));
    }

    let protegidos = unsafe {
        let slice = std::slice::from_raw_parts(saida.pbData, saida.cbData as usize).to_vec();
        LocalFree(saida.pbData as _);
        slice
    };

    Ok(protegidos)
}

#[cfg(target_os = "windows")]
pub(crate) fn desproteger_bytes_sistema(bytes: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let entrada = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut saida = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };

    let sucesso = unsafe {
        CryptUnprotectData(
            &entrada,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut saida,
        )
    };

    if sucesso == 0 {
        return Err(format!(
            "Erro ao ler dados protegidos da conta: {}",
            std::io::Error::last_os_error()
        ));
    }

    let abertos = unsafe {
        let slice = std::slice::from_raw_parts(saida.pbData, saida.cbData as usize).to_vec();
        LocalFree(saida.pbData as _);
        slice
    };

    Ok(abertos)
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn proteger_bytes_sistema(bytes: &[u8]) -> Result<Vec<u8>, String> {
    Ok(bytes.to_vec())
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn desproteger_bytes_sistema(bytes: &[u8]) -> Result<Vec<u8>, String> {
    Ok(bytes.to_vec())
}

fn ler_json_seguro<T: DeserializeOwned>(caminho: &std::path::Path) -> Result<(T, bool), String> {
    let conteudo = std::fs::read_to_string(caminho)
        .map_err(|e| format!("Erro ao ler arquivo protegido: {}", e))?;

    if let Some(codificado) = conteudo.trim().strip_prefix(PREFIXO_ARQUIVO_PROTEGIDO) {
        let bytes_protegidos = BASE64_PADRAO
            .decode(codificado)
            .map_err(|e| format!("Erro ao decodificar arquivo protegido: {}", e))?;
        let bytes_json = desproteger_bytes_sistema(&bytes_protegidos)?;
        let valor = serde_json::from_slice::<T>(&bytes_json)
            .map_err(|e| format!("Erro ao parsear arquivo protegido: {}", e))?;
        return Ok((valor, true));
    }

    let valor = serde_json::from_str::<T>(&conteudo)
        .map_err(|e| format!("Erro ao parsear arquivo legado: {}", e))?;
    Ok((valor, false))
}

fn escrever_json_seguro<T: Serialize>(caminho: &std::path::Path, valor: &T) -> Result<(), String> {
    if let Some(parent) = caminho.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Erro ao criar diretório: {}", e))?;
    }

    let bytes_json = serde_json::to_vec_pretty(valor)
        .map_err(|e| format!("Erro ao serializar dados protegidos: {}", e))?;
    let bytes_protegidos = proteger_bytes_sistema(&bytes_json)?;
    let conteudo = format!(
        "{}{}",
        PREFIXO_ARQUIVO_PROTEGIDO,
        BASE64_PADRAO.encode(bytes_protegidos)
    );

    std::fs::write(caminho, conteudo).map_err(|e| format!("Erro ao salvar arquivo: {}", e))
}

/// Pasta raiz de dados do launcher ao nível do usuário.
/// No Windows preserva `%APPDATA%\dome`; em outros sistemas usa o diretório de
/// dados do usuário (ex.: `~/.local/share/dome` no Linux via XDG).
pub(crate) fn pasta_dados_launcher() -> PathBuf {
    directories::BaseDirs::new()
        .map(|base| base.data_dir().join("dome"))
        .unwrap_or_else(|| PathBuf::from("dome"))
}

pub(crate) fn pasta_backups_instancias() -> PathBuf {
    pasta_dados_launcher().join("backups").join("instances")
}

pub(crate) fn pasta_cache_social() -> PathBuf {
    pasta_dados_launcher().join("cache").join("social")
}

pub(crate) fn pasta_preparacao_social() -> PathBuf {
    pasta_dados_launcher()
        .join("temp")
        .join("social")
        .join("preparation")
}

pub(crate) fn pasta_recibos_sociais() -> PathBuf {
    pasta_dados_launcher().join("social").join("receipts")
}

fn mesclar_pasta_legada(origem: &Path, destino: &Path) -> Result<(), String> {
    if !origem.exists() {
        return Ok(());
    }
    if !destino.exists() {
        if let Some(pai) = destino.parent() {
            std::fs::create_dir_all(pai).map_err(|e| e.to_string())?;
        }
        if std::fs::rename(origem, destino).is_ok() {
            return Ok(());
        }
        std::fs::create_dir_all(destino).map_err(|e| e.to_string())?;
    }

    for entrada in std::fs::read_dir(origem).map_err(|e| e.to_string())? {
        let entrada = entrada.map_err(|e| e.to_string())?;
        let caminho_origem = entrada.path();
        let caminho_destino = destino.join(entrada.file_name());
        if !caminho_destino.exists() {
            mover_entrada_legada(&caminho_origem, &caminho_destino)?;
            continue;
        }
        if caminho_origem.is_dir() && caminho_destino.is_dir() {
            mesclar_pasta_legada(&caminho_origem, &caminho_destino)?;
            continue;
        }
        let nome = entrada.file_name().to_string_lossy().to_string();
        let alternativo = destino.join(format!("legacy-{}-{nome}", uuid::Uuid::new_v4()));
        mover_entrada_legada(&caminho_origem, &alternativo)?;
    }
    std::fs::remove_dir(origem).map_err(|e| e.to_string())
}

fn mover_entrada_legada(origem: &Path, destino: &Path) -> Result<(), String> {
    if std::fs::rename(origem, destino).is_ok() {
        return Ok(());
    }
    if origem.is_dir() {
        std::fs::create_dir_all(destino).map_err(|e| e.to_string())?;
        mesclar_pasta_legada(origem, destino)
    } else {
        std::fs::copy(origem, destino).map_err(|e| e.to_string())?;
        std::fs::remove_file(origem).map_err(|e| e.to_string())
    }
}

fn migrar_pastas_auxiliares_instancias(raiz_instancias: &Path) -> Result<(), String> {
    for (nome_legado, destino) in [
        (".dome-backups", pasta_backups_instancias()),
        (".social-cache", pasta_cache_social()),
        (".social-preparacao", pasta_preparacao_social()),
        (".social-recebimentos", pasta_recibos_sociais()),
    ] {
        mesclar_pasta_legada(&raiz_instancias.join(nome_legado), &destino)?;
    }
    Ok(())
}

fn caminho_sessao_social() -> PathBuf {
    pasta_dados_launcher().join("social-session.dat")
}

/// Nome do sistema atual conforme o manifesto do Minecraft
/// (`windows`, `linux` ou `osx`).
pub(crate) fn nome_sistema_minecraft() -> &'static str {
    match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "osx",
        _ => "linux",
    }
}

/// Chave `natives-*` do manifesto correspondente ao sistema atual.
pub(crate) fn nome_classifier_nativos() -> &'static str {
    match std::env::consts::OS {
        "windows" => "natives-windows",
        "macos" => "natives-osx",
        _ => "natives-linux",
    }
}

/// Extensão dos binários nativos extraídos (`.dll`, `.so` ou `.dylib`).
pub(crate) fn extensao_nativos() -> &'static str {
    match std::env::consts::OS {
        "windows" => "dll",
        "macos" => "dylib",
        _ => "so",
    }
}

/// Separador de entradas do classpath (ponto e vírgula no Windows, dois pontos nos demais).
pub(crate) fn separador_classpath() -> &'static str {
    if cfg!(windows) {
        ";"
    } else {
        ":"
    }
}

pub fn carregar_sessao_social_local() -> Result<Option<String>, String> {
    let caminho = caminho_sessao_social();
    if !caminho.exists() {
        return Ok(None);
    }

    ler_json_seguro::<String>(&caminho).map(|(sessao, _)| Some(sessao))
}

pub fn salvar_sessao_social_local(sessao: Option<String>) -> Result<(), String> {
    let caminho = caminho_sessao_social();
    if let Some(sessao) = sessao.filter(|valor| !valor.trim().is_empty()) {
        return escrever_json_seguro(&caminho, &sessao);
    }

    if caminho.exists() {
        std::fs::remove_file(caminho)
            .map_err(|e| format!("Erro ao remover sessão social local: {}", e))?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct LauncherState {
    pub account: Arc<Mutex<Option<MinecraftAccount>>>,
    pub accounts: Arc<Mutex<Vec<MinecraftAccount>>>,
    pub(crate) instances_path: Arc<Mutex<PathBuf>>,
    pub processos_instancias: Arc<Mutex<HashMap<String, u32>>>,
}

impl LauncherState {
    fn processo_java_em_execucao(pid: u32) -> bool {
        use sysinfo::{Pid, ProcessRefreshKind, System};

        let mut sistema = System::new();
        let pid = Pid::from_u32(pid);
        sistema.refresh_process_specifics(pid, ProcessRefreshKind::new())
            && sistema
                .process(pid)
                .is_some_and(|processo| processo.name().to_ascii_lowercase().contains("java"))
    }

    fn atualizar_tempo_jogado_instancia_por_caminho(
        instances_path: &std::path::Path,
        instance_id: &str,
        forcar_atualizacao: bool,
        encerrar_sessao: bool,
    ) -> Result<(), String> {
        let _bloqueio = BLOQUEIO_ARQUIVOS_INSTANCIA
            .lock()
            .map_err(|_| "Falha ao bloquear atualização da instância".to_string())?;
        let caminho_config = instances_path.join(instance_id).join("instance.json");
        if !caminho_config.exists() {
            return Ok(());
        }

        let conteudo = std::fs::read_to_string(&caminho_config).map_err(|e| {
            format!(
                "Erro ao ler instance.json para atualizar tempo jogado ({}): {}",
                instance_id, e
            )
        })?;
        let (mut instancia, recuperada) =
            Self::ler_instancia_do_conteudo(&conteudo).map_err(|e| {
                format!(
                    "Erro ao parsear instance.json para atualizar tempo jogado ({}): {}",
                    instance_id, e
                )
            })?;

        if recuperada {
            Self::salvar_instancia_em_arquivo(&caminho_config, &instancia);
        }

        let Some(sessao_iniciada_em) = instancia.sessao_iniciada_em.clone() else {
            return Ok(());
        };

        let agora = chrono::Utc::now();
        let acrescimo = Self::calcular_duracao_sessao_segundos(sessao_iniciada_em.as_str(), &agora);
        let deve_atualizar = acrescimo >= 60 || (forcar_atualizacao && acrescimo > 0);

        if deve_atualizar {
            instancia.tempo_total_jogado_segundos = instancia
                .tempo_total_jogado_segundos
                .saturating_add(acrescimo);

            if encerrar_sessao {
                instancia.sessao_iniciada_em = None;
            } else {
                instancia.sessao_iniciada_em = Some(agora.to_rfc3339());
            }
            Self::salvar_instancia_em_arquivo(&caminho_config, &instancia);
            return Ok(());
        }

        if encerrar_sessao {
            instancia.sessao_iniciada_em = None;
            Self::salvar_instancia_em_arquivo(&caminho_config, &instancia);
        }

        Ok(())
    }

    pub fn iniciar_monitoramento_tempo_jogado(&self, instance_id: &str, pid: u32) {
        let instance_id = instance_id.to_string();
        let Ok(instances_path) = self.caminho_instancias() else {
            eprintln!("[Instâncias] Falha ao acessar a pasta durante o monitoramento.");
            return;
        };
        let processos_instancias = Arc::clone(&self.processos_instancias);

        tokio::task::spawn(async move {
            let mut ultimo_tick = chrono::Utc::now();

            loop {
                tokio::time::sleep(tokio::time::Duration::from_secs(30)).await;

                let pid_ainda_registrado = processos_instancias
                    .lock()
                    .ok()
                    .and_then(|processos| processos.get(&instance_id).copied())
                    .map(|pid_registrado| pid_registrado == pid)
                    .unwrap_or(false);

                if !pid_ainda_registrado {
                    break;
                }

                if !Self::processo_java_em_execucao(pid) {
                    let _ = Self::atualizar_tempo_jogado_instancia_por_caminho(
                        &instances_path,
                        &instance_id,
                        true,
                        true,
                    );
                    if let Ok(mut processos) = processos_instancias.lock() {
                        processos.remove(&instance_id);
                    }
                    break;
                }

                if chrono::Utc::now()
                    .signed_duration_since(ultimo_tick)
                    .num_seconds()
                    >= 60
                {
                    let _ = Self::atualizar_tempo_jogado_instancia_por_caminho(
                        &instances_path,
                        &instance_id,
                        false,
                        false,
                    );
                    ultimo_tick = chrono::Utc::now();
                }
            }
        });
    }

    pub fn iniciar_monitoramento_processo(
        &self,
        instance_id: &str,
        mut processo: std::process::Child,
        app: crate::servicos::EventosLauncher,
        sessao_logs: crate::aplicacao::diagnostico_crash::SessaoLogs,
    ) {
        let instance_id = instance_id.to_string();
        let pid = processo.id();

        let Ok(instances_path) = self.caminho_instancias() else {
            eprintln!("[Instâncias] Falha ao acessar a pasta durante o monitoramento.");
            return;
        };
        self.registrar_processo_instancia(&instance_id, pid);
        let diagnostico = app.diagnosticos().iniciar(&instance_id, pid);
        let _ = app.emit("dome:diagnostico-crash", diagnostico);
        let processos_instancias = Arc::clone(&self.processos_instancias);

        tokio::task::spawn_blocking(move || {
            let mut ultimo_tick = chrono::Utc::now();

            loop {
                let terminou = match processo.try_wait() {
                    Ok(Some(saida)) => {
                        let diagnostico =
                            sessao_logs.analisar(&instance_id, Some(saida.success()), saida.code());
                        crate::aplicacao::diagnostico_crash::publicar_diagnostico(
                            &app,
                            pid,
                            diagnostico,
                        );
                        true
                    }
                    Err(erro) => {
                        eprintln!("[Launch] Falha ao monitorar processo {}: {}", pid, erro);
                        let diagnostico = sessao_logs.analisar(&instance_id, None, None);
                        crate::aplicacao::diagnostico_crash::publicar_diagnostico(
                            &app,
                            pid,
                            diagnostico,
                        );
                        true
                    }
                    Ok(None) => false,
                };

                if terminou {
                    let _ = Self::atualizar_tempo_jogado_instancia_por_caminho(
                        &instances_path,
                        &instance_id,
                        true,
                        true,
                    );
                    if let Ok(mut processos) = processos_instancias.lock() {
                        if processos.get(&instance_id).copied() == Some(pid) {
                            processos.remove(&instance_id);
                        }
                    }
                    break;
                }

                if chrono::Utc::now()
                    .signed_duration_since(ultimo_tick)
                    .num_seconds()
                    >= 60
                {
                    let _ = Self::atualizar_tempo_jogado_instancia_por_caminho(
                        &instances_path,
                        &instance_id,
                        false,
                        false,
                    );
                    ultimo_tick = chrono::Utc::now();
                }

                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        });
    }

    fn calcular_duracao_sessao_segundos(
        sessao_iniciada_em: &str,
        agora: &chrono::DateTime<chrono::Utc>,
    ) -> u64 {
        let inicio = match chrono::DateTime::parse_from_rfc3339(sessao_iniciada_em) {
            Ok(data) => data.with_timezone(&chrono::Utc),
            Err(_) => return 0,
        };

        if *agora <= inicio {
            return 0;
        }

        agora.signed_duration_since(inicio).num_seconds().max(0) as u64
    }

    pub(crate) fn gravar_config(
        caminho: &std::path::Path,
        bytes: impl AsRef<[u8]>,
    ) -> std::io::Result<()> {
        use std::io::Write;
        let mut arquivo = tempfile::NamedTempFile::new_in(caminho.parent().unwrap())?;
        arquivo.write_all(bytes.as_ref())?;
        arquivo.as_file().sync_all()?;
        arquivo.persist(caminho)?;
        Ok(())
    }

    fn recuperar_config(caminho: &std::path::Path) -> Option<String> {
        let pasta = caminho.parent()?;
        let original = match std::fs::read(caminho) {
            Ok(bytes) => {
                if let Ok(texto) = std::str::from_utf8(&bytes) {
                    if Self::ler_instancia_do_conteudo(texto).is_ok() {
                        return Some(texto.to_owned());
                    }
                }
                Some(bytes)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return None,
        };
        // O instalador grava o manifesto antes de concluir a criação.
        if original.is_none() {
            let instalado = pasta.join("bin/client.jar").is_file()
                && [
                    "neoforge_manifest.json",
                    "fabric_manifest.json",
                    "forge_manifest.json",
                ]
                .iter()
                .any(|nome| pasta.join(nome).is_file());
            let usado = ["options.txt", "modpack.json", "servers.dat"]
                .iter()
                .any(|nome| pasta.join(nome).is_file())
                || pasta.join("saves").is_dir()
                || pasta.join("logs").is_dir();
            if !instalado && !usado {
                return None;
            }
        }
        let ler = |nome: &str| {
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(pasta.join(nome)).ok()?).ok()
        };
        let manifesto = ler("version_manifest.json")?;
        let seguro = |s: &str| {
            !s.is_empty()
                && !s.contains("..")
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c))
        };
        let versao = manifesto["id"].as_str().filter(|v| seguro(v))?;
        let mut loader = "Vanilla";
        let mut numero = None;
        for (nome, tipo, prefixo) in [
            (
                "fabric_manifest.json",
                "Fabric",
                "net.fabricmc:fabric-loader:",
            ),
            ("forge_manifest.json", "Forge", "net.minecraftforge:forge:"),
            (
                "neoforge_manifest.json",
                "NeoForge",
                "net.neoforged:neoforge:",
            ),
        ] {
            if !pasta.join(nome).try_exists().ok()? {
                continue;
            }
            let perfil = ler(nome)?;
            if numero.is_some() || perfil["inheritsFrom"].as_str().is_some_and(|v| v != versao) {
                return None;
            }
            let valor = perfil["libraries"]
                .as_array()
                .and_then(|libs| {
                    libs.iter()
                        .find_map(|lib| lib["name"].as_str()?.strip_prefix(prefixo))
                })
                .and_then(|v| v.split(':').next())
                .or_else(|| {
                    let id = perfil["id"].as_str()?;
                    match tipo {
                        "Fabric" => id
                            .strip_prefix("fabric-loader-")?
                            .strip_suffix(&format!("-{versao}")),
                        "Forge" => id.strip_prefix(&format!("{versao}-forge-")),
                        "NeoForge" => id.strip_prefix("neoforge-"),
                        _ => None,
                    }
                })?;
            let valor = valor.strip_prefix(&format!("{versao}-")).unwrap_or(valor);
            if !seguro(valor) {
                return None;
            }
            loader = tipo;
            numero = Some(valor.to_owned());
        }
        let id = pasta.file_name()?.to_str()?;
        let mut dados = serde_json::json!({
            "id":id,"name":id,"path":pasta,"version":versao,
            "mcType":if numero.is_some() {"Modded"} else {"Vanilla"},
            "loaderType":loader,"loaderVersion":numero,"created":chrono::Utc::now().to_rfc3339()
        });
        if let Some(bytes) = &original {
            if let Ok(antigo) = serde_json::from_slice::<serde_json::Value>(bytes) {
                for chave in [
                    "name",
                    "created",
                    "icon",
                    "memory",
                    "width",
                    "height",
                    "lastPlayed",
                    "tempoTotalJogadoSegundos",
                    "javaArgs",
                    "mcArgs",
                ] {
                    if let Some(valor) = antigo.get(chave) {
                        let mut tentativa = dados.clone();
                        tentativa[chave] = valor.clone();
                        if serde_json::from_value::<Instance>(tentativa.clone()).is_ok() {
                            dados = tentativa;
                        }
                    }
                }
            }
        }
        let texto =
            serde_json::to_string_pretty(&serde_json::from_value::<Instance>(dados).ok()?).ok()?;
        if let Some(bytes) = original {
            if std::fs::read(caminho).ok()? != bytes {
                return None;
            }
            Self::gravar_config(
                &pasta.join(format!("instance.json.{}.corrupt", uuid::Uuid::new_v4())),
                bytes,
            )
            .ok()?;
            Self::gravar_config(caminho, &texto).ok()?;
        } else {
            use std::io::Write;
            let mut arquivo = tempfile::NamedTempFile::new_in(pasta).ok()?;
            arquivo.write_all(texto.as_bytes()).ok()?;
            arquivo.persist_noclobber(caminho).ok()?;
        }
        Some(texto)
    }

    fn salvar_instancia_em_arquivo(caminho_config: &std::path::Path, instancia: &Instance) {
        if let Ok(conteudo) = serde_json::to_string_pretty(instancia) {
            if let Err(erro) = Self::gravar_config(caminho_config, conteudo) {
                eprintln!(
                    "[Instâncias] Aviso: falha ao salvar atualização de tempo em {:?}: {}",
                    caminho_config, erro
                );
            }
        }
    }

    fn ler_instancia_do_conteudo(conteudo: &str) -> Result<(Instance, bool), serde_json::Error> {
        match serde_json::from_str::<Instance>(conteudo) {
            Ok(instancia) => Ok((instancia, false)),
            Err(erro_original) => {
                let mut valores =
                    serde_json::Deserializer::from_str(conteudo).into_iter::<Instance>();
                match valores.next() {
                    Some(Ok(instancia)) if valores.byte_offset() < conteudo.len() => {
                        Ok((instancia, true))
                    }
                    _ => Err(erro_original),
                }
            }
        }
    }

    pub fn finalizar_tempo_jogado_instancia(&self, instance_id: &str) -> Result<(), String> {
        let instances_path = self.caminho_instancias()?;
        Self::atualizar_tempo_jogado_instancia_por_caminho(&instances_path, instance_id, true, true)
    }

    pub fn caminho_instancias(&self) -> Result<PathBuf, String> {
        self.instances_path
            .lock()
            .map(|caminho| caminho.clone())
            .map_err(|_| "Falha ao acessar a pasta de instâncias".to_string())
    }

    pub fn atualizar_caminho_instancias(
        &self,
        caminho: PathBuf,
        persistir: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let mut caminho_atual = self
            .instances_path
            .lock()
            .map_err(|_| "Falha ao atualizar a pasta de instâncias".to_string())?;
        if caminho != *caminho_atual {
            migrar_pastas_auxiliares_instancias(&caminho)?;
        }
        persistir()?;
        *caminho_atual = caminho;
        Ok(())
    }

    pub fn new() -> Self {
        // Determinar o caminho correto para dados do launcher
        let data_path = pasta_dados_launcher();
        if let Err(e) = std::fs::create_dir_all(&data_path) {
            eprintln!("Warning: Could not create data directory: {}", e);
        }

        let instances_path =
            match crate::comandos::configuracoes_java::carregar_configuracoes_locais() {
                Ok(configuracoes) => {
                    let caminho = PathBuf::from(configuracoes.instances_path);
                    if caminho.is_absolute() {
                        caminho
                    } else {
                        eprintln!(
                            "[Instâncias] Caminho configurado não é absoluto; usando o local padrão."
                        );
                        crate::comandos::configuracoes_java::get_default_instances_path()
                    }
                }
                Err(erro) => {
                    eprintln!(
                        "[Instâncias] Configuração de pasta inválida ({}); usando o local padrão.",
                        erro
                    );
                    crate::comandos::configuracoes_java::get_default_instances_path()
                }
            };

        // Criar o diretório se não existir
        if let Err(e) = std::fs::create_dir_all(&instances_path) {
            eprintln!("Warning: Could not create instances directory: {}", e);
        }
        // Carregar contas salvas (multi-conta) e conta ativa.
        let accounts = Self::load_saved_accounts(&data_path);
        let account = Self::load_saved_account(&data_path).or_else(|| accounts.first().cloned());

        Self {
            account: Arc::new(Mutex::new(account)),
            accounts: Arc::new(Mutex::new(accounts)),
            instances_path: Arc::new(Mutex::new(instances_path)),
            processos_instancias: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Executa migrações legadas depois que a interface já recebeu os dados iniciais.
    pub fn concluir_migracoes_iniciais(&self) {
        if let Ok(caminho) = self.caminho_instancias() {
            if let Err(erro) = migrar_pastas_auxiliares_instancias(&caminho) {
                eprintln!(
                    "[Instâncias] Aviso: não foi possível reorganizar pastas auxiliares: {erro}"
                );
            }
        }
        match crate::aplicacao::importacao_exportacao::atualizar_icones_instancias_modrinth_existentes(
            self,
        ) {
            Ok(quantidade) if quantidade > 0 => {
                println!(
                    "[Instâncias] {} capa(s) importada(s) do Modrinth foram recuperadas.",
                    quantidade
                );
            }
            Err(erro) => {
                eprintln!(
                    "[Instâncias] Aviso: não foi possível recuperar capas do Modrinth: {}",
                    erro
                );
            }
            _ => {}
        }
    }

    pub fn registrar_processo_instancia(&self, instance_id: &str, pid: u32) {
        if let Ok(mut processos) = self.processos_instancias.lock() {
            processos.insert(instance_id.to_string(), pid);
        }
    }

    pub fn obter_pid_instancia(&self, instance_id: &str) -> Option<u32> {
        self.processos_instancias
            .lock()
            .ok()
            .and_then(|processos| processos.get(instance_id).copied())
    }

    pub fn remover_pid_instancia(&self, instance_id: &str) {
        if let Ok(mut processos) = self.processos_instancias.lock() {
            processos.remove(instance_id);
        }
    }

    /// Caminho para o arquivo de conta
    fn get_account_path() -> PathBuf {
        pasta_dados_launcher().join("account.json")
    }

    /// Caminho para o arquivo de contas salvas (multi-conta)
    fn get_accounts_path() -> PathBuf {
        pasta_dados_launcher().join("accounts.json")
    }

    /// Carrega a conta salva do arquivo
    fn load_saved_account(data_path: &std::path::Path) -> Option<MinecraftAccount> {
        let account_path = data_path.join("account.json");

        if account_path.exists() {
            match ler_json_seguro::<MinecraftAccount>(&account_path) {
                Ok((account, protegido)) => {
                    if !protegido {
                        if let Err(e) = escrever_json_seguro(&account_path, &account) {
                            eprintln!(
                                "[Auth] Aviso: erro ao migrar conta para formato protegido: {}",
                                e
                            );
                        }
                    }

                    println!(
                        "[Auth] Conta carregada: {} ({})",
                        account.name, account.uuid
                    );

                    return Some(account);
                }
                Err(e) => {
                    eprintln!("[Auth] Erro ao carregar conta salva: {}", e);
                }
            }
        }

        None
    }

    /// Carrega todas as contas salvas para seleção rápida.
    fn load_saved_accounts(data_path: &std::path::Path) -> Vec<MinecraftAccount> {
        let accounts_path = data_path.join("accounts.json");
        let mut contas: Vec<MinecraftAccount> = Vec::new();

        if accounts_path.exists() {
            match ler_json_seguro::<Vec<MinecraftAccount>>(&accounts_path) {
                Ok((mut parsed, protegido)) => {
                    // Remover duplicadas por UUID, preservando a primeira ocorrência.
                    let mut uuids = HashSet::new();
                    parsed.retain(|conta| uuids.insert(conta.uuid.clone()));
                    if !protegido {
                        if let Err(e) = escrever_json_seguro(&accounts_path, &parsed) {
                            eprintln!(
                                "[Auth] Aviso: erro ao migrar lista de contas para formato protegido: {}",
                                e
                            );
                        }
                    }
                    contas = parsed;
                }
                Err(e) => {
                    eprintln!("[Auth] Erro ao carregar lista de contas salva: {}", e);
                }
            }
        }

        // Fallback para formato antigo (conta única).
        if contas.is_empty() {
            if let Some(conta_unica) = Self::load_saved_account(data_path) {
                contas.push(conta_unica);
            }
        }

        contas
    }

    fn salvar_lista_contas(&self, contas: &[MinecraftAccount]) -> Result<(), String> {
        let accounts_path = Self::get_accounts_path();
        escrever_json_seguro(&accounts_path, &contas)
    }

    /// Salva a conta no arquivo
    pub fn save_account(&self, account: &MinecraftAccount) -> Result<(), String> {
        let account_path = Self::get_account_path();

        escrever_json_seguro(&account_path, account)?;

        if let Ok(mut atual) = self.account.lock() {
            *atual = Some(account.clone());
        }

        let contas_atualizadas = {
            let mut contas = self
                .accounts
                .lock()
                .map_err(|_| "Falha ao acessar lista de contas".to_string())?;

            if let Some(indice) = contas.iter().position(|conta| conta.uuid == account.uuid) {
                contas[indice] = account.clone();
            } else {
                contas.push(account.clone());
            }

            contas.clone()
        };

        self.salvar_lista_contas(&contas_atualizadas)?;

        println!("[Auth] Conta salva: {} ({})", account.name, account.uuid);
        Ok(())
    }

    /// Remove a conta salva (logout)
    pub fn clear_account(&self) -> Result<(), String> {
        let account_path = Self::get_account_path();

        if account_path.exists() {
            std::fs::remove_file(&account_path)
                .map_err(|e| format!("Erro ao remover arquivo de conta: {}", e))?;
        }

        // Limpar do estado
        if let Ok(mut acc) = self.account.lock() {
            *acc = None;
        }

        println!("[Auth] Conta removida (logout)");
        Ok(())
    }

    /// Remove todas as credenciais locais sem apagar instâncias, mundos ou configurações.
    pub fn clear_all_accounts(&self) -> Result<(), String> {
        for caminho in [Self::get_account_path(), Self::get_accounts_path()] {
            if caminho.exists() {
                std::fs::remove_file(&caminho)
                    .map_err(|e| format!("Erro ao remover credenciais locais: {e}"))?;
            }
        }

        *self
            .account
            .lock()
            .map_err(|_| "Falha ao limpar conta ativa".to_string())? = None;
        self.accounts
            .lock()
            .map_err(|_| "Falha ao limpar contas salvas".to_string())?
            .clear();
        Ok(())
    }

    pub fn list_accounts(&self) -> Vec<MinecraftAccount> {
        self.accounts
            .lock()
            .map(|contas| contas.clone())
            .unwrap_or_default()
    }

    pub fn set_active_account(&self, uuid: &str) -> Result<MinecraftAccount, String> {
        let conta = self
            .accounts
            .lock()
            .map_err(|_| "Falha ao acessar lista de contas".to_string())?
            .iter()
            .find(|conta| conta.uuid == uuid)
            .cloned()
            .ok_or("Conta não encontrada.".to_string())?;

        self.save_account(&conta)?;
        Ok(conta)
    }

    pub fn remove_account(&self, uuid: &str) -> Result<(), String> {
        let contas_atualizadas = {
            let mut contas = self
                .accounts
                .lock()
                .map_err(|_| "Falha ao acessar lista de contas".to_string())?;

            let quantidade_inicial = contas.len();
            contas.retain(|conta| conta.uuid != uuid);
            if contas.len() == quantidade_inicial {
                return Err("Conta não encontrada para remoção.".to_string());
            }

            contas.clone()
        };

        self.salvar_lista_contas(&contas_atualizadas)?;

        let ativa_eh_removida = self
            .account
            .lock()
            .map_err(|_| "Falha ao acessar sessão atual".to_string())?
            .as_ref()
            .map(|conta| conta.uuid == uuid)
            .unwrap_or(false);

        if ativa_eh_removida {
            self.clear_account()?;
        }

        Ok(())
    }

    fn restaurar_apresentacao(instancia: &mut Instance) -> bool {
        let generico = instancia
            .icon
            .as_deref()
            .is_none_or(|icone| icone.trim().is_empty() || icone.contains("api.dicebear.com"));
        let padrao = instancia.name == instancia.id
            && instancia.last_played.is_none()
            && instancia.tempo_total_jogado_segundos == 0;
        if !generico && !padrao {
            return false;
        }
        let pasta = &instancia.path;
        let mut mudou = false;
        let mut nome = None;
        let mut capa = None;
        if let Ok(Some(info)) = crate::comandos::modpacks::ler_modpack_info(pasta, true) {
            if !info.name.trim().is_empty() && info.name != "Modpack" {
                nome = Some(info.name);
            }
            capa = info
                .icon
                .filter(|i| !i.trim().is_empty() && !i.contains("api.dicebear.com"));
        }
        if generico && capa.is_none() {
            if let Ok(bytes) = std::fs::read(pasta.join("modpack.json")) {
                if let Ok(dados) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                    capa = dados["icon"].as_str().map(str::to_owned);
                    if nome.is_none() {
                        nome = dados["name"]
                            .as_str()
                            .filter(|n| !n.trim().is_empty())
                            .map(str::to_owned);
                    }
                }
            }
        }
        if padrao {
            // Backups de atualização podem ser de outra versão. Nunca copiar loader,
            // argumentos, arquivos gerenciados ou o vínculo do projeto anterior.
            let anterior = pasta.parent().and_then(|raiz| {
                [".social-backups", ".dome-backups-instancias"]
                    .into_iter()
                    .filter_map(|dir| std::fs::read_dir(raiz.join(dir)).ok())
                    .flatten()
                    .flatten()
                    .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                    .filter_map(|e| {
                        let dados = std::fs::read_to_string(e.path().join("instance.json")).ok()?;
                        let (registro, _) = Self::ler_instancia_do_conteudo(&dados).ok()?;
                        (registro.id == instancia.id && registro.path == *pasta).then_some(registro)
                    })
                    .max_by_key(|r| r.tempo_total_jogado_segundos)
            });
            if let Some(antiga) = anterior {
                if !antiga.name.trim().is_empty() && antiga.name != instancia.id {
                    nome = Some(antiga.name);
                }
                capa = capa.or(antiga.icon);
                mudou = instancia.created != antiga.created
                    || antiga.last_played.is_some()
                    || antiga.tempo_total_jogado_segundos > 0;
                instancia.created = antiga.created;
                instancia.last_played = antiga.last_played;
                instancia.tempo_total_jogado_segundos = antiga.tempo_total_jogado_segundos;
            }
            if nome.is_none() {
                // A importação acrescenta um UUID quando a pasta original já existe.
                nome = instancia
                    .id
                    .len()
                    .checked_sub(37)
                    .and_then(|i| instancia.id.split_at_checked(i))
                    .filter(|(base, sufixo)| {
                        !base.is_empty()
                            && sufixo
                                .strip_prefix('-')
                                .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok())
                    })
                    .map(|(base, _)| base.to_owned());
            }
            if let Some(nome) = nome.filter(|n| n != &instancia.id) {
                instancia.name = nome;
                mudou = true;
            }
        }
        if generico {
            if let Some(icone) =
                capa.filter(|icone| !icone.trim().is_empty() && !icone.contains("api.dicebear.com"))
            {
                instancia.icon = Some(icone);
                mudou = true;
            }
        }
        mudou
    }

    pub fn get_instances(&self) -> Result<Vec<Instance>, String> {
        self.ler_biblioteca().map(|(lista, _)| lista)
    }

    pub(crate) fn ler_biblioteca(&self) -> Result<(Vec<Instance>, Vec<String>), String> {
        let mut pendentes = Vec::new();
        let mut instances = Vec::new();
        let mut ids_vistos = HashSet::new();
        let instances_path = self.caminho_instancias()?;

        if let Ok(entries) = std::fs::read_dir(instances_path) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    let config_path = entry.path().join("instance.json");
                    if let Some(content) = Self::recuperar_config(&config_path) {
                        match Self::ler_instancia_do_conteudo(&content) {
                            Ok((mut instance, recuperada)) => {
                                let pasta_nome = entry.file_name().to_string_lossy().to_string();
                                let mut precisa_salvar = recuperada;

                                // Garantir que id e path reflitam o diretório real no disco (cura instâncias dessincronizadas)
                                if instance.id != pasta_nome {
                                    instance.id = pasta_nome.clone();
                                    precisa_salvar = true;
                                }
                                if instance.path != entry.path() {
                                    instance.path = entry.path();
                                    precisa_salvar = true;
                                }
                                if instance.name.trim().is_empty() {
                                    instance.name = pasta_nome.clone();
                                    precisa_salvar = true;
                                }

                                let id = instance.id.clone();
                                if instance.last_played.as_deref() == Some("Nunca") {
                                    instance.last_played = None;
                                    precisa_salvar = true;
                                }

                                precisa_salvar |= Self::restaurar_apresentacao(&mut instance);

                                if precisa_salvar {
                                    Self::salvar_instancia_em_arquivo(&config_path, &instance);
                                }

                                if !ids_vistos.insert(id.clone()) {
                                    println!(
                                        "Instância duplicada ignorada (id repetido): {} em {:?}",
                                        id,
                                        entry.path()
                                    );
                                    continue;
                                }
                                instances.push(instance);
                            }
                            Err(e) => {
                                println!("Erro ao parsear instance.json: {}", e);
                            }
                        }
                    } else if config_path.is_file()
                        || entry.path().join("version_manifest.json").is_file()
                        || entry.path().join("bin/client.jar").is_file()
                        || entry.path().join("neoforge_manifest.json").is_file()
                        || entry.path().join("saves").is_dir()
                    {
                        pendentes.push(entry.file_name().to_string_lossy().into_owned());
                    }
                }
            }
        }
        Ok((instances, pendentes))
    }
}

#[cfg(test)]
mod testes_instancias {
    use super::LauncherState;

    #[test]
    fn recupera_config_truncada_sem_perder_original_ou_mundo() {
        let raiz = tempfile::tempdir().unwrap();
        let pasta = raiz.path().join("Aventura");
        std::fs::create_dir_all(pasta.join("saves")).unwrap();
        std::fs::write(pasta.join("saves/mundo"), b"original").unwrap();
        let config = pasta.join("instance.json");
        std::fs::write(&config, b"{").unwrap();
        std::fs::write(pasta.join("version_manifest.json"), r#"{"id":"1.21.1"}"#).unwrap();
        std::fs::write(pasta.join("fabric_manifest.json"), r#"{"inheritsFrom":"1.21.1","libraries":[{"name":"net.fabricmc:fabric-loader:0.16.9"}]}"#).unwrap();
        let estado = LauncherState::new();
        *estado.instances_path.lock().unwrap() = raiz.path().to_owned();
        for _ in 0..2 {
            let lista = estado.get_instances().unwrap();
            assert_eq!(lista.len(), 1);
            assert_eq!(lista[0].name, "Aventura");
            assert_eq!(lista[0].loader_type.as_deref(), Some("Fabric"));
            assert_eq!(lista[0].loader_version.as_deref(), Some("0.16.9"));
        }
        let copias: Vec<_> = pasta
            .read_dir()
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "corrupt"))
            .collect();
        assert_eq!(copias.len(), 1);
        assert_eq!(std::fs::read(copias[0].path()).unwrap(), b"{");
        assert_eq!(
            std::fs::read(pasta.join("saves/mundo")).unwrap(),
            b"original"
        );
    }

    #[test]
    fn recupera_config_ausente_so_com_evidencia_de_uso_e_loader_inequivoco() {
        let pasta = tempfile::tempdir().unwrap();
        let config = pasta.path().join("instance.json");
        std::fs::write(
            pasta.path().join("version_manifest.json"),
            r#"{"id":"1.21.1"}"#,
        )
        .unwrap();
        assert!(LauncherState::recuperar_config(&config).is_none());
        std::fs::write(pasta.path().join("options.txt"), "").unwrap();
        let perfil = pasta.path().join("forge_manifest.json");
        std::fs::write(&perfil, "{}").unwrap();
        assert!(LauncherState::recuperar_config(&config).is_none());
        assert!(!config.exists());
        std::fs::remove_file(perfil).unwrap();
        let texto = LauncherState::recuperar_config(&config).unwrap();
        assert_eq!(
            LauncherState::ler_instancia_do_conteudo(&texto)
                .unwrap()
                .0
                .loader_type
                .as_deref(),
            Some("Vanilla")
        );
    }

    #[test]
    fn registro_zerado_ou_ausente_nao_esconde_pasta() {
        let raiz = tempfile::tempdir().unwrap();
        let estado = LauncherState::new();
        *estado.instances_path.lock().unwrap() = raiz.path().to_owned();
        let pasta = raiz.path().join("Aventura");
        std::fs::create_dir_all(pasta.join("saves")).unwrap();
        let config = pasta.join("instance.json");
        let bytes = vec![0u8; 103812];
        std::fs::write(&config, &bytes).unwrap();
        assert_eq!(estado.ler_biblioteca().unwrap().1, ["Aventura"]);
        assert_eq!(std::fs::read(&config).unwrap(), bytes);
        std::fs::write(pasta.join("version_manifest.json"), r#"{"id":"1.21.1"}"#).unwrap();
        std::fs::write(
            pasta.join("neoforge_manifest.json"),
            r#"{"id":"neoforge-21.1.267","inheritsFrom":"1.21.1"}"#,
        )
        .unwrap();
        for _ in 0..2 {
            let (lista, pendentes) = estado.ler_biblioteca().unwrap();
            assert!(pendentes.is_empty());
            assert_eq!(lista[0].loader_version.as_deref(), Some("21.1.267"));
            std::fs::remove_file(&config).unwrap();
        }
    }

    #[test]
    fn restaura_cartao_reparado_sem_reverter_loader_ou_nome_personalizado() {
        let raiz = tempfile::tempdir().unwrap();
        let mut atual = LauncherState::ler_instancia_do_conteudo(INSTANCIA_VALIDA)
            .unwrap()
            .0;
        atual.path = raiz.path().join("teste");
        atual.name = atual.id.clone();
        std::fs::create_dir(&atual.path).unwrap();
        let mut antiga = atual.clone();
        antiga.name = "Hardium3".into();
        antiga.icon = Some("capa.png".into());
        antiga.version = "1.20.1".into();
        antiga.tempo_total_jogado_segundos = 7200;
        let backup = raiz.path().join(".social-backups/abc");
        std::fs::create_dir_all(&backup).unwrap();
        std::fs::write(
            backup.join("instance.json"),
            serde_json::to_vec(&antiga).unwrap(),
        )
        .unwrap();
        assert!(LauncherState::restaurar_apresentacao(&mut atual));
        assert_eq!(atual.name, "Hardium3");
        assert_eq!(atual.icon.as_deref(), Some("capa.png"));
        assert_eq!(atual.version, "1.21.1");
        assert_eq!(atual.tempo_total_jogado_segundos, 7200);
        atual.name = "Personalizado".into();
        assert!(!LauncherState::restaurar_apresentacao(&mut atual));
    }

    const INSTANCIA_VALIDA: &str = r#"{
        "id": "teste",
        "name": "Teste",
        "version": "1.21.1",
        "mcType": "vanilla",
        "path": "C:\\instancias\\teste",
        "created": "2026-09-19T00:00:00Z"
    }"#;

    #[test]
    fn recupera_instancia_com_residuo_apos_json() {
        let conteudo = format!("{}l\n}}", INSTANCIA_VALIDA);
        let (instancia, recuperada) = LauncherState::ler_instancia_do_conteudo(&conteudo).unwrap();

        assert_eq!(instancia.id, "teste");
        assert!(recuperada);
    }

    #[test]
    fn mantem_pasta_atual_quando_gravacao_das_configuracoes_falha() {
        let estado = LauncherState::new();
        let anterior = estado.caminho_instancias().unwrap();
        let nova = std::env::temp_dir().join(format!("dome-test-{}", uuid::Uuid::new_v4()));
        let erro = estado
            .atualizar_caminho_instancias(nova, || Err("Falha de gravação".into()))
            .unwrap_err();

        assert_eq!(erro, "Falha de gravação");
        assert_eq!(estado.caminho_instancias().unwrap(), anterior);
    }

    #[test]
    fn rejeita_instancia_sem_json_valido_no_inicio() {
        assert!(LauncherState::ler_instancia_do_conteudo("lixo antes do json").is_err());
    }
}

// ===== APIs PARA PLATAFORMAS =====
// Implementações movidas para lib.rs para melhor integração com Tauri
