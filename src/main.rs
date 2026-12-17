#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// As telas portadas passam a consumir os serviços durante a migração.
#![allow(dead_code)]

mod aplicacao;
mod auth;
mod auth_sisu;
mod comandos;
mod discord_social;
mod dome_social;
mod favoritos;
mod interface;
mod janela_oauth;
mod launcher;
mod servicos;
mod skin;
mod social_tempo_real;

pub(crate) use aplicacao::{
    anexar_headers_curseforge, timestamp_atual_segundos, CURSEFORGE_API_BASE,
};

fn main() -> std::process::ExitCode {
    #[cfg(all(target_os = "linux", feature = "oauth-externo"))]
    let resultado = interface::executar();
    #[cfg(not(all(target_os = "linux", feature = "oauth-externo")))]
    let resultado =
        if std::env::args_os().nth(1).as_deref() == Some(janela_oauth::ARGUMENTO.as_ref()) {
            janela_oauth::executar()
        } else {
            interface::executar()
        };
    match resultado {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("Dome Launcher: {erro:#}");
            std::process::ExitCode::FAILURE
        }
    }
}
