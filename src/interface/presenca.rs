use std::time::Duration;

use tokio::{runtime::Handle, sync::watch};

use crate::comandos::presenca_discord::{
    atualizar_discord_presence, encerrar_discord_presence, EstadoDiscordPresence,
    PresencaDiscordPayload,
};

use super::{Launcher, Pagina};

pub(super) struct Presenca(watch::Sender<Option<PresencaDiscordPayload>>);

impl Presenca {
    pub(super) fn nova(runtime: &Handle) -> Self {
        let (enviar, mut receber) = watch::channel::<Option<PresencaDiscordPayload>>(None);
        runtime.spawn(async move {
            let estado = EstadoDiscordPresence::default();
            while receber.changed().await.is_ok() {
                loop {
                    let payload = receber.borrow_and_update().clone();
                    let Some(payload) = payload else {
                        let _ = encerrar_discord_presence(&estado);
                        break;
                    };
                    if atualizar_discord_presence(&estado, payload).await.is_ok() {
                        break;
                    }
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(20)) => {}
                        resultado = receber.changed() => {
                            if resultado.is_err() {
                                let _ = encerrar_discord_presence(&estado);
                                return;
                            }
                        }
                    }
                }
            }
            let _ = encerrar_discord_presence(&estado);
        });
        Self(enviar)
    }
}

impl Launcher {
    pub(super) fn instancia_em_execucao(&self) -> Option<&crate::launcher::Instance> {
        self.instancias
            .iter()
            .find(|instancia| {
                self.selecionada.as_ref() == Some(&instancia.id)
                    && self.execucoes.get(&instancia.id) == Some(&true)
            })
            .or_else(|| {
                self.instancias
                    .iter()
                    .find(|i| self.execucoes.get(&i.id) == Some(&true))
            })
    }

    pub(super) fn atualizar_presenca_discord(&self) {
        if !self
            .configuracoes
            .as_ref()
            .is_some_and(|cfg| cfg.discord_rpc_ativo)
        {
            self.presenca.0.send_replace(None);
            return;
        }
        let (detalhes, estado) = if let Some(instancia) = self.instancia_em_execucao() {
            (
                self.servidores_em_execucao.get(&instancia.id).map_or_else(
                    || format!("Jogando {}", instancia.name),
                    |endereco| format!("Jogando no servidor {endereco}"),
                ),
                super::biblioteca::versao(instancia),
            )
        } else {
            match &self.pagina {
                Pagina::Configuracoes => {
                    ("Nas Configurações".into(), "Ajustando o launcher".into())
                }
                Pagina::Explorar => (
                    "Explorando conteúdo".into(),
                    "Mods, modpacks e shaders".into(),
                ),
                Pagina::Projeto(projeto) => (
                    format!("Vendo {}", projeto.title),
                    format!("Projeto {}", projeto.tipo),
                ),
                Pagina::Instancia(id) => self
                    .instancias
                    .iter()
                    .find(|i| &i.id == id)
                    .map(|i| {
                        (
                            format!("Gerenciando {}", i.name),
                            super::biblioteca::versao(i),
                        )
                    })
                    .unwrap_or_else(|| {
                        (
                            "Gerenciando instância".into(),
                            "Ajustando arquivos e conteúdo".into(),
                        )
                    }),
                Pagina::Favoritos => ("Nos Favoritos".into(), "Organizando biblioteca".into()),
                Pagina::Skins => ("No Gerenciador de Skins".into(), "Visualizando…".into()),
                _ => ("Na tela inicial".into(), "Escolhendo o que jogar".into()),
            }
        };
        self.presenca.0.send_replace(Some(PresencaDiscordPayload {
            detalhes,
            estado: Some(estado),
        }));
    }
}
