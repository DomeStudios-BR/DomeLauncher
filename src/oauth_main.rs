// O executável principal dos pacotes Linux não precisa carregar GTK e WebKit.
#[allow(dead_code)]
mod janela_oauth;

fn main() -> anyhow::Result<()> {
    anyhow::ensure!(
        std::env::args_os().nth(1).as_deref() == Some(janela_oauth::ARGUMENTO.as_ref())
    );
    janela_oauth::executar()
}
