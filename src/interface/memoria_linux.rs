//! Após a abertura e em repouso no Início, descarte as referências a páginas de arquivo
//! usadas pelo carregador, compilador gráfico e inicialização de TLS.
//! O kernel pode mantê-las no cache e remapeá-las sob demanda.
use std::{ffi::CStr, io::BufRead, ops::Range};

// O catálogo e a decodificação usam vários trabalhadores de curta duração.
// Limitar as arenas reduz a fragmentação sem afetar o Java ou o auxiliar OAuth.
pub(super) fn configurar_alocador() {
    if std::env::var_os("MALLOC_ARENA_MAX").is_some()
        || std::env::var("GLIBC_TUNABLES").is_ok_and(|opcoes| {
            opcoes
                .split(':')
                .any(|opcao| opcao.starts_with("glibc.malloc.arena_max="))
        })
    {
        return;
    }
    // SAFETY: chamada antes de iniciar as threads do runtime e do GPUI.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
    }
}

struct Mapeamentos {
    pagina: usize,
    limpos: Vec<Range<usize>>,
}

fn regiao(linha: &str) -> Option<Range<usize>> {
    let mut campos = linha.split_whitespace();
    let (inicio, fim) = campos.next()?.split_once('-')?;
    if !matches!(campos.next()?, "r-xp" | "r--p") || !campos.nth(3)?.starts_with('/') {
        return None;
    }
    Some(usize::from_str_radix(inicio, 16).ok()?..usize::from_str_radix(fim, 16).ok()?)
}

fn limpos(arquivo: impl BufRead) -> std::io::Result<Vec<Range<usize>>> {
    let mut resultado = Vec::new();
    let mut atual = None;
    let mut sem_anonimas = false;
    for linha in arquivo.lines() {
        let linha = linha?;
        if linha.starts_with("Anonymous:") {
            sem_anonimas = linha.split_whitespace().nth(1) == Some("0");
        } else if linha.starts_with("Swap:") {
            if let Some(faixa) = atual.take() {
                if sem_anonimas && linha.split_whitespace().nth(1) == Some("0") {
                    resultado.push(faixa);
                }
            }
        } else if linha.as_bytes().first().is_some_and(u8::is_ascii_hexdigit)
            && linha
                .split_whitespace()
                .next()
                .is_some_and(|s| s.contains('-'))
        {
            sem_anonimas = false;
            atual = regiao(&linha);
        }
    }
    Ok(resultado)
}

impl Mapeamentos {
    fn paginas(&self, endereco: usize, tamanho: usize) -> Option<Range<usize>> {
        let fim = endereco.checked_add(tamanho)?;
        let fim = fim - fim % self.pagina;
        let inicio = endereco.checked_next_multiple_of(self.pagina)?;
        if inicio >= fim
            || !self
                .limpos
                .iter()
                .any(|m| m.start <= inicio && fim <= m.end)
        {
            return None;
        }
        Some(inicio..fim)
    }
}

unsafe extern "C" fn liberar_segmentos(
    objeto: *mut libc::dl_phdr_info,
    _: usize,
    dados: *mut libc::c_void,
) -> libc::c_int {
    // SAFETY: dl_iterate_phdr mantém o objeto carregado durante o callback.
    // O chamador mantém os mapeamentos vivos até o retorno da iteração.
    let info = unsafe { &*objeto };
    let mapas = unsafe { &*dados.cast::<Mapeamentos>() };
    if info.dlpi_name.is_null() || info.dlpi_phdr.is_null() {
        return 0;
    }
    let nome = unsafe { CStr::from_ptr(info.dlpi_name) }.to_bytes();
    let base = nome.rsplit(|&b| b == b'/').next().unwrap_or_default();
    if !nome.is_empty()
        && !base.starts_with(b"libLLVM")
        && !base.starts_with(b"libvulkan_")
        && !base.starts_with(b"libcrypto.so")
        && !base.starts_with(b"libssl.so")
        && !base.starts_with(b"libstdc++.so")
    {
        return 0;
    }
    let segmentos =
        unsafe { std::slice::from_raw_parts(info.dlpi_phdr, usize::from(info.dlpi_phnum)) };
    for segmento in segmentos {
        // Mesmo que o sistema tenha protegido o RELRO após as relocações,
        // o segmento ELF original era gravável e não pode ser descartado.
        if segmento.p_type != libc::PT_LOAD
            || segmento.p_flags & libc::PF_W != 0
            || segmento.p_filesz < 512 * 1024
        {
            continue;
        }
        let Some(endereco) = info.dlpi_addr.checked_add(segmento.p_vaddr) else {
            continue;
        };
        if let Some(faixa) = mapas.paginas(endereco as usize, segmento.p_filesz as usize) {
            // SAFETY: somente páginas completas, privadas e sem alterações
            // anônimas, contidas em um segmento imutável com backing de arquivo.
            unsafe {
                libc::madvise(faixa.start as *mut _, faixa.len(), libc::MADV_DONTNEED);
            }
        }
    }
    0
}

