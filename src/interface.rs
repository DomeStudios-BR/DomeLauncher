use anyhow::Context as _;
use gpui::prelude::FluentBuilder;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use gpui::{
    div, px, rgb, rgba, size, AppContext, Application, Bounds, Context, FocusHandle,
    InteractiveElement, IntoElement, KeyBinding, ParentElement, Render, StatefulInteractiveElement,
    Styled, TitlebarOptions, Window, WindowBounds, WindowOptions,
};
use gpui_component::{
    input::{InputEvent, InputState},
    Root, Theme, ThemeMode,
};
use tokio::runtime::{Builder, Handle};

use crate::{
    aplicacao::{instancias_basicas, lancamento_jogo},
    auth,
    comandos::{configuracoes_java, instancia_sistema},
    launcher::{Instance, LauncherState},
    servicos::EventosLauncher,
};

mod animacoes;
mod assets;
#[cfg(any(target_os = "linux", target_os = "windows"))]
mod atualizacao;
mod biblioteca;
mod componentes;
mod configuracoes;
mod cores;
mod criar_instancia;
mod dome_id;
mod editor_icone;
mod encaminhamento;
mod explorar;
mod favoritos;
mod filtros_catalogo;
mod inicio;
mod instancia;
mod login;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod memoria_linux;
mod motd;
mod novidades;
mod perfil;
mod presenca;
mod projeto;
mod projetos;
mod relato;
mod rolagem;
mod skins;
mod social;
mod video;

use componentes::{botao, icone, painel};
use inicio::{Artigo, EstadoNoticias};

gpui::actions!(
    dome,
    [Voltar, Avancar, FecharModal, ProximaCelula, CelulaAnterior]
);

const ALTURA_TOPO: gpui::Pixels = px(68.);
const FOLGA_CONTEUDO: gpui::Pixels = px(24.);
const ESPACO_BARRA_JOGO: gpui::Pixels = px(112.);

pub(crate) fn executar() -> anyhow::Result<()> {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    memoria_linux::configurar_alocador();
    let convite = encaminhamento::convite_da_linha_de_comando();
    let Some(primaria) = encaminhamento::InstanciaPrimaria::adquirir(
        &crate::launcher::pasta_dados_launcher(),
        convite.as_deref(),
    )
    .context("Não foi possível encaminhar a abertura do launcher")?
    else {
        return Ok(());
    };
    let runtime = Builder::new_multi_thread()
        .worker_threads(std::thread::available_parallelism().map_or(2, |n| n.get().min(4)))
        .enable_all()
        .build()?;
    let executor = runtime.handle().clone();
    let erro_janela = Rc::new(RefCell::new(None));
    let erro_abertura = erro_janela.clone();
    let assets = assets::Assets::carregar()?;

    let imagens = assets::ClienteImagens {
        runtime: executor.clone(),
        cliente: assets::cliente_http_imagens()?,
    };
    Application::new().with_assets(assets).run(move |app| {
        app.set_http_client(Arc::new(imagens));
        gpui_component::init(app);
        Theme::change(ThemeMode::Dark, None, app);
        if let Err(erro) = app.text_system().add_fonts(assets::fontes()) {
            eprintln!("Dome Launcher: não foi possível carregar as fontes: {erro:#}");
        }
        app.bind_keys([
            KeyBinding::new("tab", ProximaCelula, Some("TabelaDescricao")),
            KeyBinding::new("shift-tab", CelulaAnterior, Some("TabelaDescricao")),
            KeyBinding::new("alt-left", Voltar, Some("Launcher")),
            KeyBinding::new("alt-right", Avancar, Some("Launcher")),
            KeyBinding::new("escape", FecharModal, Some("Launcher")),
        ]);

        let opcoes = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1280.), px(800.)),
                app,
            ))),
            window_min_size: Some(size(px(960.), px(640.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Dome Launcher".into()),
                ..Default::default()
            }),
            app_id: Some("com.dome.launcher".into()),
            ..Default::default()
        };
        app.on_window_closed(|app| {
            if app.windows().is_empty() {
                app.quit();
            }
        })
        .detach();
        let resultado = app.open_window(opcoes, |janela, app| {
            let tela = app.new(|cx| Launcher::novo(executor, convite, janela, cx));
            tela.read(app).foco.focus(janela);
            tela.update(app, |tela, cx| {
                tela.escutar_ativacoes(primaria, janela, cx);
            });
            let fraca = tela.downgrade();
            janela.on_window_should_close(app, move |_, app| {
                fraca
                    .update(app, |tela, cx| {
                        #[cfg(any(target_os = "linux", target_os = "windows"))]
                        if tela.atualizacao.instalando() {
                            return false;
                        }
                        tela.pode_fechar_ajustes_instancias(cx)
                            && tela.pode_fechar_configuracoes(cx)
                    })
                    .unwrap_or(true)
            });
            app.new(|cx| Root::new(tela, janela, cx))
        });
        if let Err(erro) = resultado {
            *erro_abertura.borrow_mut() = Some(erro.context("Não foi possível abrir a janela"));
            app.quit();
        } else {
            app.activate(true);
        }
    });
    runtime.shutdown_background();
    #[cfg(target_os = "linux")]
    atualizacao::reiniciar_appimage()?;
    let erro = erro_janela.borrow_mut().take();
    match erro {
        Some(erro) => Err(erro),
        None => Ok(()),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Pagina {
    #[default]
    Inicio,
    Explorar,
    Favoritos,
    Skins,
    Projetos,
    Projeto(Box<crate::favoritos::ProjetoFavorito>),
    VersaoModpack(String),
    Perfil(Option<String>),
    Configuracoes,
    Instancia(String),
    BuscaInstancia(String),
}

impl Pagina {
    fn titulo(&self) -> &'static str {
        match self {
            Self::Inicio => "Início",
            Self::Explorar => "Explorar",
            Self::Projeto(_) | Self::VersaoModpack(_) => "Projeto",
            Self::Favoritos => "Favoritos",
            Self::Skins => "Skins",
            Self::Projetos => "Projetos",
            Self::Perfil(_) => "Perfil",
            Self::Configuracoes => "Configurações",
            Self::Instancia(_) | Self::BuscaInstancia(_) => "Instância",
        }
    }
}

