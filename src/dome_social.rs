use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::{
    comandos::social_launcher::{self as api, PerfilSocialLauncherApi},
    launcher::{carregar_sessao_social_local, salvar_sessao_social_local, MinecraftAccount},
};

pub fn api_publica() -> String {
    [
        "DOME_API_PUBLIC_URL",
        "DOME_API_URL",
        "VITE_DOME_API_PUBLIC_URL",
        "VITE_DOME_API_URL",
        "VITE_API_PUBLIC_URL",
    ]
    .into_iter()
    .filter_map(|nome| std::env::var(nome).ok())
    .map(|valor| valor.trim().trim_end_matches('/').to_owned())
    .find(|valor| !valor.is_empty())
    .unwrap_or_else(|| "https://api.domestudios.com.br".to_owned())
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessaoSocial {
    access_token: String,
    refresh_token: String,
    expira_em: String,
    perfil: PerfilSocialLauncherApi,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Renovacao {
    access_token: String,
    expira_em: String,
    refresh_token: Option<String>,
}

#[derive(Clone, Default)]
pub struct ServicoSocial {
    // A renovação e a troca de perfil escrevem no mesmo arquivo protegido.
    persistencia: Arc<Mutex<()>>,
}

impl ServicoSocial {
    async fn estado_atual(&self) -> Result<Option<SessaoSocial>, String> {
        let Some(mut sessao) = carregar()? else {
            return Ok(None);
        };
        let expira = chrono::DateTime::parse_from_rfc3339(&sessao.expira_em)
            .map_err(|_| "A sessão Dome tem uma validade inválida.")?;
        if expira <= chrono::Utc::now() + chrono::Duration::seconds(20) {
            let resposta =
                api::refresh_launcher_social_session(api_publica(), sessao.refresh_token.clone())
                    .await?;
            let resposta: Renovacao = serde_json::from_value(resposta)
                .map_err(|_| "A Dome não retornou uma sessão válida.")?;
            sessao.access_token = resposta.access_token;
            sessao.expira_em = resposta.expira_em;
            if let Some(token) = resposta.refresh_token {
                sessao.refresh_token = token;
            }
            gravar(&sessao)?;
        }
        Ok(Some(sessao))
    }

    pub async fn perfil_salvo(&self) -> Result<Option<PerfilSocialLauncherApi>, String> {
        let _persistencia = self.persistencia.lock().await;
        Ok(self.estado_atual().await?.map(|sessao| sessao.perfil))
    }

    pub async fn token(&self) -> Result<String, String> {
        let _persistencia = self.persistencia.lock().await;
        self.estado_atual()
            .await?
            .map(|sessao| sessao.access_token)
            .ok_or_else(|| "Entre com a Microsoft para ativar o perfil Dome.".into())
    }

    pub(crate) async fn token_para_perfil(&self, perfil: &str) -> Result<String, String> {
        let _persistencia = self.persistencia.lock().await;
        self.estado_atual()
            .await?
            .filter(|sessao| sessao.perfil.perfil_id == perfil)
            .map(|sessao| sessao.access_token)
            .ok_or_else(|| "A sessão Dome mudou durante a conexão.".into())
    }

    pub async fn autenticar(
        &self,
        conta: MinecraftAccount,
    ) -> Result<PerfilSocialLauncherApi, String> {
        let _persistencia = self.persistencia.lock().await;
        let sessao = if let Some(mut sessao) = self.estado_atual().await? {
            if !sessao
                .perfil
                .contas_minecraft_vinculadas
                .iter()
                .any(|vinculo| vinculo.uuid == conta.uuid)
            {
                let resposta = api::link_launcher_minecraft_account(
                    api_publica(),
                    sessao.access_token.clone(),
                    api::PayloadVincularMinecraftSocialLauncherApi {
                        uuid: conta.uuid,
                        nome: conta.name,
                        minecraft_access_token: conta.access_token,
                    },
                )
                .await?;
                sessao.perfil = resposta
                    .perfil
                    .ok_or("A Dome não retornou o perfil depois de vincular a conta.")?;
            }
            sessao
        } else {
            let resposta =
                api::exchange_launcher_minecraft_session(api_publica(), conta.access_token).await?;
            serde_json::from_value(resposta)
                .map_err(|_| "A Dome não retornou uma sessão válida.")?
        };
        gravar(&sessao)?;
        Ok(sessao.perfil)
    }

    pub async fn esquecer_contas(
        &self,
        estado: &crate::launcher::LauncherState,
    ) -> Result<(), String> {
        let token = {
            let _persistencia = self.persistencia.lock().await;
            let token = carregar().ok().flatten().map(|sessao| sessao.access_token);
            crate::auth::esquecer_contas_e_reiniciar_onboarding(estado)?;
            token
        };
        if let Some(token) = token {
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(4),
                api::logout_launcher_social(api_publica(), token),
            )
            .await;
        }
        Ok(())
    }

    pub async fn atualizar_perfil(&self, perfil: PerfilSocialLauncherApi) -> Result<(), String> {
        let _persistencia = self.persistencia.lock().await;
        let mut sessao = carregar()?.ok_or("A sessão Dome já foi encerrada.")?;
        if sessao.perfil.perfil_id != perfil.perfil_id {
            return Err("A sessão Dome mudou durante a operação.".into());
        }
        sessao.perfil = perfil;
        gravar(&sessao)
    }

    pub async fn conectar_discord(&self) -> Result<PerfilSocialLauncherApi, String> {
        use crate::janela_oauth::{self, Provedor};
        let token = self.token().await?;
        let client_id = configuracao(&[
            "DOME_CLIENT_ID",
            "DOME_APP_ID",
            "DOME_DISCORD_CLIENT_ID",
            "VITE_DOME_CLIENT_ID",
            "VITE_DOME_APP_ID",
            "VITE_DOME_DISCORD_CLIENT_ID",
        ])
        .unwrap_or_else(|| "1380421346605138041".into());
        let retorno = configuracao(&[
            "DOME_REDIRECT_URI",
            "DOME_DISCORD_REDIRECT_URI",
            "VITE_DOME_REDIRECT_URI",
            "VITE_DOME_DISCORD_REDIRECT_URI",
        ])
        .unwrap_or_else(|| "https://domestudios.com.br/domelauncher".into());
        let escopo = configuracao(&["DOME_DISCORD_SCOPES", "VITE_DOME_DISCORD_SCOPES"]);
        let resposta = crate::discord_social::login_discord_social(
            api_publica(),
            client_id,
            retorno,
            escopo,
            Some(token),
            |url, retorno| janela_oauth::autenticar(Provedor::Discord, url, retorno),
        )
        .await?;
        let perfil = serde_json::from_value::<api::RespostaSalvarPerfilSocialLauncherApi>(resposta)
            .ok()
            .and_then(|resposta| resposta.perfil)
            .ok_or("A Dome não retornou o perfil após vincular o Discord.")?;
        self.atualizar_perfil(perfil.clone()).await?;
        Ok(perfil)
    }
}

fn configuracao(nomes: &[&str]) -> Option<String> {
    nomes
        .iter()
        .filter_map(|nome| std::env::var(nome).ok())
        .map(|valor| valor.trim().to_owned())
        .find(|valor| !valor.is_empty())
}

fn carregar() -> Result<Option<SessaoSocial>, String> {
    carregar_sessao_social_local()?
        .map(|dados| {
            serde_json::from_str(&dados)
                .map_err(|_| "Não foi possível ler a sessão Dome salva.".to_owned())
        })
        .transpose()
}

fn gravar(sessao: &SessaoSocial) -> Result<(), String> {
    salvar_sessao_social_local(Some(
        serde_json::to_string(sessao).map_err(|_| "Sessão Dome inválida.")?,
    ))
}
