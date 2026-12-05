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
use tokio::runtime::{Handle, Runtime};

use crate::{
    aplicacao::{instancias_basicas, lancamento_jogo},
    auth,
    comandos::{configuracoes_java, instancia_sistema},
    launcher::{Instance, LauncherState},
    servicos::EventosLauncher,
};

mod assets;
mod biblioteca;
mod componentes;
mod configuracoes;
mod criar_instancia;
mod explorar;
mod favoritos;
mod inicio;
mod instancia;
mod login;
mod perfil;
mod projeto;
mod projetos;
mod rolagem;
mod skins;
mod social;

use componentes::{botao, icone, painel, texto_minecraft};
use inicio::{Artigo, EstadoNoticias};

gpui::actions!(dome, [Voltar, Avancar, FecharModal]);

const ALTURA_TOPO: gpui::Pixels = px(68.);
const FOLGA_CONTEUDO: gpui::Pixels = px(24.);
const ESPACO_BARRA_JOGO: gpui::Pixels = px(96.);

pub(crate) fn executar() -> anyhow::Result<()> {
    let runtime = Runtime::new()?;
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
            let tela = app.new(|cx| Launcher::novo(executor, janela, cx));
            tela.read(app).foco.focus(janela);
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
    Perfil(Option<String>),
    Configuracoes,
    Instancia(String),
}

impl Pagina {
    fn titulo(&self) -> &'static str {
        match self {
            Self::Inicio => "Início",
            Self::Explorar => "Explorar",
            Self::Projeto(_) => "Projeto",
            Self::Favoritos => "Favoritos",
            Self::Skins => "Skins",
            Self::Projetos => "Projetos",
            Self::Perfil(_) => "Perfil",
            Self::Configuracoes => "Configurações",
            Self::Instancia(_) => "Instância",
        }
    }
}

struct Launcher {
    runtime: Handle,
    eventos: EventosLauncher,
    estado: Option<LauncherState>,
    configuracoes: Option<configuracoes_java::GlobalSettings>,
    foco: FocusHandle,
    pagina: Pagina,
    anteriores: Vec<Pagina>,
    proximas: Vec<Pagina>,
    instancias: Vec<Instance>,
    icones: HashMap<String, Arc<gpui::Image>>,
    selecionada: Option<String>,
    conta: Option<String>,
    login: login::Login,
    onboarding: bool,
    social_dome: social::PainelSocial,
    perfil_tela: perfil::TelaPerfil,
    favoritos: favoritos::Favoritos,
    skins: skins::TelaSkins,
    execucoes: HashMap<String, bool>,
    operacao: Option<String>,
    erro: Option<String>,
    noticias: EstadoNoticias,
    artigo: Option<Artigo>,
    lista: bool,
    menu_instancia: bool,
    social: bool,
    social_recuado: bool,
    detalhe: Option<instancia::Detalhe>,
    filtro_biblioteca: gpui::Entity<InputState>,
    biblioteca_fixa: Rc<Cell<bool>>,
    explorar: explorar::Explorar,
    projeto: projeto::TelaProjeto,
    projetos: projetos::TelaProjetos,
    criacao: Option<criar_instancia::Criacao>,
}

