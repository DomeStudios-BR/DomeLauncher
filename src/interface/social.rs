use std::{collections::VecDeque, time::Duration};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Div, Entity, FontWeight, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::input::{InputEvent, InputState};
use tokio::{runtime::Handle, sync::mpsc};

use crate::{
    comandos::social_launcher::{
        self as api, AmigoLauncherApi, MensagemChatLauncherApi, PerfilSocialLauncherApi,
        RespostaAmigosLauncherApi,
    },
    dome_social::{api_publica, ServicoSocial},
    launcher::MinecraftAccount,
    social_tempo_real::{CanalSocial, EventoSocial},
};

use super::{
    botao_social,
    componentes::{base_acao, icone, painel},
    Launcher, Pagina,
};

mod amigos;
pub(super) use amigos::imagem_social as miniatura_url;
mod atividade;
pub(super) mod compartilhamentos;
mod conversa;
mod lista;
mod miniaturas;
mod nao_lidas;
mod nomes;
mod tempo_real;
pub(super) mod transferencias;

pub(super) struct PainelSocial {
    pub servico: ServicoSocial,
    pub perfil: Option<PerfilSocialLauncherApi>,
    pub(super) amigos: Option<RespostaAmigosLauncherApi>,
    filtro: Entity<InputState>,
    mensagem: Entity<InputState>,
    pub(super) erro: Option<String>,
    pub(super) consultando: bool,
    operando: bool,
    pub(super) conectando: bool,
    conversa: Option<Conversa>,
    canal: CanalSocial,
    pub(super) perfil_no_canal: Option<String>,
    geracao: u64,
    conectado_tempo_real: bool,
    recarregar_amigos: bool,
    proxima_conversa: u64,
    mensagens_recentes: VecDeque<String>,
    nao_lidas: nao_lidas::Contagem,
    persistencia_nao_lidas: nao_lidas::Persistencia,
    instancia_na_atividade: Option<(String, Option<String>, Option<String>)>,
    visivel: bool,
    menu_status: bool,
    lista: lista::ListaSocial,
    transferencias: transferencias::Transferencias,
    compartilhamentos: compartilhamentos::Compartilhamentos,
    convite_compartilhado: Entity<InputState>,
    instalacao_atividade: atividade::Instalacao,
    abrir_convite_na_sessao: bool,
}

struct Conversa {
    numero: u64,
    carregando: bool,
    recarregar: bool,
    amigo: AmigoLauncherApi,
    mensagens: Vec<MensagemChatLauncherApi>,
    enviando: bool,
    erro: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Disponivel,
    Ausente,
    Invisivel,
}

impl Status {
    const OPCOES: [(&'static str, Self); 3] = [
        ("Disponível", Self::Disponivel),
        ("Ausente", Self::Ausente),
        ("Invisível", Self::Invisivel),
    ];

    fn cor(self) -> u32 {
        match self {
            Self::Disponivel => 0x45a366,
            Self::Ausente => 0xffc04e,
            Self::Invisivel => 0x84858d,
        }
    }
}

#[derive(Clone)]
pub(super) enum Amizade {
    Enviar(String),
    Responder(String, &'static str),
    Cancelar(String),
    Remover(String),
}

impl Amizade {
    // O mesmo resultado da busca e o perfil visitado devem oferecer a mesma ação.
    pub(super) fn para_perfil(
        lista: &RespostaAmigosLauncherApi,
        id: &str,
        handle: &str,
    ) -> Option<Self> {
        if lista.amigos.iter().any(|a| a.friend_profile_id == id)
            || lista
                .pendentes_enviadas
                .iter()
                .any(|p| p.para_perfil_id == id)
        {
            return None;
        }
        if let Some(pedido) = lista
            .pendentes_recebidas
            .iter()
            .find(|p| p.de_perfil_id == id)
        {
            return Some(Self::Responder(pedido.id.clone(), "aceitar"));
        }
        Some(Self::Enviar(handle.to_owned()))
    }
}

impl PainelSocial {
    pub(super) fn transferindo(&self) -> bool {
        self.transferencias.em_curso()
            || self.compartilhamentos.em_curso()
            || self.instalacao_atividade.em_curso()
    }

    pub(super) fn operacao_social_em_andamento(&self) -> bool {
        self.conectando || self.operando
    }

