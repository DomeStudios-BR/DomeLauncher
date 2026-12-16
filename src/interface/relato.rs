use std::path::PathBuf;

use gpui::{AppContext, Context, Entity, PathPromptOptions, Window};
use gpui_component::input::{InputEvent, InputState};
use uuid::Uuid;

use crate::{
    comandos::{
        logs_instancia::obter_logs_relato_instancia,
        social_launcher::{
            anexos_relatos::{self, AnexoRelato},
            relatos_problemas::{self, DadosRelato, IssueCriada, PreviaRelato},
        },
    },
    dome_social::api_publica,
};

use super::{assets, video, Launcher};

mod diagnostico;
mod editor;
mod tela;

const REPOSITORIO_ISSUES: &str = "https://github.com/DomeStudios-BR/DomeLauncher/issues";
const LIMITE_ANEXOS: usize = 4;

pub(super) struct Relato {
    envio: Uuid,
    titulo: Entity<InputState>,
    descricao: editor::Editor,
    previa: Option<PreviaRelato>,
    carregando_previa: bool,
    incluir_logs: bool,
    mostrar_logs: bool,
    instancia: Option<String>,
    logs_jogo: Option<String>,
    consulta_logs: Uuid,
    carregando_logs: bool,
    logs_interface: String,
    anexando: bool,
    enviando: bool,
    envio_iniciado: bool,
    issue: Option<IssueCriada>,
    erro: Option<String>,
}

impl Relato {
    fn logs(&self) -> String {
        match self.logs_jogo.as_deref() {
            Some(logs) if !logs.is_empty() => format!(
                "{}\n{}",
                diagnostico::ultimos(logs, 18_000),
                diagnostico::ultimos(&self.logs_interface, 5_999)
            ),
            _ => self.logs_interface.clone(),
        }
    }

    fn bloqueado(&self) -> bool {
        self.enviando || self.anexando
    }

    fn pode_enviar(&self, cx: &Context<Launcher>) -> bool {
        !self.bloqueado()
            && !self.carregando_logs
            && self.previa.is_some()
            && self.issue.is_none()
            && (5..=120).contains(&self.titulo.read(cx).value().trim().chars().count())
            && self.descricao.serializar(false, cx).trim().chars().count() >= 10
            && self.descricao.serializar(true, cx).trim().chars().count() <= 10_000
    }
}

impl Launcher {
    pub(super) fn registrar_diagnostico(&mut self, mensagem: &str) {
        let linha = format!(
            "{} erro: {}",
            chrono::Utc::now().to_rfc3339(),
            diagnostico::sanitizar(mensagem)
        );
        self.diagnostico_interface
            .push_back(linha.chars().take(4_000).collect());
        while self.diagnostico_interface.len() > 200
            || self
                .diagnostico_interface
                .iter()
                .map(|linha| linha.chars().count() + 1)
                .sum::<usize>()
                > 24_000
        {
            self.diagnostico_interface.pop_front();
        }
    }