impl Launcher {
    fn novo(runtime: Handle, janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let filtro_biblioteca =
            cx.new(|cx| InputState::new(janela, cx).placeholder("Buscar instâncias..."));
        cx.subscribe(&filtro_biblioteca, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let mut tela = Self {
            runtime,
            eventos: EventosLauncher::default(),
            estado: None,
            configuracoes: None,
            foco: cx.focus_handle(),
            pagina: Pagina::Inicio,
            anteriores: Vec::new(),
            proximas: Vec::new(),
            instancias: Vec::new(),
            icones: HashMap::new(),
            selecionada: None,
            conta: None,
            login: login::Login::default(),
            onboarding: false,
            social_dome: social::PainelSocial::novo(janela, cx),
            perfil_tela: perfil::TelaPerfil::novo(janela, cx),
            favoritos: favoritos::Favoritos::novo(janela, cx),
            skins: skins::TelaSkins::nova(janela, cx),
            execucoes: HashMap::new(),
            operacao: None,
            erro: None,
            noticias: EstadoNoticias::Carregando,
            artigo: None,
            lista: false,
            menu_instancia: false,
            social: false,
            social_recuado: true,
            detalhe: None,
            filtro_biblioteca,
            biblioteca_fixa: Rc::default(),
            explorar: explorar::Explorar::novo(janela, cx),
            projeto: projeto::TelaProjeto::nova(janela, cx),
            projetos: projetos::TelaProjetos::nova(janela, cx),
            criacao: None,
        };
        tela.assinar_eventos(cx);
        tela.inicializar(cx);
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
                            if estado == "crash" {
                                tela.erro = dados["resumo"].as_str().map(str::to_owned);
                            }
                            cx.notify();
                        }
                    }) else {
                        break;
                    };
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
            let instancias = estado.get_instances();
            let onboarding = login::exibir_onboarding(
                conta.is_some()
                    || !estado.list_accounts().is_empty()
                    || instancias
                        .as_ref()
                        .is_ok_and(|instancias| !instancias.is_empty()),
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
                        Ok(configuracoes) => tela.configuracoes = Some(configuracoes),
                        Err(erro) => tela.erro = Some(erro),
                    }
                    match instancias {
                        Ok(instancias) => tela.definir_instancias(instancias, cx),
                        Err(erro) => tela.erro = Some(erro),
                    }
                    tela.verificar_jogos(cx);
                    tela.carregar_noticias(cx);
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

    fn definir_instancias(&mut self, instancias: Vec<Instance>, cx: &mut Context<Self>) {
        self.instancias = instancias;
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
            let Ok(ids) = tela.update(cx, |tela, _| {
                tela.instancias
                    .iter()
                    .map(|instancia| instancia.id.clone())
                    .collect()
            }) else {
                break;
            };
            let estado = estado.clone();
            if let Ok(Ok(execucoes)) = runtime
                .spawn(async move { instancia_sistema::get_running_instances(ids, &estado).await })
                .await
            {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.execucoes != execucoes {
                        tela.execucoes = execucoes;
                        cx.notify();
                    }
                });
            }
            cx.background_executor().timer(Duration::from_secs(4)).await;
        })
        .detach();
    }

    fn navegar(&mut self, pagina: Pagina, cx: &mut Context<Self>) {
        if self.pagina != pagina {
            let anterior = std::mem::replace(&mut self.pagina, pagina);
            self.anteriores.push(anterior);
            self.proximas.clear();
            self.menu_instancia = false;
            self.atualizar_pagina(cx);
            cx.notify();
        }
    }

    fn atualizar_pagina(&mut self, cx: &mut Context<Self>) {
        self.biblioteca_fixa.set(false);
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
        if self.pagina == Pagina::Explorar && self.explorar.sem_resultados() {
            self.buscar_projetos(cx);
        }
    }

    fn voltar(&mut self, _: &Voltar, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(pagina) = self.anteriores.pop() {
            self.proximas
                .push(std::mem::replace(&mut self.pagina, pagina));
            self.atualizar_pagina(cx);
            cx.notify();
        }
    }

    fn avancar(&mut self, _: &Avancar, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(pagina) = self.proximas.pop() {
            self.anteriores
                .push(std::mem::replace(&mut self.pagina, pagina));
            self.atualizar_pagina(cx);
            cx.notify();
        }
    }

    fn fechar_modal(&mut self, _: &FecharModal, janela: &mut Window, cx: &mut Context<Self>) {
        self.foco.focus(janela);
        if self.login.modal_aberto() {
            self.fechar_login(cx);
            return;
        }
        if self.fechar_janela_projetos(cx) || self.fechar_skin(cx) {
            return;
        }
        self.artigo = None;
        self.criacao = None;
        self.menu_instancia = false;
        self.social = false;
        cx.notify();
    }

    fn mostrar_erro(&mut self, mensagem: impl Into<String>, cx: &mut Context<Self>) {
        self.erro = Some(mensagem.into());
        cx.notify();
    }

    fn jogar(&mut self, id: String, cx: &mut Context<Self>) {
        self.executar_jogo(id, None, cx);
    }

    fn executar_jogo(&mut self, id: String, endereco: Option<String>, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        if self.operacao.is_some() {
            return;
        }
        let rodando = self.execucoes.get(&id).copied().unwrap_or(false);
        if !rodando && self.conta.is_none() {
            self.abrir_login(cx);
            return;
        }
        self.selecionada = Some(id.clone());
        self.operacao = Some(id.clone());
        let eventos = self.eventos.clone();
        let id_operacao = id.clone();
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
                        tela.execucoes.insert(id, !rodando);
                        tela.recarregar_instancias(cx);
                        if !rodando
                            && tela
                                .configuracoes
                                .as_ref()
                                .is_some_and(|config| config.close_on_launch)
                        {
                            cx.quit();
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

    fn barra_lateral(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let links = [
            (Pagina::Inicio, "casa"),
            (Pagina::Explorar, "pesquisar"),
            (Pagina::Favoritos, "coracao"),
            (Pagina::Skins, "avatar"),
            (Pagina::Projetos, "biblioteca"),
        ];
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
                    .pt(px(19.))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(
                        links
                            .into_iter()
                            .map(|(pagina, icone)| self.link_lateral(pagina, icone, cx)),
                    ),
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
                        botao("Reportar problema", "alerta", false).on_click(cx.listener(
                            |tela, _, _, cx| {
                                tela.mostrar_erro(
                                    "O envio de relatos ainda não está disponível nesta versão.",
                                    cx,
                                )
                            },
                        )),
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
        botao(pagina.titulo(), imagem, self.pagina == pagina)
            .on_click(cx.listener(move |tela, _, _, cx| tela.navegar(pagina.clone(), cx)))
    }
}

impl Render for Launcher {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let gpui::Size {
            width: largura,
            height: altura,
        } = janela.viewport_size();
        let pequeno = largura < px(1280.);
        let conteudo = match &self.pagina {
            Pagina::Inicio => self.inicio(largura, altura, cx).into_any_element(),
            Pagina::Explorar => self.render_explorar(largura, cx).into_any_element(),
            Pagina::Projeto(_) => self.render_projeto(janela, cx).into_any_element(),
            Pagina::Instancia(id) => self.detalhe_instancia(id, cx).into_any_element(),
            Pagina::Configuracoes => self.configuracoes(cx).into_any_element(),
            Pagina::Perfil(_) => self.render_perfil(largura, cx).into_any_element(),
            Pagina::Favoritos => self.render_favoritos(cx).into_any_element(),
            Pagina::Skins => self
                .render_skins(largura, janela.viewport_size().height, cx)
                .into_any_element(),
            Pagina::Projetos => self.render_projetos(largura, janela, cx).into_any_element(),
        };
        div()
            .id("launcher")
            .key_context("Launcher")
            .track_focus(&self.foco)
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
                                    .child(texto_minecraft(self.pagina.titulo(), 20.))
                                    .when(self.pagina == Pagina::Skins, |titulo| {
                                        titulo.child(
                                            div()
                                                .border_1()
                                                .border_color(rgba(0x34d39940))
                                                .bg(rgba(0x34d39914))
                                                .px_2()
                                                .py_0p5()
                                                .text_size(px(9.))
                                                .font_weight(gpui::FontWeight::BLACK)
                                                .text_color(rgb(0x6ee7b7))
                                                .child("BETA"),
                                        )
                                    }),
                            )
                            .when(pequeno, |barra| {
                                barra.child(
                                    componentes::acao("social", "Social", "pessoas").on_click(
                                        cx.listener(|tela, _, _, cx| {
                                            tela.social = !tela.social;
                                            cx.notify();
                                        }),
                                    ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .ml(px(10.))
                            .flex_1()
                            .min_h_0()
                            .bg(rgb(0x171717))
                            .rounded_tl(px(41.))
                            .relative()
                            .overflow_hidden()
                            .child(rolagem::suave(
                                self.pagina.titulo(),
                                div()
                                    .size_full()
                                    .when(!matches!(self.pagina, Pagina::Perfil(_)), |area| {
                                        area.px_6().pt(FOLGA_CONTEUDO)
                                    })
                                    .pb(ESPACO_BARRA_JOGO)
                                    .child(conteudo),
                            ))
                            .when(
                                self.pagina == Pagina::Inicio && self.biblioteca_fixa.get(),
                                |area| area.child(self.cabecalho_biblioteca_fixo()),
                            ),
                    )
                    .when(!matches!(self.pagina, Pagina::Projetos), |area| {
                        area.children(self.barra_instancia(cx))
                    }),
            )
            .when(!pequeno || self.social, |janela| {
                janela.child(self.painel_social(pequeno, cx))
            })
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
                    .map(|artigo| self.modal_artigo(artigo, cx)),
            )
            .children(
                self.criacao
                    .as_ref()
                    .map(|criacao| self.modal_criar_instancia(criacao, cx)),
            )
            .when(
                self.pagina == Pagina::Skins && self.tem_sobreposicao_skin(),
                |app| app.child(self.sobreposicoes_skins(janela.viewport_size(), cx)),
            )
            .child(self.sobreposicoes_projetos(janela, cx))
            .when(self.onboarding, |app| app.child(self.painel_onboarding(cx)))
            .when(self.login.modal_aberto(), |app| {
                app.child(self.modal_login(cx))
            })
    }
}

fn botao_social(rotulo: &'static str, imagem: &'static str) -> gpui::Stateful<gpui::Div> {
    botao(rotulo, imagem, false).size(px(40.))
}
