use std::time::Duration;

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, FocusHandle, PathPromptOptions, PromptLevel,
    SharedString, Window,
};
use gpui_component::{
    input::{InputEvent, InputState},
    select::{SelectEvent, SelectItem, SelectState},
    slider::{SliderEvent, SliderState},
    IndexPath, Theme,
};

use super::{Launcher, Pagina};
use crate::{
    aplicacao::sincronizacao_instancias,
    comandos::configuracoes_java::{self, GlobalSettings, JavaInfo},
};

mod cor;
mod tela;

const RESOLUCOES: [(&str, u32, u32); 6] = [
    ("854 × 480", 854, 480),
    ("1280 × 720 (HD)", 1280, 720),
    ("1366 × 768", 1366, 768),
    ("1600 × 900", 1600, 900),
    ("1920 × 1080 (FHD)", 1920, 1080),
    ("2560 × 1440 (QHD)", 2560, 1440),
];

pub(super) const PERFIS_JVM: [(&str, &str, &str); 3] = [
    ("Padrão", "Configuração balanceada", "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200"),
    ("Performance", "Otimizado para FPS alto", "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:G1MixedGCCountTarget=4"),
    ("Mínimo", "Sem argumentos extras", ""),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Aba {
    Launcher,
    Desempenho,
    Java,
    Janela,
    Sincronizacao,
    Conta,
}

impl Aba {
    const TODAS: [(Self, &'static str, &'static str); 6] = [
        (Self::Launcher, "Launcher", "foguete"),
        (Self::Desempenho, "Desempenho", "cpu"),
        (Self::Java, "Java", "cafe"),
        (Self::Janela, "Janela do jogo", "monitor"),
        (Self::Sincronizacao, "Sincronização", "recarregar"),
        (Self::Conta, "Conta e onboarding", "escudo"),
    ];
}

#[derive(Clone, PartialEq, Eq)]
struct OpcaoInstancia {
    id: String,
    titulo: SharedString,
}

impl SelectItem for OpcaoInstancia {
    type Value = String;

    fn title(&self) -> SharedString {
        self.titulo.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.id
    }
}

#[derive(Clone, Copy)]
enum Campo {
    Cor,
    Argumentos,
    Largura,
    Altura,
}

pub(super) struct TelaConfiguracoes {
    pub(super) janela: AnyWindowHandle,
    aba: usize,
    animar_aba: bool,
    focos: [FocusHandle; 6],
    campos: Option<Campos>,
    pub(super) ram_maquina: Option<u32>,
    ram: Option<Entity<SliderState>>,
    lendo_ram: bool,
    javas: Vec<JavaInfo>,
    javas_carregados: bool,
    buscando_java: bool,
    instalando_java: Option<u32>,
    pasta_aberta: bool,
    mostrar_jvm: bool,
    mostrar_javas: bool,
    mostrar_cor: bool,
    hsv: cor::Hsv,
    erro: Option<String>,
    mensagem_sync: Option<String>,
    persistido: Option<GlobalSettings>,
    salvando: bool,
    versao: u64,
    sincronizar_depois: bool,
    fechar_depois: bool,
    jogo_depois: Option<(String, Option<String>)>,
    removendo_contas: bool,
}

struct Campos {
    hex: Entity<InputState>,
    argumentos: Entity<InputState>,
    largura: Entity<InputState>,
    altura: Entity<InputState>,
    origem: Entity<SelectState<Vec<OpcaoInstancia>>>,
    opcoes: Vec<OpcaoInstancia>,
}

impl TelaConfiguracoes {
    pub(super) fn nova(janela: &Window, cx: &mut Context<Launcher>) -> Self {
        Self {
            janela: janela.window_handle(),
            aba: 0,
            animar_aba: false,
            focos: std::array::from_fn(|_| cx.focus_handle()),
            campos: None,
            ram_maquina: None,
            ram: None,
            lendo_ram: false,
            javas: vec![],
            javas_carregados: false,
            buscando_java: false,
            instalando_java: None,
            pasta_aberta: false,
            mostrar_jvm: false,
            mostrar_javas: true,
            mostrar_cor: false,
            hsv: cor::Hsv::de_hex("#10B981"),
            erro: None,
            mensagem_sync: None,
            persistido: None,
            salvando: false,
            versao: 0,
            sincronizar_depois: false,
            fechar_depois: false,
            jogo_depois: None,
            removendo_contas: false,
        }
    }
}

impl Launcher {
    pub(super) fn iniciar_configuracoes(
        &mut self,
        mut config: GlobalSettings,
        cx: &mut Context<Self>,
    ) {
        config.cor_destaque = normalizar_cor(&config.cor_destaque);
        self.tela_configuracoes.hsv = cor::Hsv::de_hex(&config.cor_destaque);
        self.tela_configuracoes.persistido = Some(config.clone());
        self.configuracoes = Some(config);
        self.aplicar_tema_configuracoes(cx);
    }

    fn aplicar_tema_configuracoes(&self, cx: &mut Context<Self>) {
        let acento = self.acento();
        let tema = Theme::global_mut(cx);
        tema.colors.primary = acento.normal().into();
        tema.colors.primary_hover = acento.claro().into();
        tema.colors.primary_active = acento.normal().into();
        tema.colors.ring = acento.claro().into();
    }

    pub(super) fn preparar_tela_configuracoes(
        &mut self,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(config) = &self.configuracoes else {
            return;
        };
        // Só a aba de sincronização usa a lista. Evite clonar e formatar
        // a biblioteca a cada quadro das outras abas.
        let vista = &self.tela_configuracoes;
        if vista.campos.is_some() && Aba::TODAS[vista.aba].0 != Aba::Sincronizacao {
            return;
        }
        let opcoes: Vec<_> = std::iter::once(OpcaoInstancia {
            id: String::new(),
            titulo: "Selecione uma instância".into(),
        })
        .chain(self.instancias.iter().map(|instancia| OpcaoInstancia {
            id: instancia.id.clone(),
            titulo: format!("{} — {}", instancia.name, instancia.version).into(),
        }))
        .collect();
        let indice = opcoes
            .iter()
            .position(|item| {
                Some(&item.id) == config.sincronizacao_instancias.instancia_origem_id.as_ref()
            })
            .unwrap_or(0);
        let selecionada = Some(IndexPath::new(indice));
        if let Some(campos) = &mut self.tela_configuracoes.campos {
            let mudou_lista = campos.opcoes != opcoes;
            if mudou_lista || campos.origem.read(cx).selected_value() != Some(&opcoes[indice].id) {
                campos.origem.update(cx, |seletor, cx| {
                    if mudou_lista {
                        seletor.set_items(opcoes.clone(), janela, cx);
                    }
                    seletor.set_selected_index(selecionada, janela, cx);
                });
                campos.opcoes = opcoes;
            }
            return;
        }
        let hex = criar_campo(Campo::Cor, &config.cor_destaque, janela, cx);
        let argumentos = criar_campo(Campo::Argumentos, &config.java_args, janela, cx);
        let largura = criar_campo(Campo::Largura, &config.width.to_string(), janela, cx);
        let altura = criar_campo(Campo::Altura, &config.height.to_string(), janela, cx);
        let origem = cx.new(|cx| SelectState::new(opcoes.clone(), selecionada, janela, cx));
        cx.subscribe(&origem, |tela, _, SelectEvent::Confirm(id), cx| {
            let id = id.as_ref().filter(|id| !id.is_empty()).cloned();
            tela.alterar_configuracao(
                move |cfg| cfg.sincronizacao_instancias.instancia_origem_id = id,
                cx,
            );
            tela.tela_configuracoes.mensagem_sync = None;
        })
        .detach();
        self.tela_configuracoes.campos = Some(Campos {
            hex,
            argumentos,
            largura,
            altura,
            origem,
            opcoes,
        });
    }

    pub(super) fn atualizou_pagina_configuracoes(&mut self, cx: &mut Context<Self>) {
        if self.pagina != Pagina::Configuracoes {
            self.persistir_configuracoes(cx);
            return;
        }
        self.tela_configuracoes.aba = 0;
        self.tela_configuracoes.animar_aba = false;
        self.tela_configuracoes.mostrar_cor = false;
        self.tela_configuracoes.mostrar_jvm = false;
        self.tela_configuracoes.mostrar_javas = true;
    }

    fn selecionar_aba_configuracoes(
        &mut self,
        indice: usize,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A abertura da página já anima todo o conteúdo.
        if self.tela_configuracoes.aba != indice {
            self.tela_configuracoes.animar_aba = true;
            self.tela_configuracoes.aba = indice;
        }
        match Aba::TODAS[indice].0 {
            Aba::Desempenho => self.carregar_ram(cx),
            Aba::Java if !self.tela_configuracoes.javas_carregados => self.detectar_java(cx),
            _ => {}
        }
        self.tela_configuracoes.focos[indice].focus(janela);
        cx.notify();
    }

    pub(super) fn atualizar_configuracao(
        &mut self,
        alterar: impl FnOnce(&mut GlobalSettings),
        cx: &mut Context<Self>,
    ) {
        self.alterar_configuracao(alterar, cx);
    }

    fn alterar_configuracao(
        &mut self,
        alterar: impl FnOnce(&mut GlobalSettings),
        cx: &mut Context<Self>,
    ) {
        let Some(atual) = self.configuracoes.as_mut() else {
            return;
        };
        if self.tela_configuracoes.sincronizar_depois {
            return;
        }
        let anterior = atual.clone();
        alterar(atual);
        if *atual == anterior {
            return;
        }
        let mudou_cor = atual.cor_destaque != anterior.cor_destaque;
        self.tela_configuracoes.erro = None;
        self.tela_configuracoes.versao += 1;
        let versao = self.tela_configuracoes.versao;
        if mudou_cor {
            self.tela_configuracoes.hsv = cor::Hsv::de_hex(&atual.cor_destaque);
            self.aplicar_tema_configuracoes(cx);
        }
        cx.spawn(async move |tela, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(450))
                .await;
            let _ = tela.update(cx, |tela, cx| {
                if tela.tela_configuracoes.versao == versao {
                    tela.persistir_configuracoes(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn persistir_configuracoes(&mut self, cx: &mut Context<Self>) {
        if self.tela_configuracoes.salvando {
            return;
        }
        let (Some(config), Some(estado)) = (self.configuracoes.clone(), self.estado.clone()) else {
            return;
        };
        if self.tela_configuracoes.persistido.as_ref() == Some(&config) {
            self.concluir_configuracoes_pendentes(cx);
            return;
        }
        let mudou_pasta = self
            .tela_configuracoes
            .persistido
            .as_ref()
            .is_some_and(|atual| atual.instances_path != config.instances_path);
        if self.operacao.is_some() && mudou_pasta {
            self.tela_configuracoes.fechar_depois = false;
            self.tela_configuracoes.sincronizar_depois = false;
            self.tela_configuracoes.jogo_depois = None;
            self.tela_configuracoes.erro =
                Some("Aguarde a operação da instância antes de trocar a pasta.".into());
            cx.notify();
            return;
        }
        if mudou_pasta {
            self.operacao = Some("configuracoes-pasta".into());
        }
        self.tela_configuracoes.salvando = true;
        let versao = self.tela_configuracoes.versao;
        let tarefa = {
            let config = config.clone();
            self.runtime
                .spawn(async move { configuracoes_java::save_settings(config, &estado).await })
        };
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let estado = &mut tela.tela_configuracoes;
                estado.salvando = false;
                if mudou_pasta {
                    tela.operacao = None;
                }
                match resultado {
                    Ok(()) => {
                        let anterior = estado.persistido.replace(config.clone());
                        if anterior
                            .as_ref()
                            .is_some_and(|antes| antes.instances_path != config.instances_path)
                        {
                            tela.recarregar_instancias(cx);
                        }
                        if anterior.as_ref().is_some_and(|antes| {
                            antes.discord_rpc_ativo != config.discord_rpc_ativo
                        }) {
                            tela.atualizar_presenca_discord();
                        }
                        if tela.configuracoes.as_ref() != Some(&config) {
                            tela.persistir_configuracoes(cx);
                        } else {
                            tela.concluir_configuracoes_pendentes(cx);
                        }
                    }
                    Err(erro) => {
                        estado.sincronizar_depois = false;
                        estado.fechar_depois = false;
                        estado.jogo_depois = None;
                        estado.erro = Some(format!("Erro ao salvar: {erro}"));
                        if versao != estado.versao {
                            tela.persistir_configuracoes(cx);
                        } else if tela.pagina != Pagina::Configuracoes {
                            tela.erro = estado.erro.clone();
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn concluir_configuracoes_pendentes(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.tela_configuracoes.sincronizar_depois) {
            self.sincronizar_agora(cx);
        }
        if std::mem::take(&mut self.tela_configuracoes.fechar_depois) {
            let janela = self.tela_configuracoes.janela;
            cx.defer(move |app| {
                let _ = janela.update(app, |_, janela, _| janela.remove_window());
            });
        } else if let Some((id, endereco)) = self.tela_configuracoes.jogo_depois.take() {
            self.executar_jogo(id, endereco, cx);
        }
    }

    pub(super) fn configuracoes_pendentes(&self) -> bool {
        self.tela_configuracoes.salvando || self.configuracoes != self.tela_configuracoes.persistido
    }

    pub(super) fn jogar_depois_das_configuracoes(
        &mut self,
        id: String,
        endereco: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.tela_configuracoes.jogo_depois = Some((id, endereco));
        self.persistir_configuracoes(cx);
    }

    pub(super) fn contas_sendo_removidas(&self) -> bool {
        self.tela_configuracoes.removendo_contas
    }

    pub(super) fn pode_fechar_configuracoes(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.configuracoes_pendentes() {
            return true;
        }
        self.tela_configuracoes.fechar_depois = true;
        self.persistir_configuracoes(cx);
        false
    }

    fn escolher_pasta(&mut self, cx: &mut Context<Self>) {
        if self.tela_configuracoes.pasta_aberta || self.operacao.is_some() {
            return;
        }
        self.tela_configuracoes.pasta_aberta = true;
        let pastas = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Escolher pasta de instâncias do Minecraft".into()),
        });
        cx.spawn(async move |tela, cx| {
            let resultado = pastas
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r.map_err(|erro| erro.to_string()));
            let _ = tela.update(cx, |tela, cx| {
                tela.tela_configuracoes.pasta_aberta = false;
                match resultado {
                    Ok(Some(pastas)) => {
                        if let Some(pasta) = pastas.first().and_then(|pasta| pasta.to_str()) {
                            tela.alterar_configuracao(
                                |cfg| {
                                    if cfg.instances_path != pasta {
                                        cfg.instances_path = pasta.to_owned();
                                        cfg.sincronizacao_instancias.instancia_origem_id = None;
                                    }
                                },
                                cx,
                            );
                            tela.persistir_configuracoes(cx);
                        }
                    }
                    Ok(None) => {}
                    Err(erro) => tela.tela_configuracoes.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn carregar_ram(&mut self, cx: &mut Context<Self>) {
        if self.tela_configuracoes.lendo_ram || self.tela_configuracoes.ram_maquina.is_some() {
            return;
        }
        self.tela_configuracoes.lendo_ram = true;
        let tarefa = self.runtime.spawn(configuracoes_java::get_system_ram());
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let estado = &mut tela.tela_configuracoes;
                estado.lendo_ram = false;
                match resultado {
                    Ok(ram) => {
                        estado.ram_maquina = Some(ram);
                        let ram_atual = tela.configuracoes.as_ref().map_or(4096, |cfg| cfg.ram_mb);
                        let slider = cx.new(|_| controle_ram(ram, ram_atual));
                        cx.subscribe(&slider, |tela, _, SliderEvent::Change(valor), cx| {
                            tela.alterar_configuracao(|cfg| cfg.ram_mb = valor.start() as u32, cx);
                        })
                        .detach();
                        estado.ram = Some(slider);
                    }
                    Err(erro) => estado.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn definir_ram(&mut self, valor: u32, janela: &mut Window, cx: &mut Context<Self>) {
        if let Some(slider) = self.tela_configuracoes.ram.as_ref() {
            slider.update(cx, |slider, cx| slider.set_value(valor as f32, janela, cx));
        }
        self.alterar_configuracao(|cfg| cfg.ram_mb = valor, cx);
    }

    fn detectar_java(&mut self, cx: &mut Context<Self>) {
        if self.tela_configuracoes.buscando_java {
            return;
        }
        self.tela_configuracoes.buscando_java = true;
        let tarefa = self
            .runtime
            .spawn(configuracoes_java::detect_java_installations());
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let estado = &mut tela.tela_configuracoes;
                estado.buscando_java = false;
                estado.javas_carregados = true;
                match resultado {
                    Ok(javas) => estado.javas = javas,
                    Err(erro) => estado.erro = Some(format!("Erro ao detectar Java: {erro}")),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn instalar_java_config(&mut self, versao: u32, cx: &mut Context<Self>) {
        if self.tela_configuracoes.instalando_java.is_some() {
            return;
        }
        self.tela_configuracoes.instalando_java = Some(versao);
        self.tela_configuracoes.erro = None;
        let tarefa = self.runtime.spawn(configuracoes_java::install_java(versao));
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                tela.tela_configuracoes.instalando_java = None;
                match resultado {
                    Ok(_) => tela.detectar_java(cx),
                    Err(erro) => {
                        tela.tela_configuracoes.erro =
                            Some(format!("Erro ao instalar Java {versao}: {erro}"))
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn sincronizar_configuracoes(&mut self, cx: &mut Context<Self>) {
        if self.operacao.is_some() {
            return;
        }
        self.tela_configuracoes.sincronizar_depois = true;
        self.persistir_configuracoes(cx);
        cx.notify();
    }

    fn sincronizar_agora(&mut self, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        if self.operacao.is_some() {
            return;
        }
        self.operacao = Some("sincronizacao-configuracoes".into());
        self.tela_configuracoes.erro = None;
        self.tela_configuracoes.mensagem_sync = None;
        let tarefa = self.runtime.spawn(async move {
            sincronizacao_instancias::aplicar_sincronizacao_instancias(&estado).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                match resultado {
                    Ok(n) => {
                        tela.tela_configuracoes.mensagem_sync = Some(format!(
                            "Sincronização aplicada em {n} instância{}.",
                            if n == 1 { "" } else { "s" }
                        ))
                    }
                    Err(erro) => {
                        tela.tela_configuracoes.erro =
                            Some(format!("Não foi possível sincronizar: {erro}"))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn definir_cor(&mut self, hex: &str, janela: &mut Window, cx: &mut Context<Self>) {
        let codigo = format!("#{}", hex.trim_start_matches('#').to_ascii_uppercase());
        if !codigo_hex_valido(&codigo) {
            return;
        }
        self.alterar_configuracao(|cfg| cfg.cor_destaque = codigo.clone(), cx);
        if let Some(campos) = self.tela_configuracoes.campos.as_ref() {
            campos
                .hex
                .update(cx, |campo, cx| campo.set_value(codigo, janela, cx));
        }
    }

    fn esquecer_contas_config(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.tela_configuracoes.removendo_contas || self.login_em_andamento() {
            return;
        }
        let resposta = janela.prompt(
            PromptLevel::Warning,
            "Remover todas as contas e sessões deste dispositivo?",
            Some("Instâncias e mundos serão preservados."),
            &["Cancelar", "Esquecer tudo"],
            cx,
        );
        cx.spawn(async move |tela, cx| {
            if resposta.await == Ok(1) {
                let _ = tela.update(cx, |tela, cx| tela.remover_contas_config(cx));
            }
        })
        .detach();
    }

    fn remover_contas_config(&mut self, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        if self.tela_configuracoes.removendo_contas
            || self.login_em_andamento()
            || self.social_dome.conectando
        {
            return;
        }
        self.tela_configuracoes.removendo_contas = true;
        self.sincronizar_canal_social(cx);
        let servico = self.social_dome.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.esquecer_contas(&estado).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                tela.tela_configuracoes.removendo_contas = false;
                tela.conta = tela
                    .estado
                    .as_ref()
                    .and_then(crate::auth::check_auth_status)
                    .map(|conta| conta.name);
                match resultado {
                    Ok(()) => {
                        tela.limpar_sessao_social_tela(cx);
                        tela.atualizar_skins(false, cx);
                        tela.navegar(Pagina::Inicio, cx);
                        tela.anteriores.clear();
                        tela.proximas.clear();
                        tela.reexibir_onboarding(cx);
                    }
                    Err(erro) => {
                        tela.sincronizar_canal_social(cx);
                        tela.tela_configuracoes.erro = Some(erro);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

fn criar_campo(
    tipo: Campo,
    inicial: &str,
    janela: &mut Window,
    cx: &mut Context<Launcher>,
) -> Entity<InputState> {
    let campo = cx.new(|cx| {
        let mut estado = InputState::new(janela, cx);
        if matches!(tipo, Campo::Argumentos) {
            estado = estado
                .multi_line(true)
                .rows(3)
                .placeholder("-XX:+UseG1GC ...");
        }
        estado.set_value(inicial.to_owned(), janela, cx);
        estado
    });
    cx.subscribe_in(&campo, janela, move |tela, campo, evento, janela, cx| {
        if matches!(tipo, Campo::Cor) && matches!(evento, InputEvent::Blur) {
            if let Some(config) = &tela.configuracoes {
                let codigo = config.cor_destaque.clone();
                if campo.read(cx).value() != codigo {
                    campo.update(cx, |campo, cx| campo.set_value(codigo, janela, cx));
                }
            }
        }
        if !matches!(evento, InputEvent::Change) {
            return;
        }
        let valor = campo.read(cx).value().to_owned();
        tela.alterar_configuracao(
            |config| match tipo {
                Campo::Cor if codigo_hex_valido(valor.trim()) => {
                    config.cor_destaque = valor.trim().to_ascii_uppercase()
                }
                Campo::Cor => {}
                Campo::Argumentos => config.java_args = valor.to_string(),
                Campo::Largura => {
                    config.width = valor.parse::<u32>().ok().filter(|n| *n > 0).unwrap_or(854)
                }
                Campo::Altura => {
                    config.height = valor.parse::<u32>().ok().filter(|n| *n > 0).unwrap_or(480)
                }
            },
            cx,
        );
    })
    .detach();
    campo
}

fn codigo_hex_valido(valor: &str) -> bool {
    valor
        .strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn normalizar_cor(valor: &str) -> String {
    match valor.trim().to_ascii_lowercase().as_str() {
        "verde" => "#10B981".into(),
        "azul" => "#3B82F6".into(),
        "laranja" => "#F97316".into(),
        "rosa" => "#EC4899".into(),
        "ciano" => "#06B6D4".into(),
        valor if codigo_hex_valido(valor) => valor.to_ascii_uppercase(),
        valor
            if valor.strip_prefix('#').is_some_and(|hex| {
                hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit())
            }) =>
        {
            format!(
                "#{}",
                valor[1..]
                    .chars()
                    .flat_map(|c| [c.to_ascii_uppercase(); 2])
                    .collect::<String>()
            )
        }
        _ => "#10B981".into(),
    }
}

pub(super) fn controle_ram(total: u32, valor: u32) -> SliderState {
    let limite = total.clamp(512, 32768);
    // O GPUI recalcula a posição a cada limite e começa com máximo 100.
    SliderState::new()
        .max(limite as f32)
        .min(512.)
        .step(512.)
        .default_value(valor.clamp(512, limite) as f32)
}

#[cfg(test)]
mod testes_ram {
    use super::controle_ram;
    #[test]
    fn inicializa_memoria_global_e_da_instancia_respeitando_os_limites() {
        for (total, valor, esperado) in [
            (16384, 4096, 4096),
            (8192, 16384, 8192),
            (65536, 49152, 32768),
            (512, 0, 512),
        ] {
            assert_eq!(controle_ram(total, valor).value().start(), esperado as f32);
        }
    }
}
