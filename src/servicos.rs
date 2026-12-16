use std::sync::Arc;

use serde::Serialize;
use tokio::sync::broadcast;

use crate::aplicacao::diagnostico_crash::EstadoDiagnosticos;

#[derive(Clone)]
pub(crate) struct EventosLauncher {
    diagnosticos: Arc<EstadoDiagnosticos>,
    eventos: broadcast::Sender<(&'static str, serde_json::Value)>,
}

impl Default for EventosLauncher {
    fn default() -> Self {
        Self {
            diagnosticos: Arc::default(),
            eventos: broadcast::channel(128).0,
        }
    }
}

impl EventosLauncher {
    pub fn diagnosticos(&self) -> &EstadoDiagnosticos {
        &self.diagnosticos
    }

    pub fn emit(&self, nome: &'static str, dados: impl Serialize) -> serde_json::Result<()> {
        let dados = serde_json::to_value(dados)?;
        let _ = self.eventos.send((nome, dados));
        Ok(())
    }

    pub fn assinar(&self) -> broadcast::Receiver<(&'static str, serde_json::Value)> {
        self.eventos.subscribe()
    }
}
