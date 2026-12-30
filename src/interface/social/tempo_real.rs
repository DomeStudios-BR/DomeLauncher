use gpui::Context;
use tokio::sync::mpsc;

use crate::{
    comandos::{modpacks, social_launcher::AtividadeSocialLauncherApi},
    social_tempo_real::{Evento, EventoSocial},
};

use super::{acrescentar_mensagem, Launcher, MensagemChatLauncherApi};

impl Launcher {
    pub(in crate::interface) fn assinar_social_tempo_real(
        &self,
        mut eventos: mpsc::Receiver<EventoSocial>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |tela, cx| {
            while let Some(evento) = eventos.recv().await {
                if tela
                    .update(cx, |tela, cx| tela.receber_evento_social(evento, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub(in crate::interface) fn sincronizar_canal_social(&mut self, cx: &mut Context<Self>) {
        let perfil = if self.contas_sendo_removidas() {
            None
        } else {
            self.social_dome
                .perfil
                .as_ref()
                .map(|perfil| perfil.perfil_id.clone())
        };
        if perfil != self.social_dome.perfil_no_canal {
            let painel = &mut self.social_dome;
            painel.perfil_no_canal.clone_from(&perfil);
            painel.geracao += 1;
            painel.conectado_tempo_real = false;
            painel.consultando = false;
            painel.recarregar_amigos = false;
            painel.operando = false;
            painel.menu_status = false;
            painel.lista = super::lista::ListaSocial::default();
            painel.instalacao_atividade.cancelar();
            painel.instalacao_atividade = super::atividade::Instalacao::default();
            painel.compartilhamentos.cancelar();
            painel.compartilhamentos = super::compartilhamentos::Compartilhamentos::default();
            painel.transferencias.cancelar_locais();
            painel.transferencias = super::transferencias::Transferencias::default();
            painel.amigos = None;
            painel.conversa = None;
            painel.nao_lidas.clear();
            painel
                .persistencia_nao_lidas
                .ativar(perfil.clone(), painel.geracao);
            painel.mensagens_recentes.clear();
            painel.instancia_na_atividade = None;
            painel
                .canal
                .atualizar_atividade(AtividadeSocialLauncherApi::launcher());
            self.atualizar_atividade_social(cx);
        }
        self.social_dome
            .canal
            .atualizar_sessao(perfil.as_deref(), self.social_dome.geracao);
    }

    fn receber_evento_social(&mut self, mensagem: EventoSocial, cx: &mut Context<Self>) {
        if self.social_dome.geracao != mensagem.geracao
            || self.social_dome.perfil_no_canal.is_none()
        {
            return;
        }
        match mensagem.evento {
            Evento::Conectado => {
                self.social_dome.conectado_tempo_real = true;
                self.carregar_amigos(cx);
                self.carregar_conversa(cx);
                self.carregar_transferencias(cx);
                self.carregar_compartilhamentos(cx);
            }
            Evento::Desconectado => {
                self.social_dome.conectado_tempo_real = false;
            }
            Evento::Amigos => self.carregar_amigos(cx),
            Evento::Mensagem(mensagem) => self.receber_mensagem_tempo_real(mensagem),
            Evento::Compartilhamentos => self.carregar_compartilhamentos(cx),
            Evento::Transferencias => self.carregar_transferencias(cx),
            Evento::FalhaTransferencia(falha) => {
                self.falha_transferencia(falha);
                self.carregar_transferencias(cx);
            }
        }
        cx.notify();
    }

    fn receber_mensagem_tempo_real(&mut self, mensagem: MensagemChatLauncherApi) {
        let painel = &mut self.social_dome;
        let Some(meu_perfil) = painel.perfil_no_canal.as_ref() else {
            return;
        };
        let propria = &mensagem.de_perfil_id == meu_perfil;
        let outro = if propria {
            mensagem.para_perfil_id.clone()
        } else if &mensagem.para_perfil_id == meu_perfil {
            mensagem.de_perfil_id.clone()
        } else {
            return;
        };
        if painel.mensagens_recentes.contains(&mensagem.id) {
            return;
        }
        if painel.mensagens_recentes.len() >= 1024 {
            painel.mensagens_recentes.pop_front();
        }
        painel.mensagens_recentes.push_back(mensagem.id.clone());
        let nova = if let Some(conversa) = painel
            .conversa
            .as_mut()
            .filter(|c| c.amigo.friend_profile_id == outro)
        {
            let nova = acrescentar_mensagem(&mut conversa.mensagens, mensagem);
            if painel.visivel {
                return;
            }
            nova
        } else {
            true
        };
        if !propria && nova {
            painel.persistencia_nao_lidas.receber(outro);
        }
    }

    pub(in crate::interface) fn atualizar_atividade_social(&mut self, cx: &mut Context<Self>) {
        if self.social_dome.perfil_no_canal.is_none() {
            return;
        }
        let instancia = self.instancia_em_execucao().cloned();
        let chave = instancia.as_ref().map(|i| {
            (
                i.id.clone(),
                self.servidores_em_execucao.get(&i.id).cloned(),
                self.social_dome
                    .compartilhamentos
                    .publico(&i.id)
                    .map(str::to_owned),
            )
        });
        if self.social_dome.instancia_na_atividade == chave {
            return;
        }
        self.social_dome.instancia_na_atividade.clone_from(&chave);
        let Some(instancia) = instancia else {
            self.social_dome
                .canal
                .atualizar_atividade(AtividadeSocialLauncherApi::launcher());
            return;
        };
        let atividade = AtividadeSocialLauncherApi {
            tipo: "instancia_personalizada".into(),
            instancia_id: Some(instancia.id.clone()),
            instancia_nome: Some(instancia.name.clone()),
            servidor: chave.as_ref().and_then(|(_, servidor, _)| servidor.clone()),
            compartilhamento_id: chave.as_ref().and_then(|(_, _, id)| id.clone()),
            publica_amigos: Some(chave.as_ref().is_some_and(|(_, _, id)| id.is_some())),
            icone_url: imagem_publica(instancia.icon.as_deref()),
            versao_minecraft: Some(instancia.version),
            loader: Some(
                instancia
                    .loader_type
                    .as_deref()
                    .unwrap_or(&instancia.mc_type)
                    .to_ascii_lowercase(),
            ),
            ..Default::default()
        };
        self.social_dome
            .canal
            .atualizar_atividade(atividade.clone());
        if atividade.compartilhamento_id.is_some() {
            return;
        }
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let geracao = self.social_dome.geracao;
        let tarefa = self
            .runtime
            .spawn(async move { modpacks::get_modpack_info(&estado, instancia.id, None).await });
        cx.spawn(async move |tela, cx| {
            let Ok(Ok(Some(modpack))) = tarefa.await else {
                return;
            };
            if modpack.modificado || modpack.project_id.is_empty() || modpack.version_id.is_empty()
            {
                return;
            }
            let _ = tela.update(cx, |tela, _| {
                if tela.social_dome.instancia_na_atividade != chave
                    || tela.social_dome.geracao != geracao
                {
                    return;
                }
                tela.social_dome
                    .canal
                    .atualizar_atividade(AtividadeSocialLauncherApi {
                        tipo: "modpack_exato".into(),
                        source: Some(modpack.source),
                        project_id: Some(modpack.project_id),
                        version_id: Some(modpack.version_id),
                        file_id: modpack.file_id,
                        modpack_nome: Some(modpack.name),
                        icone_url: imagem_publica(modpack.icon.as_deref()).or(atividade.icone_url),
                        ..atividade
                    });
            });
        })
        .detach();
    }
}

fn imagem_publica(valor: Option<&str>) -> Option<String> {
    let url = url::Url::parse(valor?).ok()?;
    (url.scheme() == "https").then(|| url.into())
}
