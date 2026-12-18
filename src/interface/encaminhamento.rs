use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use uuid::Uuid;

const PREFIXO: &str = "domelauncher://convite/";
const TAMANHO_CONVITE: usize = PREFIXO.len() + 24 + 1 + 48;
const EXTENSAO: &str = "ativacao";

pub(super) struct InstanciaPrimaria {
    _trava: File,
    caixa: PathBuf,
}

pub(super) fn convite_da_linha_de_comando() -> Option<String> {
    std::env::args_os()
        .skip(1)
        .filter_map(|argumento| argumento.into_string().ok())
        .find(|argumento| convite_valido(argumento))
}

pub(super) fn pedido_site(url: &str) -> Option<&str> {
    url.strip_prefix("domelauncher://login/").filter(|id| {
        id.len() == 64
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

fn convite_valido(url: &str) -> bool {
    if pedido_site(url).is_some() {
        return true;
    }
    let Some((id, segredo)) = url
        .strip_prefix(PREFIXO)
        .and_then(|codigo| codigo.split_once('.'))
    else {
        return false;
    };
    id.len() == 24
        && segredo.len() == 48
        && id
            .bytes()
            .chain(segredo.bytes())
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl InstanciaPrimaria {
    pub(super) fn adquirir(dados: &Path, convite: Option<&str>) -> io::Result<Option<Self>> {
        let caixa = dados.join("cache").join("encaminhamento-gpui");
        let mut diretorio = fs::DirBuilder::new();
        diretorio.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            diretorio.mode(0o700);
        }
        diretorio.create(&caixa)?;
        let trava = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(caixa.join("launcher.lock"))?;
        match trava.try_lock() {
            Ok(()) => Ok(Some(Self {
                _trava: trava,
                caixa,
            })),
            Err(TryLockError::WouldBlock) => {
                encaminhar(&caixa, convite)?;
                Ok(None)
            }
            Err(TryLockError::Error(erro)) => Err(erro),
        }
    }

    pub(super) fn receber(&self) -> io::Result<Vec<Option<String>>> {
        let mut arquivos: Vec<_> = fs::read_dir(&self.caixa)?
            .filter_map(Result::ok)
            .filter(|entrada| entrada.file_type().is_ok_and(|tipo| tipo.is_file()))
            .map(|entrada| entrada.path())
            .filter(|caminho| caminho.extension().is_some_and(|ext| ext == EXTENSAO))
            .collect();
        arquivos.sort_unstable();
        let mut pedidos = Vec::new();
        for arquivo in arquivos {
            let dados = ler_pedido(&arquivo);
            fs::remove_file(arquivo)?;
            if let Ok(texto) = dados {
                if texto.is_empty() {
                    pedidos.push(None);
                } else if convite_valido(&texto) {
                    pedidos.push(Some(texto));
                }
            }
        }
        Ok(pedidos)
    }
}

fn encaminhar(caixa: &Path, convite: Option<&str>) -> io::Result<()> {
    let tempo = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros();
    let nome = format!("{tempo:020}-{}", Uuid::new_v4());
    let temporario = caixa.join(format!("{nome}.tmp"));
    let destino = caixa.join(format!("{nome}.{EXTENSAO}"));
    let mut opcoes = OpenOptions::new();
    opcoes.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opcoes.mode(0o600);
    }
    let resultado = (|| {
        let mut arquivo = opcoes.open(&temporario)?;
        arquivo.write_all(convite.unwrap_or_default().as_bytes())?;
        drop(arquivo);
        fs::rename(&temporario, destino)
    })();
    if resultado.is_err() {
        let _ = fs::remove_file(temporario);
    }
    resultado
}

fn ler_pedido(arquivo: &Path) -> io::Result<String> {
    let mut texto = String::new();
    File::open(arquivo)?
        .take((TAMANHO_CONVITE + 1) as u64)
        .read_to_string(&mut texto)?;
    Ok(texto)
}

#[cfg(test)]
mod testes {
    use super::{convite_valido, InstanciaPrimaria};

    #[test]
    fn login_exige_identificador_completo_sem_parametros() {
        let link = format!("domelauncher://login/{}", "a".repeat(64));
        assert!(convite_valido(&link));
        assert!(!convite_valido(&link[..link.len() - 1]));
        assert!(!convite_valido(&format!("{link}?redirect=outro")));
        assert!(!convite_valido(&link.replace("aaaa", "ZZZZ")));
    }

    #[test]
    fn aceita_apenas_links_dome_com_identificador_e_segredo_completos() {
        let valido = format!(
            "domelauncher://convite/{}.{}",
            "a".repeat(24),
            "0".repeat(48)
        );
        assert!(convite_valido(&valido));
        assert!(!convite_valido(&valido.replace("convite", "outro")));
        assert!(!convite_valido(&valido.replace("aaaaaaaa", "AAAAaaaa")));
        assert!(!convite_valido(&valido[..valido.len() - 1]));
        assert!(!convite_valido(&format!("{valido}?outra=1")));
    }

    #[test]
    fn encaminha_para_a_instancia_primaria_e_libera_a_trava_ao_fechar() {
        let pasta = std::env::temp_dir().join(format!("dome-ativacao-{}", uuid::Uuid::new_v4()));
        let convite = format!(
            "domelauncher://convite/{}.{}",
            "a".repeat(24),
            "0".repeat(48)
        );
        let primaria = InstanciaPrimaria::adquirir(&pasta, None).unwrap().unwrap();
        assert!(InstanciaPrimaria::adquirir(&pasta, Some(&convite))
            .unwrap()
            .is_none());
        assert!(InstanciaPrimaria::adquirir(&pasta, None).unwrap().is_none());
        let pedidos = primaria.receber().unwrap();
        assert_eq!(pedidos, [Some(convite), None]);
        assert!(primaria.receber().unwrap().is_empty());
        drop(primaria);
        assert!(InstanciaPrimaria::adquirir(&pasta, None).unwrap().is_some());
        std::fs::remove_dir_all(&pasta).unwrap();
    }
}
