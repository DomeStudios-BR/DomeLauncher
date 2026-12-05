use crate::launcher::{LauncherState, MinecraftAccount};

pub fn check_auth_status(state: &LauncherState) -> Option<MinecraftAccount> {
    if let Ok(lock) = state.account.lock() {
        lock.clone()
    } else {
        None
    }
}

pub fn logout(state: &LauncherState) -> Result<(), String> {
    state.clear_account()
}

pub fn esquecer_contas_e_reiniciar_onboarding(state: &LauncherState) -> Result<(), String> {
    state.clear_all_accounts()?;
    crate::launcher::salvar_sessao_social_local(None)?;
    Ok(())
}

pub fn list_minecraft_accounts(state: &LauncherState) -> Vec<MinecraftAccount> {
    state.list_accounts()
}

pub fn switch_minecraft_account(
    state: &LauncherState,
    uuid: String,
) -> Result<MinecraftAccount, String> {
    state.set_active_account(uuid.trim())
}

pub fn remove_minecraft_account(state: &LauncherState, uuid: String) -> Result<(), String> {
    state.remove_account(uuid.trim())
}

pub async fn refresh_token_interno(state: &LauncherState) -> Result<MinecraftAccount, String> {
    crate::auth_sisu::refresh_token_sisu_interno(state).await
}

/// Renova o token de acesso usando o refresh_token salvo
pub async fn refresh_token(state: &LauncherState) -> Result<MinecraftAccount, String> {
    refresh_token_interno(state).await
}
