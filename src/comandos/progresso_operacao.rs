use serde::Serialize;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;

pub(crate) type CanalProgresso = Option<UnboundedSender<ProgressoOperacao>>;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProgressoOperacao {
    pub porcentagem: u8,
    pub etapa: String,
}

#[derive(Clone, Default)]
pub(crate) struct Acompanhamento {
    canal: CanalProgresso,
    inicio: u8,
    fim: u8,
    ultimo: Arc<Mutex<(u8, String)>>,
}

impl Acompanhamento {
    pub fn novo(canal: CanalProgresso) -> Self {
        Self {
            canal,
            fim: 100,
            ..Self::default()
        }
    }

    pub fn faixa(&self, inicio: u8, fim: u8) -> Self {
        let intervalo = u16::from(self.fim.saturating_sub(self.inicio));
        let converter =
            |valor: u8| self.inicio + (intervalo * u16::from(valor.min(100)) / 100) as u8;
        Self {
            inicio: converter(inicio),
            fim: converter(fim),
            ..self.clone()
        }
    }

    pub fn informar(&self, etapa: &str, atual: u64, total: u64) {
        let Some(canal) = &self.canal else {
            return;
        };
        let fracao = if total == 0 {
            0.0
        } else {
            (atual as f64 / total as f64).clamp(0.0, 1.0)
        };
        let porcentagem =
            self.inicio + (f64::from(self.fim.saturating_sub(self.inicio)) * fracao) as u8;
        let Ok(mut ultimo) = self.ultimo.lock() else {
            return;
        };
        if porcentagem < ultimo.0 || (porcentagem == ultimo.0 && ultimo.1 == etapa) {
            return;
        }
        *ultimo = (porcentagem, etapa.into());
        let _ = canal.send(ProgressoOperacao {
            porcentagem,
            etapa: etapa.into(),
        });
    }

    pub fn informar_download(&self, etapa: &str, bytes: u64, total: u64) {
        if total == 0 {
            self.informar(&format!("{etapa} · {} MB", bytes / 1_000_000), 0, 1);
        } else {
            self.informar(etapa, bytes, total);
        }
    }

    pub fn concluir(&self, etapa: &str) {
        self.informar(etapa, 1, 1);
    }
}

// A fração inteira pode não mudar por dezenas de arquivos. Mostre também
// os bytes recebidos, limitando as notificações enviadas para a interface.
pub(crate) struct ContadorArquivos {
    progresso: Acompanhamento,
    total: usize,
    etapa: &'static str,
    estado: Mutex<(usize, u64, std::time::Instant)>,
}

impl ContadorArquivos {
    pub fn novo(progresso: Acompanhamento, total: usize, etapa: &'static str) -> Self {
        progresso.informar(&format!("{etapa} (0/{total})"), 0, total as u64);
        Self {
            progresso,
            total,
            etapa,
            estado: Mutex::new((0, 0, std::time::Instant::now())),
        }
    }

    pub fn receber(&self, bytes: usize) {
        self.atualizar(0, bytes);
    }

    pub fn concluir_arquivo(&self) {
        self.atualizar(1, 0);
    }

    fn atualizar(&self, arquivos: usize, bytes: usize) {
        let Ok(mut estado) = self.estado.lock() else {
            return;
        };
        estado.0 += arquivos;
        estado.1 += bytes as u64;
        if estado.0 < self.total && estado.2.elapsed().as_millis() < 150 {
            return;
        }
        estado.2 = std::time::Instant::now();
        let mut etapa = format!("{} ({}/{})", self.etapa, estado.0, self.total);
        if estado.1 > 0 {
            etapa.push_str(&format!(" · {:.1} MB", estado.1 as f64 / 1_000_000.));
        }
        self.progresso
            .informar(&etapa, estado.0 as u64, self.total as u64);
    }
}

pub(crate) async fn ler_download(
    resposta: reqwest::Response,
    acompanhamento: &Acompanhamento,
    etapa: &str,
) -> Result<Vec<u8>, String> {
    use futures::StreamExt;
    let resposta = resposta
        .error_for_status()
        .map_err(|e| e.without_url().to_string())?;
    let total = resposta.content_length().unwrap_or(0);
    let mut partes = resposta.bytes_stream();
    let mut bytes = Vec::new();
    acompanhamento.informar(etapa, 0, total);
    while let Some(parte) = partes.next().await {
        let parte = parte.map_err(|e| e.without_url().to_string())?;
        bytes.extend_from_slice(&parte);
        acompanhamento.informar_download(etapa, bytes.len() as u64, total);
    }
    acompanhamento.concluir(etapa);
    Ok(bytes)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn download_sem_tamanho_mostra_bytes_sem_inventar_porcentagem() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let download = Acompanhamento::novo(Some(tx)).faixa(5, 40);
        download.informar_download("Baixando", 1_000_000, 0);
        download.informar_download("Baixando", 1_005_000, 0);
        download.informar_download("Baixando", 2_000_000, 0);
        assert_eq!(rx.try_recv().unwrap().porcentagem, 5);
        assert_eq!(rx.try_recv().unwrap().etapa, "Baixando · 2 MB");
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn contador_agrupa_eventos_e_sempre_informa_o_ultimo_arquivo() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let progresso = Acompanhamento::novo(Some(tx)).faixa(60, 80);
        let contador = ContadorArquivos::novo(progresso, 2, "Restaurando");
        contador.receber(1_500_000);
        contador.concluir_arquivo();
        contador.concluir_arquivo();
        assert_eq!(rx.try_recv().unwrap().porcentagem, 60);
        let fim = std::iter::from_fn(|| rx.try_recv().ok()).last().unwrap();
        assert_eq!(fim.porcentagem, 80);
        assert_eq!(fim.etapa, "Restaurando (2/2) · 1.5 MB");
    }

    #[test]
    fn mantem_progresso_crescente_e_reserva_cem_para_conclusao() {
        let (canal, mut recebidas) = tokio::sync::mpsc::unbounded_channel();
        let progresso = Acompanhamento::novo(Some(canal));
        progresso.informar("Preparando", 0, 1);
        let download = progresso.faixa(10, 90);
        download.informar("Baixando", 50, 100);
        download.informar("Resposta atrasada", 10, 100);
        download.concluir("Download recebido");
        progresso.concluir("Instalação concluída");
        let mensagens: Vec<_> = std::iter::from_fn(|| recebidas.try_recv().ok())
            .map(|progresso| progresso.porcentagem)
            .collect();
        assert_eq!(mensagens, [0, 50, 90, 100]);
    }
}