pub(super) fn devolver_blocos_livres() {
    // SAFETY: a glibc sincroniza as arenas e libera somente blocos livres.
    unsafe {
        libc::malloc_trim(0);
    }
}

pub(super) fn apos_navegacao() {
    // Evite faltas de página repetidas ao alternar rapidamente entre telas.
    static ULTIMA: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if let Ok(mut ultima) = ULTIMA.lock() {
        if ultima.is_none_or(|t| t.elapsed().as_secs() >= 60) {
            *ultima = Some(std::time::Instant::now());
            drop(ultima);
            concluir_abertura();
            return;
        }
    }
    devolver_blocos_livres();
}

pub(super) fn concluir_abertura() {
    devolver_blocos_livres();
    let Ok(estado) = std::fs::read_to_string("/proc/self/status") else {
        return;
    };
    if !estado.lines().any(|l| {
        l.strip_prefix("TracerPid:")
            .is_some_and(|v| v.trim() == "0")
    }) {
        return;
    }
    let Ok(arquivo) = std::fs::File::open("/proc/self/smaps") else {
        return;
    };
    let Ok(limpos) = limpos(std::io::BufReader::new(arquivo)) else {
        return;
    };
    // SAFETY: sysconf não recebe ponteiros. O callback é síncrono, sem reter dados.
    let pagina = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if pagina > 0 {
        let mut mapas = Mapeamentos {
            pagina: pagina as usize,
            limpos,
        };
        unsafe {
            libc::dl_iterate_phdr(
                Some(liberar_segmentos),
                std::ptr::addr_of_mut!(mapas).cast(),
            );
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn preserva_paginas_parciais_gravaveis_anonimas_e_modificadas() {
        let dados =
            b"1000-5000 r-xp 0000 00:01 1 /opt/Dome Launcher\nAnonymous: 0 kB\nSwap: 0 kB\n\
                      5000-6000 r--p 4000 00:01 1 /opt/Dome Launcher\nAnonymous: 4 kB\nSwap: 0 kB\n\
                      6000-7000 rw-p 5000 00:01 1 /opt/Dome Launcher\nAnonymous: 0 kB\nSwap: 0 kB\n\
                      7000-8000 r--p 0000 00:00 0 [heap]\nAnonymous: 0 kB\nSwap: 0 kB\n\
                      8000-9000 r--p 0000 00:01 1 /opt/Dome\nAnonymous: 0 kB\nSwap: 4 kB\n";
        let m = Mapeamentos {
            pagina: 4096,
            limpos: limpos(&dados[..]).unwrap(),
        };
        assert_eq!(m.paginas(0x1010, 0x3fe0), Some(0x2000..0x4000));
        assert_eq!(m.paginas(0x4000, 0x2000), None);
        assert_eq!(m.paginas(0x6000, 4096), None);
        assert_eq!(m.paginas(0x7000, 4096), None);
        assert_eq!(m.paginas(0x8000, 4096), None);
        assert_eq!(m.paginas(usize::MAX, 2), None);
    }
}