    pub(super) fn abrir_relato(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.relato.is_some() {
            return;
        }
        let titulo = cx.new(|cx| InputState::new(janela, cx).placeholder("O que deu errado?"));
        let descricao = editor::Editor::novo(janela, cx);
        cx.subscribe(&titulo, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        titulo.update(cx, |campo, cx| campo.focus(janela, cx));
        let envio = Uuid::new_v4();
        self.relato = Some(Relato {
            envio,
            titulo,
            descricao,
            previa: None,
            carregando_previa: true,
            incluir_logs: true,
            mostrar_logs: false,
            instancia: None,
            logs_jogo: None,
            consulta_logs: Uuid::nil(),
            carregando_logs: false,
            logs_interface: self
                .diagnostico_interface
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n"),
            anexando: false,
            enviando: false,
            envio_iniciado: false,
            issue: None,
            erro: None,
        });
        let tarefa = self
            .runtime
            .spawn(relatos_problemas::preparar_relato_problema());
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                if let Some(relato) = tela.relato.as_mut().filter(|r| r.envio == envio) {
                    relato.carregando_previa = false;
                    match resultado {
                        Ok(previa) => relato.previa = Some(previa),
                        Err(erro) => relato.erro = Some(diagnostico::sanitizar(&erro)),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn fechar_relato(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.relato.as_ref().is_some_and(Relato::bloqueado) {
            return;
        }
        if let Some(relato) = self.relato.take() {
            if !relato.envio_iniciado {
                if let Some(previa) = relato.previa {
                    let envio = relato.envio.to_string();
                    self.runtime.spawn(async move {
                        for midia in relato.descricao.midias() {
                            let anexo = midia.anexo.clone();
                            let _ = anexos_relatos::excluir_anexo_relato(
                                api_publica(),
                                previa.perfil_id.clone(),
                                envio.clone(),
                                anexo,
                            )
                            .await;
                        }
                    });
                }
            }
            self.foco.focus(janela);
            cx.notify();
        }
    }

    fn selecionar_logs_relato(&mut self, instancia: Option<String>, cx: &mut Context<Self>) {
        let Some(relato) = self.relato.as_mut().filter(|r| !r.envio_iniciado) else {
            return;
        };
        let envio = relato.envio;
        let consulta = Uuid::new_v4();
        relato.consulta_logs = consulta;
        relato.instancia = instancia.clone();
        relato.logs_jogo = None;
        relato.carregando_logs = false;
        let (Some(estado), Some(instancia)) = (self.estado.clone(), instancia) else {
            cx.notify();
            return;
        };
        relato.carregando_logs = true;
        let tarefa = self.runtime.spawn(async move {
            obter_logs_relato_instancia(instancia, &estado)
                .await
                .map(|logs| diagnostico::sanitizar(&logs))
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                if let Some(relato) = tela
                    .relato
                    .as_mut()
                    .filter(|r| r.envio == envio && r.consulta_logs == consulta)
                {
                    relato.carregando_logs = false;
                    match resultado {
                        Ok(logs) => relato.logs_jogo = Some(logs),
                        Err(_) => {
                            relato.erro = Some(
                                "Não foi possível ler os logs da instância selecionada.".into(),
                            )
                        }
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn anexar_arquivos_relato(
        &mut self,
        arquivos: Option<Vec<PathBuf>>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(relato) = self
            .relato
            .as_mut()
            .filter(|r| !r.bloqueado() && !r.envio_iniciado)
        else {
            return;
        };
        let Some(previa) = relato.previa.as_ref() else {
            return;
        };
        let envio = relato.envio;
        let perfil = previa.perfil_id.clone();
        let selecao = relato.descricao.selecionado(janela, cx);
        let limite = LIMITE_ANEXOS - relato.descricao.midias().filter(|m| m.visivel).count();
        if limite == 0 {
            return;
        }
        let seletor = arquivos.is_none().then(|| {
            cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: true,
                prompt: Some("Anexar imagens ou vídeos ao relato".into()),
            })
        });
        relato.anexando = true;
        relato.erro = None;
        let runtime = self.runtime.clone();
        cx.spawn_in(janela, async move |tela, cx| {
            let resultado = match (arquivos, seletor) {
                (Some(arquivos), _) => Ok(arquivos),
                (_, Some(seletor)) => match seletor.await {
                    Ok(Ok(arquivos)) => Ok(arquivos.unwrap_or_default()),
                    _ => Err("Não foi possível abrir o seletor de arquivos."),
                },
                _ => Ok(Vec::new()),
            };
            let (midias, erros) = match resultado {
                Ok(arquivos) if arquivos.len() <= limite => runtime
                    .spawn(enviar_anexos_relato(arquivos, perfil, envio))
                    .await
                    .unwrap_or_else(|erro| (Vec::new(), vec![erro.to_string()])),
                Ok(_) => (
                    Vec::new(),
                    vec!["Inclua até quatro anexos por relato.".into()],
                ),
                Err(erro) => (Vec::new(), vec![erro.into()]),
            };
            let _ = cx.update(|janela, app| {
                let _ = tela.update(app, |tela, cx| {
                    if let Some(relato) = tela.relato.as_mut().filter(|r| r.envio == envio) {
                        relato.anexando = false;
                        relato.descricao.inserir(selecao, midias, janela, cx);
                        if !erros.is_empty() {
                            relato.erro = Some(diagnostico::sanitizar(&erros.join("\n")));
                        }
                        cx.notify();
                    }
                });
            });
        })
        .detach();
        cx.notify();
    }

    fn alternar_anexo_relato(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(relato) = self
            .relato
            .as_mut()
            .filter(|r| !r.envio_iniciado && !r.bloqueado())
        else {
            return;
        };
        if relato
            .descricao
            .midias()
            .filter(|midia| midia.visivel)
            .count()
            >= LIMITE_ANEXOS
            && relato
                .descricao
                .midias()
                .any(|midia| midia.anexo.id == id && !midia.visivel)
        {
            return;
        }
        relato.descricao.alternar_midia(id);
        cx.notify();
    }

    fn reproduzir_anexo_relato(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(relato) = self.relato.as_mut() else {
            return;
        };
        let Some(midia) = relato
            .descricao
            .trechos
            .iter_mut()
            .filter_map(|trecho| trecho.midia.as_mut())
            .find(|midia| midia.anexo.id == id && midia.visivel)
        else {
            return;
        };
        if midia.video.is_none() {
            midia.video = Some(video::iniciar_video(
                alhazen_gpui::Source::File(midia.arquivo.clone()),
                cx,
            ));
            cx.notify();
        }
    }

    fn enviar_relato(&mut self, cx: &mut Context<Self>) {
        let Some(relato) = self.relato.as_mut().filter(|r| r.pode_enviar(cx)) else {
            return;
        };
        let Some(previa) = relato.previa.as_ref() else {
            return;
        };
        let envio = relato.envio;
        let dados = DadosRelato {
            envio_id: envio.to_string(),
            perfil_id: previa.perfil_id.clone(),
            titulo: relato.titulo.read(cx).value().to_string(),
            descricao: relato.descricao.serializar(true, cx),
            logs: relato.incluir_logs.then(|| relato.logs()),
            anexos: relato
                .descricao
                .midias()
                .filter(|midia| midia.visivel)
                .map(|midia| midia.anexo.clone())
                .collect(),
        };
        if !relato.envio_iniciado {
            let removidos: Vec<_> = relato
                .descricao
                .midias()
                .filter(|midia| !midia.visivel)
                .map(|midia| midia.anexo.clone())
                .collect();
            let perfil = previa.perfil_id.clone();
            self.runtime.spawn(async move {
                for anexo in removidos {
                    let _ = anexos_relatos::excluir_anexo_relato(
                        api_publica(),
                        perfil.clone(),
                        envio.to_string(),
                        anexo,
                    )
                    .await;
                }
            });
        }
        relato.enviando = true;
        relato.envio_iniciado = true;
        relato.erro = None;
        let tarefa = self
            .runtime
            .spawn(relatos_problemas::enviar_relato_problema(
                api_publica(),
                dados,
            ));
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                if let Some(relato) = tela.relato.as_mut().filter(|r| r.envio == envio) {
                    relato.enviando = false;
                    match resultado {
                        Ok(issue) => {
                            relato.descricao.interromper_videos();
                            relato.issue = Some(issue);
                        }
                        Err(erro) => relato.erro = Some(diagnostico::sanitizar(&erro)),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }
}

async fn enviar_anexos_relato(
    arquivos: Vec<PathBuf>,
    perfil: String,
    envio: Uuid,
) -> (Vec<editor::Midia>, Vec<String>) {
    let mut midias = Vec::new();
    let mut erros = Vec::new();
    for arquivo in arquivos {
        let nome = arquivo
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let Some(caminho) = arquivo.to_str() else {
            erros.push(format!("Não foi possível abrir {nome}."));
            continue;
        };
        let resultado = anexos_relatos::enviar_anexo_relato(
            api_publica(),
            perfil.clone(),
            envio.to_string(),
            Uuid::new_v4().to_string(),
            caminho.into(),
        )
        .await;
        match resultado {
            Ok(anexo) => {
                let mut imagem = None;
                if anexo.tipo.starts_with("image/") {
                    use tokio::io::AsyncReadExt;
                    if let Ok(arquivo) = tokio::fs::File::open(&arquivo).await {
                        let mut bytes = Vec::new();
                        const LIMITE: u64 = 16 * 1024 * 1024;
                        if arquivo
                            .take(LIMITE + 1)
                            .read_to_end(&mut bytes)
                            .await
                            .is_ok()
                            && bytes.len() as u64 <= LIMITE
                        {
                            imagem = assets::formato_imagem(bytes);
                        }
                    }
                }
                midias.push(editor::Midia {
                    nome,
                    anexo: AnexoRelato {
                        id: anexo.id,
                        tipo: anexo.tipo,
                    },
                    imagem,
                    arquivo,
                    visivel: true,
                    video: None,
                });
            }
            Err(erro) => erros.push(erro),
        }
    }
    (midias, erros)
}