struct Launcher {
    runtime: Handle,
    eventos: EventosLauncher,
    estado: Option<LauncherState>,
    configuracoes: Option<configuracoes_java::GlobalSettings>,
    tela_configuracoes: configuracoes::TelaConfiguracoes,
    presenca: presenca::Presenca,
    foco: FocusHandle,
    pagina: Pagina,
    anteriores: Vec<Pagina>,
    limpeza_paginas: Option<gpui::Task<()>>,
    proximas: Vec<Pagina>,
    instancias: Vec<Instance>,
    pastas_pendentes: Vec<String>,
    icones: HashMap<String, Arc<gpui::Image>>,
    selecionada: Option<String>,
    barra_jogo: animacoes::BarraInstancia,
    conta: Option<String>,
    login: login::Login,
    onboarding: bool,
    pedido_site: Option<String>,
    social_dome: social::PainelSocial,
    perfil_tela: perfil::TelaPerfil,
    favoritos: favoritos::Favoritos,
    skins: skins::TelaSkins,
    execucoes: HashMap<String, bool>,
    servidores_em_execucao: HashMap<String, String>,
    operacao: Option<String>,
    troca: Option<(String, String)>,
    lista_execucoes: bool,
    exclusoes: biblioteca::Exclusoes,
    aviso_exportacao: Option<(String, Option<String>)>,
    exportacao_lote: bool,
    erro: Option<String>,
    recentes: inicio::Recentes,
    noticias: EstadoNoticias,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    atualizacao: atualizacao::Estado,
    novidades: Option<novidades::Novidades>,
    artigo: Option<Artigo>,
    dialogo: animacoes::Dialogo,
    importacao: biblioteca::Importacao,
    menu_biblioteca: Option<biblioteca::Menu>,
    versao_biblioteca: Option<String>,
    analise_biblioteca: Option<biblioteca::Analise>,
    preferencias_biblioteca: biblioteca::Preferencias,
    menu_instancia: bool,
    edicao_instancia: Option<biblioteca::EdicaoInstancia>,
    modpacks_instalados: HashMap<String, crate::comandos::modpacks::ModpackInfo>,
    consulta_modpacks: u64,
    social: bool,
    detalhe: Option<instancia::Detalhe>,
    configuracoes_instancias: HashMap<String, instancia::ajustes::Ajustes>,
    fechar_depois_ajustes: bool,
    relato: Option<relato::Relato>,
    videos_descricao: HashMap<url::Url, gpui::Entity<alhazen_gpui::VideoPlayer>>,
    diagnostico_interface: std::collections::VecDeque<String>,
    buscas_instancias: HashMap<String, instancia::busca::Busca>,
    nome_grupo_biblioteca: gpui::Entity<InputState>,
    filtro_biblioteca: gpui::Entity<InputState>,
    biblioteca_fixa: Rc<Cell<bool>>,
    explorar: explorar::Explorar,
    projeto: projeto::TelaProjeto,
    projetos: projetos::TelaProjetos,
    editor_icone: Option<editor_icone::EditorIcone>,
    criacoes: Vec<criar_instancia::Criando>,
    criacao: Option<criar_instancia::Criacao>,
}