    pub fn novo(
        runtime: &Handle,
        convite_inicial: Option<String>,
        janela: &mut Window,
        cx: &mut Context<Launcher>,
    ) -> (Self, mpsc::Receiver<EventoSocial>) {
        let servico = ServicoSocial::default();
        let (canal, eventos) = CanalSocial::novo(runtime, servico.clone());
        let (persistencia_nao_lidas, mut atualizacoes_nao_lidas) =
            nao_lidas::Persistencia::nova(runtime);
        cx.on_app_quit(|tela, _| {
            let concluida = tela.social_dome.persistencia_nao_lidas.encerrar();
            async move {
                let _ = concluida.await;
            }
        })
        .detach();
        cx.spawn(async move |tela, cx| {
            while atualizacoes_nao_lidas.changed().await.is_ok() {
                let Some((geracao, contagem)) = atualizacoes_nao_lidas.borrow_and_update().clone()
                else {
                    continue;
                };
                if tela
                    .update(cx, |tela, cx| {
                        if tela.social_dome.geracao == geracao {
                            tela.social_dome.nao_lidas = contagem;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let filtro = cx.new(|cx| InputState::new(janela, cx).placeholder("Nome ou @handle"));
        cx.subscribe(&filtro, |tela, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                tela.buscar_amigo_social(cx);
            }
        })
        .detach();
        let mensagem =
            cx.new(|cx| InputState::new(janela, cx).placeholder("Digite uma mensagem..."));
        cx.subscribe_in(
            &mensagem,
            janela,
            |tela, _, evento, janela, cx| match evento {
                InputEvent::PressEnter { secondary: false } => tela.enviar_mensagem(janela, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        let abrir_convite_na_sessao = convite_inicial.is_some();
        let convite_compartilhado = cx.new(|cx| {
            InputState::new(janela, cx)
                .placeholder("Cole um convite recebido")
                .default_value(convite_inicial.unwrap_or_default())
        });
        cx.subscribe_in(
            &convite_compartilhado,
            janela,
            |tela, _, evento, janela, cx| match evento {
                InputEvent::PressEnter { secondary: false } => tela.aceitar_link(janela, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        (
            Self {
                servico,
                perfil: None,
                amigos: None,
                filtro,
                mensagem,
                erro: None,
                consultando: false,
                operando: false,
                conectando: false,
                conversa: None,
                canal,
                perfil_no_canal: None,
                geracao: 0,
                conectado_tempo_real: false,
                recarregar_amigos: false,
                proxima_conversa: 0,
                mensagens_recentes: VecDeque::new(),
                nao_lidas: nao_lidas::Contagem::new(),
                persistencia_nao_lidas,
                instancia_na_atividade: None,
                visivel: false,
                menu_status: false,
                lista: lista::ListaSocial::default(),
                transferencias: transferencias::Transferencias::default(),
                compartilhamentos: compartilhamentos::Compartilhamentos::default(),
                convite_compartilhado,
                instalacao_atividade: atividade::Instalacao::default(),
                abrir_convite_na_sessao,
            },
            eventos,
        )
    }

    pub(super) fn registrar_visibilidade(&mut self, painel: bool, chat: bool) {
        if chat && !self.visivel {
            if let Some(conversa) = &self.conversa {
                self.persistencia_nao_lidas
                    .ler(&conversa.amigo.friend_profile_id);
            }
        }
        self.visivel = chat;
        if !painel {
            self.menu_status = false;
        }
    }

    pub(super) fn total_nao_lidas(&self) -> u32 {
        self.nao_lidas
            .values()
            .copied()
            .fold(0, u32::saturating_add)
    }
}

impl Launcher {
    pub(super) fn fechar_menu_social(&mut self, cx: &mut Context<Self>) -> bool {
        if std::mem::take(&mut self.social_dome.menu_status) {
            cx.notify();
            return true;
        }
        false
    }

    pub(super) fn carregar_sessao_social(&mut self, cx: &mut Context<Self>) {
        let servico = self.social_dome.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.perfil_salvo().await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| match resultado {
                Ok(Some(perfil))
                    if tela.social_dome.perfil.is_none() && !tela.contas_sendo_removidas() =>
                {
                    tela.receber_perfil_social(perfil, cx)
                }
                Err(erro) if tela.social_dome.perfil.is_none() => {
                    tela.social_dome.erro = Some(erro);
                    cx.notify();
                }
                _ => {}
            });
        })
        .detach();

        cx.spawn(async move |tela, cx| loop {
            cx.background_executor().timer(Duration::from_secs(8)).await;
            let Ok(()) = tela.update(cx, |tela, cx| {
                if tela.social_dome.perfil_no_canal.is_some()
                    && !tela.social_dome.conectado_tempo_real
                {
                    tela.carregar_amigos(cx);
                    tela.carregar_conversa(cx);
                }
                if tela.social_dome.perfil_no_canal.is_some()
                    && (!tela.social_dome.conectado_tempo_real
                        || tela.social_dome.transferencias.recuperacao_pendente())
                {
                    tela.carregar_transferencias(cx);
                }
            }) else {
                break;
            };
        })
        .detach();
    }

    pub(super) fn autenticar_social(&mut self, conta: MinecraftAccount, cx: &mut Context<Self>) {
        if self.social_dome.conectando || self.contas_sendo_removidas() {
            return;
        }
        self.social_dome.erro = None;
        self.social_dome.conectando = true;
        let servico = self.social_dome.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.autenticar(conta).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.social_dome.conectando = false;
                match resultado {
                    Ok(perfil) if !tela.contas_sendo_removidas() => {
                        tela.receber_perfil_social(perfil, cx)
                    }
                    Ok(_) => {}
                    Err(erro) => tela.social_dome.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn limpar_sessao_social_tela(&mut self, cx: &mut Context<Self>) {
        self.social_dome.perfil = None;
        self.sincronizar_canal_social(cx);
        self.social_dome.conversa = None;
        self.social_dome.amigos = None;
        self.social_dome.erro = None;
        self.atualizar_sessao_projetos(cx);
        self.carregar_favoritos(cx);
        cx.notify();
    }

    pub(super) fn receber_link_compartilhamento(
        &mut self,
        convite: String,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.social_dome
            .convite_compartilhado
            .update(cx, |campo, cx| {
                campo.set_value(convite, janela, cx);
            });
        if self.social_dome.perfil.is_some() {
            self.abrir_compartilhamentos(cx);
        } else {
            self.social_dome.abrir_convite_na_sessao = true;
            self.social = true;
            cx.notify();
        }
    }

    fn receber_perfil_social(&mut self, perfil: PerfilSocialLauncherApi, cx: &mut Context<Self>) {
        self.social_dome.perfil = Some(perfil);
        self.sincronizar_canal_social(cx);
        self.atualizar_sessao_projetos(cx);
        self.carregar_favoritos(cx);
        self.social_dome.erro = None;
        self.carregar_amigos(cx);
        self.carregar_transferencias(cx);
        if std::mem::take(&mut self.social_dome.abrir_convite_na_sessao) {
            self.abrir_compartilhamentos(cx);
        } else {
            self.carregar_compartilhamentos(cx);
        }
        if self.pagina == Pagina::Perfil(None) {
            self.carregar_perfil(cx);
        }
        cx.notify();
    }

    pub(super) fn iniciar_social(&mut self, cx: &mut Context<Self>) {
        if let Some(conta) = self
            .estado
            .as_ref()
            .and_then(crate::auth::check_auth_status)
        {
            self.autenticar_social(conta, cx);
        } else {
            self.iniciar_login(cx);
        }
    }

    pub(super) fn abrir_perfil(&mut self, perfil_id: Option<String>, cx: &mut Context<Self>) {
        self.social = false;
        let destino = perfil_id.filter(|id| {
            self.social_dome
                .perfil
                .as_ref()
                .is_none_or(|p| p.perfil_id != *id)
        });
        self.navegar(Pagina::Perfil(destino), cx);
    }

    pub(super) fn carregar_amigos(&mut self, cx: &mut Context<Self>) {
        let painel = &mut self.social_dome;
        let Some(perfil) = painel.perfil_no_canal.clone() else {
            return;
        };
        if painel.consultando {
            painel.recarregar_amigos = true;
            return;
        }
        painel.consultando = true;
        let geracao = painel.geracao;
        let servico = painel.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            api::get_launcher_friends(api_publica(), servico.token_para_perfil(&perfil).await?)
                .await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.social_dome;
                if painel.geracao != geracao {
                    return;
                }
                painel.consultando = false;
                match resultado {
                    Ok(amigos) => {
                        if let Some(conversa) = &mut painel.conversa {
                            let nome = &conversa.amigo.friend_profile_id;
                            if let Some(atual) = amigos
                                .amigos
                                .iter()
                                .find(|amigo| &amigo.friend_profile_id == nome)
                            {
                                conversa.amigo = atual.clone();
                            } else {
                                painel.conversa = None;
                            }
                        }
                        if let Some(anteriores) = &painel.amigos {
                            for anterior in &anteriores.amigos {
                                let id = &anterior.friend_profile_id;
                                if !amigos
                                    .amigos
                                    .iter()
                                    .any(|amigo| &amigo.friend_profile_id == id)
                                {
                                    painel.persistencia_nao_lidas.ler(id);
                                }
                            }
                        }
                        let antes = painel
                            .amigos
                            .as_ref()
                            .map_or(0, |a| a.pendentes_recebidas.len());
                        let novos = amigos.pendentes_recebidas.len();
                        if novos != 0 && novos != antes {
                            painel.lista.abrir_pedidos();
                        }
                        painel.amigos = Some(amigos);
                    }
                    Err(erro) if painel.amigos.is_none() => painel.erro = Some(erro),
                    Err(_) => {}
                }
                if std::mem::take(&mut painel.recarregar_amigos) {
                    tela.carregar_amigos(cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn alterar_amizade(&mut self, acao: Amizade, cx: &mut Context<Self>) {
        self.executar_amizade(acao, None, cx);
    }

    pub(super) fn amizade_pelo_perfil(&mut self, acao: Amizade, cx: &mut Context<Self>) {
        self.perfil_tela.retorno = None;
        let sucesso = match acao {
            Amizade::Responder(..) => "Solicitação aceita.",
            _ => "Solicitação enviada.",
        };
        self.executar_amizade(acao, Some((self.perfil_tela.geracao, sucesso)), cx);
    }

    fn executar_amizade(
        &mut self,
        acao: Amizade,
        origem: Option<(u64, &'static str)>,
        cx: &mut Context<Self>,
    ) {
        let painel = &mut self.social_dome;
        let Some(perfil) = painel.perfil_no_canal.clone() else {
            return;
        };
        if painel.operando {
            return;
        }
        painel.operando = true;
        painel.erro = None;
        let geracao = painel.geracao;
        let servico = painel.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            let token = servico.token_para_perfil(&perfil).await?;
            let base = api_publica();
            match acao {
                Amizade::Enviar(handle) => api::send_launcher_friend_request_by_handle(
                    base,
                    token,
                    api::PayloadSolicitarAmizadeHandleLauncherApi { handle },
                )
                .await
                .map(|_| ()),
                Amizade::Responder(id, decisao) => {
                    api::respond_launcher_friend_request(base, token, id, decisao.into()).await
                }
                Amizade::Cancelar(id) => api::cancel_launcher_friend_request(base, token, id).await,
                Amizade::Remover(id) => api::remove_launcher_friend(base, token, id).await,
            }
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                if tela.social_dome.geracao != geracao {
                    return;
                }
                tela.social_dome.operando = false;
                if let Some((_, mensagem)) =
                    origem.filter(|(pagina, _)| *pagina == tela.perfil_tela.geracao)
                {
                    tela.perfil_tela.retorno = Some(resultado.clone().map(|_| mensagem));
                }
                match resultado {
                    Ok(()) => tela.carregar_amigos(cx),
                    Err(erro) if origem.is_none() => tela.social_dome.erro = Some(erro),
                    Err(_) => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn abrir_conversa(
        &mut self,
        amigo: AmigoLauncherApi,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mesma =
            self.social_dome.conversa.as_ref().is_some_and(|conversa| {
                conversa.amigo.friend_profile_id == amigo.friend_profile_id
            });
        self.social_dome.mensagem.update(cx, |campo, cx| {
            if !mesma {
                campo.set_value("", janela, cx);
                campo.set_placeholder(format!("Mensagem para {}", amigo.nome), janela, cx);
            }
            campo.focus(janela, cx);
        });
        if mesma {
            return;
        }
        self.social_dome.proxima_conversa += 1;
        self.social_dome
            .persistencia_nao_lidas
            .ler(&amigo.friend_profile_id);
        self.social_dome.conversa = Some(Conversa {
            numero: self.social_dome.proxima_conversa,
            carregando: false,
            recarregar: false,
            amigo,
            mensagens: Vec::new(),
            enviando: false,
            erro: None,
        });
        self.carregar_conversa(cx);
        cx.notify();
    }

    fn carregar_conversa(&mut self, cx: &mut Context<Self>) {
        let painel = &mut self.social_dome;
        let Some(perfil) = painel.perfil_no_canal.clone() else {
            return;
        };
        let Some(conversa) = &mut painel.conversa else {
            return;
        };
        if conversa.carregando {
            conversa.recarregar = true;
            return;
        }
        conversa.carregando = true;
        let numero = conversa.numero;
        let destino = conversa.amigo.friend_profile_id.clone();
        let servico = painel.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            api::get_launcher_chat_messages(
                api_publica(),
                servico.token_para_perfil(&perfil).await?,
                destino,
                Some(80),
            )
            .await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let Some(conversa) = tela
                    .social_dome
                    .conversa
                    .as_mut()
                    .filter(|c| c.numero == numero)
                else {
                    return;
                };
                conversa.carregando = false;
                match resultado {
                    Ok(resposta) => {
                        for mensagem in resposta.mensagens {
                            acrescentar_mensagem(&mut conversa.mensagens, mensagem);
                        }
                        if !conversa.enviando {
                            conversa.erro = None;
                        }
                    }
                    Err(erro) if conversa.mensagens.is_empty() => conversa.erro = Some(erro),
                    Err(_) => {}
                }
                if std::mem::take(&mut conversa.recarregar) {
                    tela.carregar_conversa(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn enviar_mensagem(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(perfil) = self.social_dome.perfil_no_canal.clone() else {
            return;
        };
        let Some(conversa) = &mut self.social_dome.conversa else {
            return;
        };
        let conteudo = self.social_dome.mensagem.read(cx).value().trim().to_owned();
        if conversa.enviando || conteudo.is_empty() {
            return;
        }

        conversa.enviando = true;
        conversa.erro = None;
        let numero = conversa.numero;
        let payload = api::PayloadEnviarMensagemChatLauncherApi {
            para_perfil_id: conversa.amigo.friend_profile_id.clone(),
            conteudo: conteudo.clone(),
        };
        let servico = self.social_dome.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            api::send_launcher_chat_message(
                api_publica(),
                servico.token_para_perfil(&perfil).await?,
                payload,
            )
            .await
        });
        cx.spawn_in(janela, async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = cx.update(|janela, cx| {
                tela.update(cx, |tela, cx| {
                    if let Some(conversa) = tela
                        .social_dome
                        .conversa
                        .as_mut()
                        .filter(|conversa| conversa.numero == numero)
                    {
                        conversa.enviando = false;
                        match resultado {
                            Ok(mensagem) => {
                                acrescentar_mensagem(&mut conversa.mensagens, mensagem);
                                if tela.social_dome.mensagem.read(cx).value().trim() == conteudo {
                                    tela.social_dome
                                        .mensagem
                                        .update(cx, |campo, cx| campo.set_value("", janela, cx));
                                }
                            }
                            Err(erro) => conversa.erro = Some(erro),
                        }
                        cx.notify();
                    }
                })
            });
        })
        .detach();
        cx.notify();
    }

    fn definir_status_social(&mut self, status: Status, cx: &mut Context<Self>) {
        let painel = &mut self.social_dome;
        if painel.operando {
            return;
        }
        let Some(perfil) = painel.perfil.as_ref() else {
            return;
        };
        let id = perfil.perfil_id.clone();
        let manual = if status == Status::Ausente
            || (status == Status::Invisivel && perfil.status.as_deref() == Some("ausente"))
        {
            "ausente"
        } else {
            "online"
        };
        let payload = api::PayloadStatusSocialLauncherApi {
            status_manual: Some(manual.into()),
            aparecer_offline: Some(status == Status::Invisivel),
        };
        painel.menu_status = false;
        painel.erro = None;
        painel.operando = true;
        let geracao = painel.geracao;
        let servico = painel.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            let resposta = api::set_launcher_social_status(
                api_publica(),
                servico.token_para_perfil(&id).await?,
                payload,
            )
            .await?;
            let perfil = resposta
                .perfil
                .ok_or("A Dome não retornou o perfil atualizado.")?;
            servico.atualizar_perfil(perfil.clone()).await?;
            Ok::<_, String>(perfil)
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                if tela.social_dome.geracao != geracao {
                    return;
                }
                tela.social_dome.operando = false;
                match resultado {
                    Ok(perfil) => tela.social_dome.perfil = Some(perfil),
                    Err(erro) => tela.social_dome.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn vincular_discord(&mut self, cx: &mut Context<Self>) {
        if self.social_dome.operando || self.contas_sendo_removidas() {
            return;
        }
        self.social_dome.operando = true;
        let servico = self.social_dome.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.conectar_discord().await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                tela.social_dome.operando = false;
                match resultado {
                    Ok(perfil) if !tela.contas_sendo_removidas() => {
                        tela.receber_perfil_social(perfil, cx)
                    }
                    Ok(_) => {}
                    Err(erro) => tela.mostrar_erro(erro, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn painel_social(
        &self,
        pequeno: bool,
        largura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let recolhido = !pequeno && largura <= px(72.) && !self.social;
        let painel = div()
            .w(px(if recolhido { 72. } else { 340. }))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(0x101010))
            .border_l_1()
            .border_color(rgba(0xffffff14))
            .p(px(14.))
            .flex()
            .flex_col()
            .gap_3()
            .absolute()
            .top_0()
            .left_0();
        let container = div()
            .absolute()
            .right_0()
            .top_0()
            .bottom_0()
            .occlude()
            .w(largura)
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .bg(rgb(0x101010));
        let abrir = botao_social("Expandir painel social", "chevronEsquerda").on_click(
            cx.listener(|tela, _, _, cx| {
                tela.social = true;
                cx.notify();
            }),
        );
        if recolhido {
            return container.child(
                painel
                    .right_0()
                    .left_auto()
                    .child(self.social_recolhido(cx))
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .border_t_1()
                            .border_color(rgba(0xffffff12))
                            .pt_3()
                            .child(abrir),
                    ),
            );
        }
        container.child(
            painel
                .child(self.identidade_social(cx))
                .child(self.lista_amigos(cx))
                .children(self.social_dome.erro.clone().map(erro_social))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .border_t_1()
                        .border_color(rgba(0xffffff12))
                        .pt_3()
                        .child(
                            botao_social(
                                if pequeno {
                                    "Fechar Social"
                                } else {
                                    "Recolher painel social"
                                },
                                "chevronDireita",
                            )
                            .on_click(cx.listener(
                                move |tela, _, _, cx| {
                                    tela.social = false;
                                    cx.notify();
                                },
                            )),
                        ),
                ),
        )
    }

    fn social_recolhido(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let perfil = self.social_dome.perfil.as_ref();
        let avatar = perfil.and_then(|p| {
            let fallback = self.avatar_social_url(p, true, 64);
            amigos::imagem_social(p.avatar_perfil_url.as_deref().or(fallback.as_deref()), 32.)
        });
        let conta = div()
            .id("abrir-social-perfil")
            .relative()
            .size(px(40.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x151515))
            .border_1()
            .border_color(rgba(0xffffff1a))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .when(avatar.is_none(), |d| d.child(icone("pessoa", 17.)))
            .children(avatar)
            .children(perfil.map(|p| {
                div()
                    .absolute()
                    .right(px(-4.))
                    .bottom(px(-4.))
                    .size(px(16.))
                    .rounded_full()
                    .bg(rgb(0x101010))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(indicador_status(self.estado_de_presenca(p)).size(px(12.)))
            }))
            .on_click(cx.listener(|tela, _, _, cx| {
                tela.social = true;
                cx.notify();
            }));
        let mut coluna = div()
            .w_full()
            .min_h_0()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .child(conta);
        if perfil.is_some() {
            let (online, offline): (Vec<_>, Vec<_>) = self
                .amigos_filtrados(cx)
                .partition(|a| amigos::status_amigo(a) != Status::Invisivel);
            for (status, grupo) in [(Status::Disponivel, online), (Status::Invisivel, offline)] {
                if grupo.is_empty() {
                    continue;
                }
                let restantes = grupo.len().saturating_sub(4);
                coluna = coluna.child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .border_t_1()
                        .border_color(rgba(0xffffff12))
                        .pt_3()
                        .child(indicador_status(status).size(px(12.)))
                        .children(grupo.into_iter().take(4).map(|amigo| {
                            let conversa = amigo.clone();
                            let nome = amigo.nome.clone();
                            div()
                                .id(id("social-recolhido", &amigo.friend_profile_id))
                                .size(px(40.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .border_1()
                                .border_color(rgba(0xffffff12))
                                .bg(rgba(0xffffff05))
                                .cursor_pointer()
                                .focusable()
                                .tab_stop(true)
                                .hover(|d| d.border_color(rgba(0xffffff33)).bg(rgba(0xffffff0d)))
                                .tooltip(move |janela, cx| {
                                    gpui_component::tooltip::Tooltip::new(nome.clone())
                                        .build(janela, cx)
                                })
                                .child(amigos::avatar_amigo(amigo, 32.))
                                .on_click(cx.listener(move |tela, _, janela, cx| {
                                    tela.abrir_conversa(conversa.clone(), janela, cx)
                                }))
                        }))
                        .when(restantes > 0, |d| {
                            d.child(
                                div()
                                    .text_size(px(8.))
                                    .font_weight(FontWeight::BLACK)
                                    .text_color(rgba(0xffffff4d))
                                    .child(format!("+{restantes}")),
                            )
                        }),
                );
            }
        }
        super::rolagem::suave("social-recolhido", coluna)
    }

    fn identidade_social(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cartao = painel().p_3().bg(rgb(0x151515));
        if let Some(perfil) = &self.social_dome.perfil {
            let estado = self.estado_de_presenca(perfil);
            let aberto = self.social_dome.menu_status;
            let fallback = self.avatar_social_url(perfil, true, 64);
            let avatar = amigos::imagem_social(
                perfil.avatar_perfil_url.as_deref().or(fallback.as_deref()),
                46.,
            );
            return cartao
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .size(px(48.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgb(0x101112))
                        .border_1()
                        .border_color(rgba(0xffffff26))
                        .text_xs()
                        .font_weight(FontWeight::BLACK)
                        .text_color(rgba(0xffffffb3))
                        .when(avatar.is_none(), |celula| {
                            celula.child(amigos::iniciais(&perfil.nome_social))
                        })
                        .children(avatar),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .id("alterar-status")
                                .relative()
                                .flex()
                                .min_w_0()
                                .items_center()
                                .gap_2()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(17.))
                                .child(div().min_w_0().truncate().child(nomes::nome_social(
                                    &perfil.nome_social,
                                    cx,
                                    FontWeight::SEMIBOLD,
                                    rgb(0xffffff),
                                )))
                                .child(indicador_status(estado))
                                .child(
                                    div()
                                        .text_color(rgba(0xffffff55))
                                        .child(icone("chevronBaixo", 10.)),
                                )
                                .cursor_pointer()
                                .focusable()
                                .tab_stop(true)
                                .on_click(cx.listener(|tela, _, _, cx| {
                                    if !tela.social_dome.operando {
                                        tela.social_dome.menu_status =
                                            !tela.social_dome.menu_status;
                                        cx.notify();
                                    }
                                }))
                                .when(aberto, |gatilho| {
                                    gatilho
                                        .on_mouse_down_out(cx.listener(|tela, _, _, cx| {
                                            tela.social_dome.menu_status = false;
                                            cx.notify();
                                        }))
                                        .child(self.menu_presenca(estado, cx))
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgba(0xffffff7f))
                                .child(format!("@{}", perfil.handle)),
                        ),
                )
                .child(
                    botao_social("Abrir meu perfil", "lapis")
                        .size(px(32.))
                        .on_click(cx.listener(|tela, _, _, cx| tela.abrir_perfil(None, cx))),
                );
        }
        let carregando = self.social_dome.conectando || self.login_em_andamento();
        cartao
            .child(
                base_acao(
                    "login-social",
                    if carregando {
                        "Autenticando..."
                    } else {
                        "INICIAR LOGIN"
                    },
                    "login",
                )
                .w_full()
                .rounded(px(12.))
                .py_3()
                .bg(rgb(0xffffff))
                .text_color(rgb(0x101010))
                .hover(|d| d.bg(rgb(0xe5e5e5)))
                .when(!carregando, |d| {
                    d.on_click(cx.listener(|tela, _, _, cx| tela.iniciar_social(cx)))
                })
                .when(carregando, |d| d.cursor_default().opacity(0.7)),
            )
            .child(
                div()
                    .mt_2()
                    .text_xs()
                    .text_color(rgba(0xffffff8c))
                    .child("Entre com a Microsoft para ativar seu perfil e os recursos sociais."),
            )
    }

    fn estado_de_presenca(&self, perfil: &PerfilSocialLauncherApi) -> Status {
        if perfil.aparecer_offline == Some(true) {
            Status::Invisivel
        } else if perfil.status.as_deref() == Some("ausente") {
            Status::Ausente
        } else {
            Status::Disponivel
        }
    }

    fn menu_presenca(&self, selecionado: Status, cx: &mut Context<Self>) -> impl IntoElement {
        gpui::deferred(
            painel()
                .absolute()
                .left_0()
                .top_full()
                .mt_2()
                .w(px(144.))
                .bg(rgb(0x101010))
                .occlude()
                .p_1()
                .children(Status::OPCOES.into_iter().map(|(rotulo, estado)| {
                    div()
                        .id(rotulo)
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1p5()
                        .text_size(px(10.))
                        .line_height(px(14.))
                        .text_color(rgba(0xffffff8c))
                        .cursor_pointer()
                        .focusable()
                        .tab_stop(true)
                        .hover(|b| b.bg(rgba(0xffffff0a)).text_color(rgb(0xffffff)))
                        .when(estado == selecionado, |b| {
                            b.bg(rgba(0xffffff12)).text_color(rgb(0xffffff))
                        })
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            cx.stop_propagation();
                            tela.definir_status_social(estado, cx);
                        }))
                        .child(indicador_status(estado))
                        .child(rotulo)
                })),
        )
        .with_priority(1)
    }
}

fn id(acao: &str, destino: &str) -> SharedString {
    format!("{acao}-{destino}").into()
}

fn indicador_status(estado: Status) -> Div {
    div()
        .size(px(9.))
        .flex_shrink_0()
        .rounded_full()
        .when(estado == Status::Invisivel, |d| {
            d.border_2().border_color(rgb(estado.cor()))
        })
        .when(estado != Status::Invisivel, |d| d.bg(rgb(estado.cor())))
}

pub(super) fn contagem_nao_lidas(total: u32) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(16.))
        .h(px(16.))
        .px_1()
        .text_size(px(9.))
        .font_weight(FontWeight::BLACK)
        .bg(rgb(0x34d399))
        .text_color(rgb(0x07120d))
        .child(if total > 99 {
            "99+".to_owned()
        } else {
            total.to_string()
        })
}

fn erro_social(erro: String) -> Div {
    div().text_xs().text_color(rgb(0xfca5a5)).child(erro)
}

fn acrescentar_mensagem(
    mensagens: &mut Vec<MensagemChatLauncherApi>,
    mensagem: MensagemChatLauncherApi,
) -> bool {
    if mensagens
        .iter()
        .any(|existente| existente.id == mensagem.id)
    {
        return false;
    }
    let indice = mensagens.partition_point(|existente| existente.criado_em <= mensagem.criado_em);
    mensagens.insert(indice, mensagem);
    true
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn mescla_mensagem_ao_vivo_e_historico_sem_repetir_nem_inverter() {
        let primeira = MensagemChatLauncherApi {
            id: "1".into(),
            de_perfil_id: "amigo".into(),
            para_perfil_id: "local".into(),
            conteudo: "Mensagem do histórico".into(),
            criado_em: "2026-12-05T06:00:00.000Z".into(),
        };
        let segunda = MensagemChatLauncherApi {
            id: "2".into(),
            conteudo: "Mensagem recebida ao vivo".into(),
            criado_em: "2026-12-05T06:00:01.000Z".into(),
            ..primeira.clone()
        };
        let mut mensagens = Vec::new();

        assert!(acrescentar_mensagem(&mut mensagens, segunda.clone()));
        assert!(acrescentar_mensagem(&mut mensagens, primeira));
        assert!(!acrescentar_mensagem(&mut mensagens, segunda));
        assert_eq!(
            mensagens
                .iter()
                .map(|mensagem| mensagem.id.as_str())
                .collect::<Vec<_>>(),
            ["1", "2"]
        );
    }
}

#[cfg(test)]
mod testes_amizade {
    use super::*;
    #[test]
    fn busca_e_perfil_respeitam_a_direcao_do_pedido() {
        let lista: RespostaAmigosLauncherApi = serde_json::from_value(serde_json::json!({
            "pendentesRecebidas": [{"id":"pedido","dePerfilId":"a","deNome":"Ana","criadoEm":"hoje"}],
            "pendentesEnviadas": [{"id":"outro","paraPerfilId":"b","paraNome":"Bia","criadoEm":"hoje"}]
        })).unwrap();
        assert!(
            matches!(Amizade::para_perfil(&lista,"a","ana"),Some(Amizade::Responder(id,"aceitar")) if id=="pedido")
        );
        assert!(Amizade::para_perfil(&lista, "b", "bia").is_none());
        assert!(
            matches!(Amizade::para_perfil(&lista,"c","caio"),Some(Amizade::Enviar(h)) if h=="caio")
        );
    }
}