impl Launcher {
    fn novo(
        runtime: Handle,
        convite: Option<String>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let nome_grupo_biblioteca =
            cx.new(|cx| InputState::new(janela, cx).placeholder("Nome do grupo"));
        cx.subscribe(&nome_grupo_biblioteca, |tela, _, evento, cx| {
            if matches!(evento, InputEvent::PressEnter { .. }) {
                tela.salvar_nome_grupo(cx);
            }
        })
        .detach();
        let filtro_biblioteca =
            cx.new(|cx| InputState::new(janela, cx).placeholder("Buscar instâncias..."));
        cx.subscribe(&filtro_biblioteca, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let pedido_site = convite
            .as_deref()
            .and_then(encaminhamento::pedido_site)
            .map(str::to_owned);
        let convite = convite.filter(|_| pedido_site.is_none());
        let (social_dome, eventos_sociais) =
            social::PainelSocial::novo(&runtime, convite, janela, cx);
        cx.observe_window_activation(janela, |tela, w, cx| {
            if w.is_window_active() {
                tela.carregar_recentes(cx);
            }
        })
        .detach();
        let mut tela = Self {
            presenca: presenca::Presenca::nova(&runtime),
            runtime,
            eventos: EventosLauncher::default(),
            estado: None,
            configuracoes: None,
            tela_configuracoes: configuracoes::TelaConfiguracoes::nova(janela, cx),
            foco: cx.focus_handle(),
            pagina: Pagina::Inicio,
            anteriores: Vec::new(),
            limpeza_paginas: None,
            proximas: Vec::new(),
            instancias: Vec::new(),
            pastas_pendentes: Vec::new(),
            icones: HashMap::new(),
            selecionada: None,
            barra_jogo: Default::default(),
            conta: None,
            login: login::Login::default(),
            onboarding: false,
            pedido_site,
            social_dome,
            perfil_tela: perfil::TelaPerfil::novo(janela, cx),
            favoritos: favoritos::Favoritos::novo(janela, cx),
            skins: skins::TelaSkins::nova(janela, cx),
            execucoes: HashMap::new(),
            servidores_em_execucao: HashMap::new(),
            operacao: None,
            troca: None,
            lista_execucoes: false,
            exclusoes: Default::default(),
            aviso_exportacao: None,
            exportacao_lote: false,
            erro: None,
            recentes: inicio::Recentes::carregar(),
            noticias: EstadoNoticias::Carregando,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            atualizacao: atualizacao::Estado::default(),
            novidades: novidades::Novidades::carregar(),
            artigo: None,
            dialogo: Default::default(),
            importacao: Default::default(),
            menu_biblioteca: None,
            versao_biblioteca: None,
            analise_biblioteca: None,
            preferencias_biblioteca: biblioteca::Preferencias::carregar(),
            menu_instancia: false,
            edicao_instancia: None,
            modpacks_instalados: HashMap::new(),
            consulta_modpacks: 0,
            social: false,
            detalhe: None,
            configuracoes_instancias: HashMap::new(),
            fechar_depois_ajustes: false,
            relato: None,
            videos_descricao: HashMap::new(),
            diagnostico_interface: [format!(
                "{} info: Interface do launcher iniciada.",
                chrono::Utc::now().to_rfc3339()
            )]
            .into(),
            buscas_instancias: HashMap::new(),
            nome_grupo_biblioteca,
            filtro_biblioteca,
            biblioteca_fixa: Rc::default(),
            explorar: explorar::Explorar::novo(janela, cx),
            projeto: projeto::TelaProjeto::nova(janela, cx),
            projetos: projetos::TelaProjetos::nova(janela, cx),
            editor_icone: None,
            criacoes: Vec::new(),
            criacao: None,
        };
        tela.assinar_social_tempo_real(eventos_sociais, cx);
        tela.assinar_eventos(cx);
        tela.inicializar(cx);
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        tela.consultar_atualizacao(cx);
        tela
    }

    fn assinar_eventos(&self, cx: &mut Context<Self>) {
        let mut eventos = self.eventos.assinar();
        cx.spawn(async move |tela, cx| loop {
            match eventos.recv().await {
                Ok(("dome:diagnostico-crash", dados)) => {
                    let Ok(()) = tela.update(cx, |tela, cx| {
                        let id = dados["instanceId"].as_str();
                        let estado = dados["estado"].as_str();
                        if let (Some(id), Some(estado)) = (id, estado) {
                            tela.execucoes.insert(id.to_owned(), estado == "emExecucao");
                            tela.atualizar_atividade_social(cx);
                            if estado != "emExecucao"
                                && tela.servidores_em_execucao.remove(id).is_some()
                            {
                                tela.atualizar_presenca_discord();
                            }
                            if estado == "crash" {
                                tela.erro = dados["resumo"].as_str().map(str::to_owned);
                            }
                            cx.notify();
                        }
                    }) else {
                        break;
                    };
                }
                Ok((
                    crate::aplicacao::importacao_exportacao::EVENTO_PROGRESSO_IMPORTACAO_INSTANCIA,
                    dados,
                )) => {
                    if tela
                        .update(cx, |t, cx| t.progresso_importacao(dados, cx))
                        .is_err()
                    {
                        break;
                    }
                }
                Ok((
                    crate::aplicacao::instancias_basicas::EVENTO_PROGRESSO_EXCLUSAO_INSTANCIA,
                    dados,
                )) => {
                    if let Ok(p) = serde_json::from_value(dados) {
                        if tela
                            .update(cx, |t, cx| {
                                if t.exclusoes.atualizar(p) {
                                    cx.notify()
                                }
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                }
                Ok(("social-transferencia-bytes", dados)) => {
                    if let Ok(progresso) =
                        serde_json::from_value::<social::transferencias::Progresso>(dados)
                    {
                        if tela
                            .update(cx, |tela, cx| tela.progresso_transferencia(progresso, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                }
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        })
        .detach();
    }

    fn inicializar(&mut self, cx: &mut Context<Self>) {
        let tarefa = self.runtime.spawn_blocking(|| {
            let estado = LauncherState::new();
            let conta = auth::check_auth_status(&estado).map(|conta| conta.name);
            let configuracoes = configuracoes_java::carregar_configuracoes_locais();
            let instancias = estado.ler_biblioteca();
            let onboarding = login::exibir_onboarding(
                conta.is_some()
                    || !estado.list_accounts().is_empty()
                    || instancias
                        .as_ref()
                        .is_ok_and(|(lista, pastas)| !lista.is_empty() || !pastas.is_empty()),
            );
            (estado, conta, configuracoes, instancias, onboarding)
        });

        cx.spawn(async move |tela, cx| match tarefa.await {
            Ok((estado, conta, configuracoes, instancias, onboarding)) => {
                let _ = tela.update(cx, |tela, cx| {
                    tela.estado = Some(estado.clone());
                    tela.conta = conta;
                    tela.onboarding = onboarding;
                    tela.atualizar_skins(false, cx);
                    tela.carregar_sessao_social(cx);
                    tela.carregar_favoritos(cx);
                    match configuracoes {
                        Ok(configuracoes) => tela.iniciar_configuracoes(configuracoes, cx),
                        Err(erro) => tela.erro = Some(erro),
                    }
                    match instancias {
                        Ok(instancias) => tela.definir_instancias(instancias, cx),
                        Err(erro) => tela.erro = Some(erro),
                    }
                    tela.verificar_jogos(cx);
                    tela.acompanhar_recentes(cx);
                    tela.atualizar_presenca_discord();
                    tela.carregar_noticias(cx);
                    #[cfg(all(target_os = "linux", target_env = "gnu"))]
                    tela.runtime.spawn(async {
                        // Aguarde a expiração das conexões de imagens (6 s) e das
                        // tarefas de abertura antes de devolver as páginas ociosas.
                        tokio::time::sleep(Duration::from_secs(22)).await;
                        let _ = tokio::task::spawn_blocking(memoria_linux::concluir_abertura).await;
                    });
                    cx.notify();
                });
                let _ = tela.update(cx, |_, cx| {
                    cx.spawn(async move |tela: gpui::WeakEntity<Launcher>, cx| loop {
                        cx.background_executor()
                            .timer(Duration::from_secs(60))
                            .await;
                        if tela
                            .update(cx, |tela, cx| tela.sincronizar_favoritos(cx))
                            .is_err()
                        {
                            break;
                        }
                    })
                    .detach();
                });
                let tarefa = tela.update(cx, |tela, _| {
                    tela.runtime.spawn(async move {
                        instancias_basicas::concluir_migracoes_iniciais(&estado).await
                    })
                });
                if let Ok(tarefa) = tarefa {
                    let erro = tarefa
                        .await
                        .map_err(|erro| erro.to_string())
                        .and_then(|resultado| resultado);
                    let _ = tela.update(cx, |tela, cx| {
                        if let Err(erro) = erro {
                            tela.erro = Some(erro);
                        }
                        tela.recarregar_instancias(cx);
                        cx.notify();
                    });
                }
            }
            Err(erro) => {
                let _ = tela.update(cx, |tela, cx| {
                    tela.erro = Some(erro.to_string());
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn definir_instancias(
        &mut self,
        (instancias, pendentes): (Vec<Instance>, Vec<String>),
        cx: &mut Context<Self>,
    ) {
        self.pastas_pendentes = pendentes;
        if let Some(ids) = &mut self.preferencias_biblioteca.selecao {
            let presentes: HashSet<_> = instancias.iter().map(|i| &i.id).collect();
            ids.retain(|id| presentes.contains(id));
        }
        if self
            .selecionada
            .as_ref()
            .is_some_and(|id| !instancias.iter().any(|i| &i.id == id))
        {
            self.selecionada = None;
        }
        self.instancias = instancias;
        self.carregar_recentes(cx);
        self.carregar_modpacks_instalados(cx);
        self.atualizar_atividade_social(cx);
        let fontes: HashSet<_> = self
            .instancias
            .iter()
            .filter_map(|instancia| instancia.icon.as_deref())
            .filter(|fonte| fonte.starts_with("https://") || fonte.starts_with("data:image/"))
            .collect();
        self.icones
            .retain(|fonte, _| fontes.contains(fonte.as_str()));
        let pendentes: Vec<_> = fontes
            .into_iter()
            .filter(|fonte| !self.icones.contains_key(*fonte))
            .map(str::to_owned)
            .collect();
        if pendentes.is_empty() {
            return;
        }

        let tarefa = self.runtime.spawn(async move {
            use futures::StreamExt;
            let (enviar, receber) = tokio::sync::mpsc::unbounded_channel();
            let consultas = futures::stream::iter(pendentes).for_each_concurrent(4, move |fonte| {
                let enviar = enviar.clone();
                async move {
                    if let Some(imagem) = assets::imagem_instancia(&fonte).await {
                        let _ = enviar.send((fonte, imagem));
                    }
                }
            });
            tokio::spawn(consultas);
            receber
        });
        cx.spawn(async move |tela, cx| {
            let Ok(mut imagens) = tarefa.await else {
                return;
            };
            while let Some((fonte, imagem)) = imagens.recv().await {
                let _ = tela.update(cx, |tela, cx| {
                    if tela
                        .instancias
                        .iter()
                        .any(|instancia| instancia.icon.as_deref() == Some(fonte.as_str()))
                    {
                        tela.icones.insert(fonte, imagem);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn recarregar_instancias(&mut self, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let tarefa = self
            .runtime
            .spawn(async move { instancias_basicas::get_instances(&estado).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                match resultado {
                    Ok(instancias) => tela.definir_instancias(instancias, cx),
                    Err(erro) => tela.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn verificar_jogos(&self, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let runtime = self.runtime.clone();
        cx.spawn(async move |tela, cx| loop {
            cx.background_executor()
                .timer(Duration::from_secs(15))
                .await;
            if tela
                .update(cx, |tela, cx| {
                    if tela.pagina == Pagina::Inicio && tela.execucoes.values().any(|ativa| *ativa)
                    {
                        cx.notify();
                    }
                })
                .is_err()
            {
                break;
            }
        })
        .detach();
        let mut ultima_consulta = None::<std::time::Instant>;
        cx.spawn(async move |tela, cx| loop {
            if ultima_consulta.is_some() {
                cx.background_executor().timer(Duration::from_secs(4)).await;
            }
            let Ok(ids) = tela.update(cx, |tela, _| {
                // Mantenha a verificação rápida durante o jogo, sem varrer
                // todos os processos a cada quatro segundos em repouso.
                if !tela.execucoes.values().any(|ativa| *ativa)
                    && ultima_consulta.is_some_and(|t| t.elapsed() < Duration::from_secs(20))
                {
                    return None;
                }
                Some(
                    tela.instancias
                        .iter()
                        .map(|instancia| instancia.id.clone())
                        .collect(),
                )
            }) else {
                break;
            };
            let Some(ids) = ids else { continue };
            ultima_consulta = Some(std::time::Instant::now());
            let estado = estado.clone();
            if let Ok(Ok(execucoes)) = runtime
                .spawn(async move { instancia_sistema::get_running_instances(ids, &estado).await })
                .await
            {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.execucoes != execucoes {
                        tela.servidores_em_execucao
                            .retain(|id, _| execucoes.get(id) != Some(&false));
                        tela.execucoes = execucoes;
                        tela.atualizar_presenca_discord();
                        tela.atualizar_atividade_social(cx);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn escutar_ativacoes(
        &mut self,
        primaria: encaminhamento::InstanciaPrimaria,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (enviar, mut receber) = tokio::sync::mpsc::channel(16);
        self.runtime.spawn(async move {
            let mut intervalo = tokio::time::interval(std::time::Duration::from_millis(250));
            loop {
                tokio::select! {
                    _ = enviar.closed() => break,
                    _ = intervalo.tick() => {
                        match primaria.receber() {
                            Ok(pedidos) => {
                                for pedido in pedidos {
                                    if enviar.send(pedido).await.is_err() {
                                        return;
                                    }
                                }
                            }
                            Err(erro) => {
                                eprintln!("Dome Launcher: não foi possível ler ativações: {erro}");
                                intervalo.reset_after(std::time::Duration::from_secs(5));
                            }
                        }
                    }
                }
            }
        });
        cx.spawn_in(janela, async move |tela, cx| {
            while let Some(convite) = receber.recv().await {
                if cx
                    .update(|janela, app| {
                        janela.activate_window();
                        if let Some(convite) = convite {
                            let _ = tela.update(app, |tela, cx| {
                                if let Some(id) = encaminhamento::pedido_site(&convite) {
                                    tela.pedido_site.get_or_insert_with(|| id.to_owned());
                                    cx.notify();
                                } else {
                                    tela.receber_link_compartilhamento(convite, janela, cx);
                                }
                            });
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn navegar(&mut self, pagina: Pagina, cx: &mut Context<Self>) {
        if self.pagina != pagina {
            let anterior = std::mem::replace(&mut self.pagina, pagina);
            if self.anteriores.len() >= 100 {
                self.anteriores.remove(0);
            }
            self.anteriores.push(anterior);
            self.proximas.clear();
            self.menu_instancia = false;
            self.atualizar_pagina(cx);
            cx.notify();
        }
    }

    fn atualizar_pagina(&mut self, cx: &mut Context<Self>) {
        // Voltar rapidamente deve reutilizar os ícones e preservar a rolagem.
        // Substituir a tarefa cancela o temporizador da navegação anterior.
        self.limpeza_paginas = Some(cx.spawn(async move |tela, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(12))
                .await;
            let _ = tela.update(cx, |tela, cx| {
                tela.liberar_catalogo_oculto(cx);
                tela.liberar_buscas_ocultas(cx);
                tela.liberar_skins_ocultas(cx);
                #[cfg(all(target_os = "linux", target_env = "gnu"))]
                if tela.pagina == Pagina::Inicio
                    && !tela.projetos.ocupado
                    && !tela.criando_instancia()
                    && !tela.importacao.em_curso()
                    && !tela.social_dome.transferindo()
                    && !tela.execucoes.values().any(|ativa| *ativa)
                {
                    tela.runtime.spawn_blocking(memoria_linux::apos_navegacao);
                } else {
                    tela.runtime
                        .spawn_blocking(memoria_linux::devolver_blocos_livres);
                }
            });
        }));
        if let Pagina::BuscaInstancia(id) = &self.pagina {
            self.carregar_icones_busca(id.clone(), cx);
        }
        self.menu_biblioteca = None;
        self.carregar_recentes(cx);
        self.videos_descricao.clear();
        self.biblioteca_fixa.set(false);
        self.atualizou_pagina_configuracoes(cx);
        self.atualizar_presenca_discord();
        if self.pagina == Pagina::Skins {
            self.atualizar_skins(false, cx);
        } else {
            self.fechar_skin(cx);
        }
        self.carregar_perfil(cx);
        self.atualizar_projeto(cx);
        self.atualizar_pagina_projetos(cx);
        if self.pagina == Pagina::Favoritos {
            self.sincronizar_favoritos(cx);
        }
        self.atualizar_detalhe(cx);
        self.atualizar_busca_explorar(cx);
    }

    fn voltar(&mut self, _: &Voltar, _: &mut Window, cx: &mut Context<Self>) {
        if self.novidades.is_some() {
            return;
        }
        if let Some(pagina) = self.anteriores.pop() {
            self.proximas
                .push(std::mem::replace(&mut self.pagina, pagina));
            self.atualizar_pagina(cx);
            cx.notify();
        }
    }

    fn avancar(&mut self, _: &Avancar, _: &mut Window, cx: &mut Context<Self>) {
        if self.novidades.is_some() {
            return;
        }
        if let Some(pagina) = self.proximas.pop() {
            self.anteriores
                .push(std::mem::replace(&mut self.pagina, pagina));
            self.atualizar_pagina(cx);
            cx.notify();
        }
    }

    fn fechar_modal(&mut self, _: &FecharModal, janela: &mut Window, cx: &mut Context<Self>) {
        if self.fechar_novidades(cx) {
            return;
        }
        if self.pagina == Pagina::Explorar && self.fechar_filtro_explorar(cx) {
            return;
        }
        if self.dispensar_exportacao(cx) {
            return;
        }
        if std::mem::take(&mut self.preferencias_biblioteca.mover_aberto) {
            cx.notify();
            return;
        }
        if self.troca.take().is_some() || std::mem::take(&mut self.lista_execucoes) {
            cx.notify();
            return;
        }
        if self.fechar_importacao(cx) {
            return;
        }
        if self.recentes.menu.take().is_some()
            || self.menu_biblioteca.take().is_some()
            || self
                .preferencias_biblioteca
                .confirmar_exclusao
                .take()
                .is_some()
        {
            cx.notify();
            return;
        }
        if self.versao_biblioteca.is_some() {
            self.fechar_versao_biblioteca(cx);
            return;
        }
        if self.analise_biblioteca.is_some() {
            self.fechar_analise_biblioteca(cx);
            return;
        }

        if self.relato.is_some() {
            self.fechar_relato(janela, cx);
            return;
        }
        if self.login.modal_aberto() {
            self.foco.focus(janela);
            self.fechar_login(cx);
            return;
        }
        if self.fechar_servidor_instancia(janela, cx) || self.fechar_modal_servidor(janela, cx) {
            return;
        }
        self.foco.focus(janela);
        if self.cancelar_exclusao_mundo(cx)
            || self.fechar_editor_icone(cx)
            || self.cancelar_edicao_instancia(cx)
            || self.fechar_lista_criacao(janela, cx)
            || self.fechar_janela_projetos(cx)
            || self.fechar_skin(cx)
            || self.fechar_confirmacao_modpack(cx)
            || self.fechar_revisao_busca(cx)
            || self.fechar_troca_conteudo(cx)
            || self.fechar_revisao_transferencia(cx)
            || self.fechar_compartilhamentos(cx)
            || self.fechar_edicao_perfil(cx)
            || self.fechar_menu_social(cx)
            || self.fechar_conversa(cx)
        {
            return;
        }
        if self.artigo.is_some() || self.criacao.is_some() {
            self.fechar_dialogo();
        } else if !self.menu_instancia {
            self.social = false;
        }
        self.menu_instancia = false;
        cx.notify();
    }

    fn mostrar_erro(&mut self, mensagem: impl Into<String>, cx: &mut Context<Self>) {
        let mensagem = mensagem.into();
        self.registrar_diagnostico(&mensagem);
        self.erro = Some(mensagem);
        cx.notify();
    }

    fn jogar(&mut self, id: String, cx: &mut Context<Self>) {
        self.executar_jogo(id, None, cx);
    }

    fn executar_jogo(&mut self, id: String, endereco: Option<String>, cx: &mut Context<Self>) {
        self.operar_jogo(id, endereco, None, cx);
    }

    fn operar_jogo(
        &mut self,
        id: String,
        endereco: Option<String>,
        iniciar_depois: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        if self.operacao.is_some() {
            return;
        }
        let rodando = self.execucoes.get(&id).copied().unwrap_or(false);
        if rodando && endereco.is_some() {
            self.mostrar_erro(
                "Feche a instância que está em execução antes de entrar neste servidor.",
                cx,
            );
            return;
        }
        if !rodando && self.exclusoes.reservada(&id) {
            self.mostrar_erro("Esta instância está na fila de exclusão.", cx);
            return;
        }
        if !rodando && self.conta.is_none() {
            self.abrir_login(cx);
            return;
        }
        if !rodando && self.ajustes_impedem_jogo(&id, endereco.clone(), cx) {
            return;
        }
        if !rodando && self.configuracoes_pendentes() {
            self.jogar_depois_das_configuracoes(id, endereco, cx);
            return;
        }
        if !rodando {
            self.selecionada = Some(id.clone());
        }
        self.operacao = Some(id.clone());
        let eventos = self.eventos.clone();
        let id_operacao = id.clone();
        let servidor_iniciado = endereco.clone();
        let tarefa = if rodando {
            self.runtime.spawn_blocking(move || {
                instancia_sistema::kill_instance(id_operacao, &estado, eventos.diagnosticos())
            })
        } else {
            self.runtime.spawn(async move {
                match endereco {
                    Some(endereco) => {
                        lancamento_jogo::launch_instance_to_server(
                            &estado,
                            eventos,
                            id_operacao,
                            endereco,
                        )
                        .await
                    }
                    None => lancamento_jogo::launch_instance(&estado, eventos, id_operacao).await,
                }
            })
        };
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                match resultado {
                    Ok(()) => {
                        if let Some(endereco) = servidor_iniciado {
                            tela.servidores_em_execucao.insert(id.clone(), endereco);
                        } else {
                            tela.servidores_em_execucao.remove(&id);
                        }
                        tela.execucoes.insert(id, !rodando);
                        if !rodando && tela.fechar_apos_iniciar(cx) {
                            cx.defer(|app| app.quit());
                            return;
                        }
                        tela.atualizar_presenca_discord();
                        tela.atualizar_atividade_social(cx);
                        tela.recarregar_instancias(cx);
                        if let Some(proxima) = iniciar_depois {
                            tela.iniciar_se_parada(proxima, cx);
                        }
                    }
                    Err(erro) => tela.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn fechar_apos_iniciar(&mut self, cx: &mut Context<Self>) -> bool {
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if self.atualizacao.instalando() {
            return false;
        }
        self.configuracoes
            .as_ref()
            .is_some_and(|c| c.close_on_launch)
            && !self.criando_instancia()
            && !self.exclusoes.em_curso()
            && !self.importacao.em_curso()
            && !self.exportacao_lote
            && !self.projetos.ocupado
            && self.skins.operacao.is_none()
            && !self.social_dome.transferindo()
            && !self.social_dome.operacao_social_em_andamento()
            && !self.login_em_andamento()
            && self.pode_fechar_ajustes_instancias(cx)
            && self.pode_fechar_configuracoes(cx)
    }

    fn barra_lateral(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let links = [
            (Pagina::Inicio, "casa"),
            (Pagina::Explorar, "pesquisar"),
            (Pagina::Favoritos, "coracao"),
            (Pagina::Skins, "avatar"),
            (Pagina::Projetos, "biblioteca"),
        ];
        let ativo = links.iter().position(|(pagina, _)| pagina == &self.pagina);
        div()
            .w(px(81.))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .h(px(50.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .id("voltar")
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(if self.anteriores.is_empty() {
                                rgba(0xffffff26)
                            } else {
                                rgba(0xffffff8c)
                            })
                            .child(icone("setaEsquerda", 15.))
                            .on_click(
                                cx.listener(|tela, _, janela, cx| tela.voltar(&Voltar, janela, cx)),
                            ),
                    )
                    .child(
                        div()
                            .id("avancar")
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(if self.proximas.is_empty() {
                                rgba(0xffffff26)
                            } else {
                                rgba(0xffffff8c)
                            })
                            .child(icone("setaDireita", 15.))
                            .on_click(cx.listener(|tela, _, janela, cx| {
                                tela.avancar(&Avancar, janela, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .relative()
                    .pt(px(19.))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(
                        links
                            .into_iter()
                            .map(|(pagina, icone)| self.link_lateral(pagina, icone, cx)),
                    )
                    .children(ativo.map(|indice| {
                        animacoes::reposicionar(
                            "indicador-menu-ativo",
                            div()
                                .absolute()
                                .top(px(20. + indice as f32 * 52.))
                                .left(px(-1.))
                                .w(px(3.))
                                .h(px(42.))
                                .bg(self.acento().claro()),
                        )
                        .com_mola()
                    })),
            )
            .child(
                div()
                    .w_full()
                    .border_t_1()
                    .border_color(rgba(0xffffff1a))
                    .pt(px(13.))
                    .pb_3()
                    .gap_2()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        botao("Reportar problema", "alerta", false, self.acento()).on_click(
                            cx.listener(|tela, _, janela, cx| tela.abrir_relato(janela, cx)),
                        ),
                    )
                    .child(self.link_lateral(Pagina::Configuracoes, "configuracoes", cx))
                    .child(self.botao_conta(cx)),
            )
    }

    fn link_lateral(
        &self,
        pagina: Pagina,
        imagem: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        botao(
            pagina.titulo(),
            imagem,
            self.pagina == pagina,
            self.acento(),
        )
        .on_click(cx.listener(move |tela, _, _, cx| tela.navegar(pagina.clone(), cx)))
    }
}

impl Render for Launcher {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let gpui::Size {
            width: largura,
            height: altura,
        } = janela.viewport_size();
        self.focar_compartilhamentos(janela);
        let pequeno = largura < px(1280.);
        let abertura = animacoes::abertura_social(self.social, janela, cx);
        let largura_social = px(if pequeno {
            340. * abertura
        } else {
            72. + 268. * abertura
        });
        let chat_visivel = !pequeno || self.social;
        self.social_dome
            .registrar_visibilidade(self.social, chat_visivel);
        let nivel_dialogo =
            if self.artigo.is_some() || self.criacao.is_some() || self.dialogo.saida.is_some() {
                self.dialogo.quadro(janela)
            } else {
                1.
            };
        let alvo_barra = match &self.pagina {
            Pagina::Instancia(id) | Pagina::BuscaInstancia(id) => Some(id.as_str()),
            Pagina::Projetos | Pagina::Configuracoes => None,
            _ => self.selecionada.as_deref(),
        };
        self.barra_jogo.atualizar(alvo_barra, janela);
        let configurando = self.pagina == Pagina::Configuracoes;
        if configurando {
            self.preparar_tela_configuracoes(janela, cx);
        }
        if matches!(self.pagina, Pagina::Instancia(_)) {
            self.preparar_filtro_instancia(janela, cx);
        }
        let conteudo = match &self.pagina {
            Pagina::Inicio => self.inicio(largura, altura, cx).into_any_element(),
            Pagina::Explorar => animacoes::aba(
                self.explorar.tipo,
                div().child(self.render_explorar(largura, janela, cx)),
            )
            .into_any_element(),
            Pagina::Projeto(_) | Pagina::VersaoModpack(_) => {
                self.render_projeto(janela, cx).into_any_element()
            }
            Pagina::Instancia(id) | Pagina::BuscaInstancia(id) => {
                self.detalhe_instancia(id, janela, cx).into_any_element()
            }
            Pagina::Configuracoes => self.render_configuracoes(largura, cx).into_any_element(),
            Pagina::Perfil(_) => self.render_perfil(largura, cx).into_any_element(),
            Pagina::Favoritos => self.render_favoritos(largura, cx).into_any_element(),
            Pagina::Skins => self
                .render_skins(largura, janela.viewport_size().height, cx)
                .into_any_element(),
            Pagina::Projetos => self.render_projetos(largura, janela, cx).into_any_element(),
        };
        let gerenciador = matches!(
            self.pagina,
            Pagina::Instancia(_) | Pagina::BuscaInstancia(_)
        );
        let corpo = if configurando {
            div()
                .size_full()
                .px_6()
                .py_6()
                .child(conteudo)
                .into_any_element()
        } else {
            let mut area = rolagem::suave(
                match &self.pagina {
                    Pagina::BuscaInstancia(id) => gpui::ElementId::from(gpui::SharedString::from(
                        format!("buscar-conteudo-{id}"),
                    )),
                    Pagina::Explorar if self.explorar.tem_catalogo_projetos() => {
                        "catalogo-explorar".into()
                    }
                    _ => self.pagina.titulo().into(),
                },
                div()
                    .size_full()
                    .when(
                        !gerenciador && !matches!(self.pagina, Pagina::Perfil(_)),
                        |area| area.px_6().pt(FOLGA_CONTEUDO),
                    )
                    .pb(if self.pagina == Pagina::Inicio {
                        self.espaco_inferior_inicio()
                    } else if gerenciador {
                        ESPACO_BARRA_JOGO
                    } else {
                        px(96.)
                    })
                    .child(conteudo),
            );
            if matches!(self.pagina, Pagina::Perfil(_)) {
                area = area
                    .preservar_posicao(self.perfil_tela.rolagem.clone())
                    .rolar_ate(self.perfil_tela.destino.take());
            }
            if self.pagina == Pagina::Inicio && self.preferencias_biblioteca.criacao > 0 {
                area = area.acompanhar_fim(self.preferencias_biblioteca.criacao);
            }
            if self.pagina == Pagina::Explorar && self.explorar.tem_catalogo_projetos() {
                let tela = cx.entity().downgrade();
                area = area
                    .preservar_posicao(self.explorar.posicao.clone())
                    .ao_aproximar_do_fim(move |app| {
                        let _ = tela.update(app, |tela, cx| tela.carregar_mais_projetos(cx));
                    });
            }
            area.into_any_element()
        };
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        let banner_atualizacao = self.banner_atualizacao(cx);
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let banner_atualizacao: Option<gpui::Div> = None;
        div()
            .id("launcher")
            .key_context("Launcher")
            .track_focus(&self.foco)
            .on_key_down(cx.listener(|t, e: &gpui::KeyDownEvent, _, cx| {
                if t.novidades.is_some() {
                    return;
                }
                if t.aviso_exportacao.is_some() && e.keystroke.key == "enter" && !e.is_held {
                    t.dispensar_exportacao(cx);
                    cx.stop_propagation();
                    return;
                }
                if t.troca.is_some() && e.keystroke.key == "enter" && !e.is_held {
                    cx.stop_propagation();
                    t.confirmar_troca(true, cx);
                }
            }))
            .on_action(cx.listener(Self::voltar))
            .on_action(cx.listener(Self::avancar))
            .on_action(cx.listener(Self::fechar_modal))
            .size_full()
            .flex()
            .relative()
            .bg(rgb(0x101010))
            .font_family("Sora")
            .text_color(rgb(0xffffff))
            .text_size(px(14.))
            .child(self.barra_lateral(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .relative()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(ALTURA_TOPO)
                            .flex_shrink_0()
                            .px_6()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_4()
                                    .child(
                                        div()
                                            .text_size(px(20.))
                                            .line_height(px(24.))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child(self.pagina.titulo()),
                                    )
                                    .when(self.pagina == Pagina::Skins, |titulo| {
                                        titulo.child(
                                            div()
                                                .border_1()
                                                .border_color(self.acento().fundo(64))
                                                .bg(self.acento().fundo(20))
                                                .px_2()
                                                .py_0p5()
                                                .text_size(px(9.))
                                                .font_weight(gpui::FontWeight::BLACK)
                                                .text_color(self.acento().texto())
                                                .child("BETA"),
                                        )
                                    }),
                            )
                            .when(pequeno && !self.social, |barra| {
                                let total = self.social_dome.total_nao_lidas();
                                barra.child(
                                    componentes::acao("social", "Social", "pessoas")
                                        .children(
                                            (total > 0).then(|| social::contagem_nao_lidas(total)),
                                        )
                                        .on_click(cx.listener(|tela, _, _, cx| {
                                            tela.social = true;
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .ml(px(10.))
                            .flex_1()
                            .min_h_0()
                            .bg(rgb(if gerenciador { 0x0d0d0e } else { 0x171717 }))
                            .rounded_tl(px(41.))
                            .relative()
                            .overflow_hidden()
                            .child(animacoes::pagina(&self.pagina, corpo))
                            .children(self.abas_perfil_fixas(largura, cx))
                            .children(self.fila_busca_instancia(cx))
                            .when(
                                self.pagina == Pagina::Inicio && self.biblioteca_fixa.get(),
                                |area| area.child(self.cabecalho_biblioteca_fixo()),
                            ),
                    )
                    .children(self.barra_instancia(altura, cx))
                    .when(self.pagina == Pagina::Inicio, |area| {
                        area.children(
                            self.barra_selecao(cx)
                                .map(|el| animacoes::camada("entrada-barra_selecao", el, 0., 12.)),
                        )
                    })
                    .children(
                        self.andamento_exclusoes(altura, cx).map(|el| {
                            animacoes::camada("entrada-andamento_exclusoes", el, 20., 0.)
                        }),
                    )
                    .children(
                        self.andamento_criacoes(altura, cx)
                            .map(|el| animacoes::camada("entrada-andamento_criacoes", el, 0., 12.)),
                    )
                    .children(banner_atualizacao),
            )
            // Durante o deslizamento, sobreponha o painel sem recalcular a largura
            // de todos os cartões a cada quadro.
            .when(!pequeno, |janela| {
                janela.child(
                    div()
                        .flex_shrink_0()
                        .w(px(if abertura == 1. { 340. } else { 72. })),
                )
            })
            .when(!pequeno || self.social || abertura > 0., |janela| {
                janela.child(self.painel_social(pequeno, largura_social, cx))
            })
            .when(chat_visivel, |janela| {
                janela.children(
                    self.chat_social(if pequeno { px(0.) } else { largura_social }, altura, cx)
                        .map(|el| {
                            animacoes::camada_com_duracao("entrada-chat_social", el, 24., 0., 160)
                        }),
                )
            })
            .children(
                self.render_menu_biblioteca(janela.viewport_size(), cx)
                    .map(|el| {
                        animacoes::camada_com_duracao("entrada-menu-biblioteca", el, 0., -3., 100)
                    }),
            )
            .children(
                self.modal_versao_biblioteca(cx)
                    .map(|el| animacoes::camada("entrada-modal_versao_biblioteca", el, 0., 0.)),
            )
            .children(
                self.modal_analise_biblioteca(cx)
                    .map(|el| animacoes::camada("entrada-modal_analise_biblioteca", el, 0., 0.)),
            )
            .children(
                self.modal_importacao(altura, cx)
                    .map(|el| animacoes::camada("entrada-modal_importacao", el, 0., 0.)),
            )
            .children(
                self.modal_exclusao_biblioteca(cx)
                    .map(|el| animacoes::camada("entrada-modal_exclusao_biblioteca", el, 0., 0.)),
            )
            .children(self.erro.clone().map(|erro| {
                painel()
                    .absolute()
                    .bottom(px(108.))
                    .left(px(115.))
                    .right_6()
                    .bg(rgb(0x151516))
                    .p_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(div().text_sm().child(erro))
                    .child(
                        componentes::acao("dispensar-erro", "Fechar", "fechar").on_click(
                            cx.listener(|tela, _, _, cx| {
                                tela.erro = None;
                                cx.notify();
                            }),
                        ),
                    )
            }))
            .children(
                self.artigo
                    .as_ref()
                    .map(|a| self.modal_artigo(a, nivel_dialogo, janela, cx)),
            )
            .children(
                self.criacao
                    .as_ref()
                    .map(|c| self.modal_criar_instancia(c, nivel_dialogo, cx)),
            )
            .children(self.dialogo.saida.as_ref().map(|saida| {
                let conteudo = match saida {
                    animacoes::Fechando::Noticia(a) => self
                        .modal_artigo(a, nivel_dialogo, janela, cx)
                        .into_any_element(),
                    animacoes::Fechando::Criar(c) => self
                        .modal_criar_instancia(c, nivel_dialogo, cx)
                        .into_any_element(),
                };
                div()
                    .absolute()
                    .inset_0()
                    .child(conteudo)
                    .child(div().absolute().inset_0().occlude())
            }))
            .when(
                self.pagina == Pagina::Skins && self.tem_sobreposicao_skin(),
                |app| app.child(self.sobreposicoes_skins(janela.viewport_size(), cx)),
            )
            .child(self.sobreposicoes_projetos(janela, cx))
            .children(
                self.modal_servidor_instancia(cx)
                    .map(|el| animacoes::camada("entrada-modal_servidor_instancia", el, 0., 0.)),
            )
            .children(
                self.modal_exclusao_mundo(cx)
                    .map(|el| animacoes::camada("entrada-modal_exclusao_mundo", el, 0., 0.)),
            )
            .children(
                self.modal_edicao_instancia(cx)
                    .map(|el| animacoes::camada("entrada-modal_edicao_instancia", el, 0., 0.)),
            )
            .children(
                self.modal_icone(janela, cx)
                    .map(|el| animacoes::camada("entrada-modal_icone", el, 0., 0.)),
            )
            .children(
                self.modal_troca_conteudo(janela, cx)
                    .map(|el| animacoes::camada("entrada-modal_troca_conteudo", el, 0., 0.)),
            )
            .children(
                self.modal_revisao_busca(janela.viewport_size(), cx)
                    .map(|el| animacoes::camada("entrada-modal_revisao_busca", el, 0., 0.)),
            )
            .children(
                self.modal_relato(janela.viewport_size(), cx)
                    .map(|el| animacoes::camada("entrada-modal_relato", el, 0., 0.)),
            )
            .children(
                self.modal_confirmacao_modpack(janela.viewport_size(), cx)
                    .map(|el| animacoes::camada("entrada-modal_confirmacao_modpack", el, 0., 0.)),
            )
            .children(self.progresso_modpack_servidor(px(24.) + largura_social))
            .children(self.progresso_social_global(px(24.) + largura_social))
            .children(
                self.modal_servidor_catalogo(cx)
                    .map(|el| animacoes::camada("entrada-modal_servidor_catalogo", el, 0., 0.)),
            )
            .children(
                self.modal_compartilhamentos(janela.viewport_size(), cx)
                    .map(|el| animacoes::camada("entrada-modal_compartilhamentos", el, 0., 0.)),
            )
            .children(
                self.revisao_transferencia(altura, cx)
                    .map(|el| animacoes::camada("entrada-revisao_transferencia", el, 0., 0.)),
            )
            .when(self.onboarding, |app| {
                app.child(animacoes::camada(
                    "entrada-onboarding",
                    self.painel_onboarding(cx),
                    0.,
                    18.,
                ))
            })
            .children(
                self.modal_troca(cx)
                    .map(|el| animacoes::camada("entrada-modal_troca", el, 0., 0.)),
            )
            .when(self.login.modal_aberto(), |app| {
                app.child(animacoes::camada(
                    "entrada-login",
                    self.modal_login(cx),
                    0.,
                    0.,
                ))
            })
            .children(
                self.aviso_exportado(cx)
                    .map(|el| animacoes::camada("entrada-aviso_exportado", el, 0., 8.)),
            )
            .children(
                self.modal_novidades(janela, cx)
                    .map(|el| animacoes::camada("entrada-novidades", el, 0., 22.)),
            )
            .children(self.modal_site(cx))
    }
}

fn botao_social(rotulo: &'static str, imagem: &'static str) -> gpui::Stateful<gpui::Div> {
    botao(rotulo, imagem, false, cores::Acento::de_hex("#10B981")).size(px(40.))
}
