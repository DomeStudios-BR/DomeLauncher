use std::sync::Arc;

use gpui::{Context, Image, PathPromptOptions, Window};

use crate::comandos::social_launcher as api;
use crate::dome_social::api_publica;
use crate::launcher::Instance;

use super::{midia, ordem, Launcher, Pagina, PerfilSocialLauncherApi};

#[derive(Clone, Copy)]
pub(super) enum AlvoImagem {
    Avatar,
    Banner,
}

impl AlvoImagem {
    fn titulo(self) -> &'static str {
        match self {
            Self::Avatar => "Escolher imagem de perfil",
            Self::Banner => "Escolher banner",
        }
    }
}

#[derive(Default)]
pub(super) struct Midia {
    pub(super) url: Option<String>,
    pub(super) previa: Option<Arc<Image>>,
}

pub(super) struct Edicao {
    pub(super) avatar: Midia,
    pub(super) banner: Midia,
    pub(super) emblemas: Vec<String>,
    pub(super) instancias: Vec<String>,
    pub(super) escolhidas: Vec<String>,
    pub(super) ordem: ordem::Ordem,
    pub(super) carregando_imagem: bool,
    pub(super) salvando: bool,
}

impl Edicao {
    fn nova(
        perfil: &PerfilSocialLauncherApi,
        avatar: Option<Arc<Image>>,
        banner: Option<Arc<Image>>,
        ordem: ordem::Ordem,
    ) -> Self {
        Self {
            avatar: Midia {
                url: perfil.avatar_perfil_url.clone(),
                previa: avatar,
            },
            banner: Midia {
                url: perfil.banner_perfil_url.clone(),
                previa: banner,
            },
            emblemas: perfil
                .emblemas_exibidos
                .iter()
                .take(4)
                .map(|e| e.emblema_id.clone())
                .collect(),
            instancias: perfil
                .instancias_favoritas
                .iter()
                .take(3)
                .map(|i| i.id.clone())
                .collect(),
            escolhidas: perfil
                .capturas_favoritas
                .iter()
                .take(3)
                .map(|c| c.id.clone())
                .collect(),
            ordem,
            carregando_imagem: false,
            salvando: false,
        }
    }

    fn imagem(&mut self, alvo: AlvoImagem) -> &mut Midia {
        match alvo {
            AlvoImagem::Avatar => &mut self.avatar,
            AlvoImagem::Banner => &mut self.banner,
        }
    }

    pub(super) fn alternar(lista: &mut Vec<String>, id: &str, limite: usize) {
        if let Some(indice) = lista.iter().position(|atual| atual == id) {
            lista.remove(indice);
        } else if lista.len() < limite {
            lista.push(id.into());
        }
    }
}

impl Launcher {
    pub(super) fn editar_apresentacao_perfil(
        &mut self,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pagina != Pagina::Perfil(None) || self.contas_sendo_removidas() {
            return;
        }
        let painel = &mut self.perfil_tela;
        let Some(perfil) = painel.dados.as_ref() else {
            return;
        };
        if painel.edicao.is_some() {
            return;
        }
        painel.versao_edicao += 1;
        painel.aba = super::Aba::Geral;
        painel.erro_edicao = None;
        painel.bio.update(cx, |campo, cx| {
            campo.set_value(perfil.bio.clone(), janela, cx)
        });
        painel.edicao = Some(Edicao::nova(
            perfil,
            painel.avatar.clone(),
            painel.banner.clone(),
            painel.ordem,
        ));
        self.carregar_catalogo_capturas(cx);
    }

    pub(in crate::interface) fn fechar_edicao_perfil(&mut self, cx: &mut Context<Self>) -> bool {
        let painel = &mut self.perfil_tela;
        if painel.edicao.as_ref().is_some_and(|edicao| edicao.salvando) {
            return true;
        }
        if painel.edicao.take().is_some() {
            painel.versao_edicao += 1;
            painel.erro_edicao = None;
            cx.notify();
            return true;
        }
        false
    }

    pub(super) fn remover_imagem_perfil(&mut self, alvo: AlvoImagem, cx: &mut Context<Self>) {
        if let Some(edicao) = &mut self.perfil_tela.edicao {
            if !edicao.salvando && !edicao.carregando_imagem {
                *edicao.imagem(alvo) = Midia::default();
                cx.notify();
            }
        }
    }

    pub(super) fn escolher_imagem_perfil(&mut self, alvo: AlvoImagem, cx: &mut Context<Self>) {
        let painel = &mut self.perfil_tela;
        let Some(edicao) = &mut painel.edicao else {
            return;
        };
        if edicao.salvando || edicao.carregando_imagem {
            return;
        }
        edicao.carregando_imagem = true;
        painel.erro_edicao = None;
        let versao = painel.versao_edicao;
        let selecionar = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(alvo.titulo().into()),
        });
        let runtime = self.runtime.clone();
        cx.spawn(async move |tela, cx| {
            let caminho = selecionar
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resposta| resposta.map_err(|erro| erro.to_string()));
            let resultado = match caminho {
                Ok(Some(arquivos)) if !arquivos.is_empty() => {
                    let arquivo = arquivos.into_iter().next().unwrap();
                    runtime
                        .spawn_blocking(move || midia::ler_imagem(&arquivo, midia::LIMITE_MIDIA))
                        .await
                        .map_err(|erro| erro.to_string())
                        .and_then(|resposta| resposta)
                        .map(Some)
                }
                Ok(_) => Ok(None),
                Err(erro) => Err(erro),
            };
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.perfil_tela;
                if painel.versao_edicao != versao {
                    return;
                }
                let Some(edicao) = &mut painel.edicao else {
                    return;
                };
                edicao.carregando_imagem = false;
                match resultado {
                    Ok(Some(imagem)) => {
                        *edicao.imagem(alvo) = Midia {
                            url: Some(imagem.dados),
                            previa: Some(imagem.previa),
                        }
                    }
                    Ok(None) => {}
                    Err(erro) => painel.erro_edicao = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn salvar_apresentacao_perfil(&mut self, cx: &mut Context<Self>) {
        if self.pagina != Pagina::Perfil(None) || self.contas_sendo_removidas() {
            return;
        }
        let painel = &mut self.perfil_tela;
        let (Some(perfil), Some(edicao)) = (painel.dados.as_ref(), painel.edicao.as_mut()) else {
            return;
        };
        if edicao.salvando || edicao.carregando_imagem {
            return;
        }
        let Some(instancias_favoritas) = edicao
            .instancias
            .iter()
            .map(|id| {
                perfil
                    .instancias_favoritas
                    .iter()
                    .find(|i| &i.id == id)
                    .cloned()
                    .or_else(|| {
                        self.instancias
                            .iter()
                            .find(|i| &i.id == id)
                            .map(instancia_publica)
                    })
            })
            .collect::<Option<Vec<_>>>()
        else {
            painel.erro_edicao = Some("Uma instância selecionada não está disponível.".into());
            cx.notify();
            return;
        };
        let bio = painel.bio.read(cx).value().trim().to_owned();
        if bio.chars().count() > 140 {
            painel.erro_edicao = Some("A bio pode ter até 140 caracteres.".into());
            cx.notify();
            return;
        }
        edicao.salvando = true;
        painel.erro_edicao = None;
        let mut apresentacao = api::ApresentacaoPerfilLauncherApi {
            avatar_dados_url: edicao.avatar.url.clone(),
            banner_dados_url: edicao.banner.url.clone(),
            emblemas_exibidos_ids: edicao.emblemas.clone(),
            bio,
            instancias_recentes: perfil.instancias_recentes.clone(),
            instancias_favoritas,
            capturas: Vec::new(),
        };
        let ids = edicao.escolhidas.clone();
        let locais = painel.galeria.capturas.clone();
        let nova_ordem = edicao.ordem;
        let gravar_ordem = nova_ordem != painel.ordem;
        let publicadas = perfil.capturas_favoritas.clone();
        let perfil_id = perfil.perfil_id.clone();
        let versao = painel.versao_edicao;
        let avatar = edicao.avatar.previa.clone();
        let banner = edicao.banner.previa.clone();
        let servico = self.social_dome.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            apresentacao.capturas = tokio::task::spawn_blocking(move || {
                ids.iter()
                    .map(|id| montar_captura(id, &publicadas, &locais))
                    .collect::<Result<Vec<_>, _>>()
            })
            .await
            .map_err(|erro| erro.to_string())??;
            let token = servico.token_para_perfil(&perfil_id).await?;
            let atualizado =
                api::save_launcher_profile_presentation(api_publica(), token, apresentacao).await?;
            servico.atualizar_perfil(atualizado.clone()).await?;
            let ordem_salva = if gravar_ordem {
                tokio::task::spawn_blocking(move || ordem::salvar(&perfil_id, nova_ordem))
                    .await
                    .map_err(|erro| erro.to_string())
                    .and_then(|resultado| resultado)
            } else {
                Ok(())
            };
            Ok::<_, String>((atualizado, ordem_salva))
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resposta| resposta);
            let _ = tela.update(cx, |tela, cx| {
                if let Ok((perfil, _)) = &resultado {
                    if tela
                        .social_dome
                        .perfil
                        .as_ref()
                        .is_some_and(|atual| atual.perfil_id == perfil.perfil_id)
                    {
                        tela.social_dome.perfil = Some(perfil.clone());
                        cx.notify();
                    }
                }
                let painel = &mut tela.perfil_tela;
                if painel.versao_edicao != versao || tela.pagina != Pagina::Perfil(None) {
                    return;
                }
                match resultado {
                    Ok((perfil, ordem_salva)) => {
                        painel.avatar = perfil.avatar_perfil_url.as_ref().and(avatar);
                        painel.banner = perfil.banner_perfil_url.as_ref().and(banner);
                        painel.dados = Some(perfil);
                        painel.edicao = None;
                        match ordem_salva {
                            Ok(()) => painel.ordem = nova_ordem,
                            Err(erro) => tela.mostrar_erro(
                                format!("Perfil salvo. Não foi possível gravar a ordem das seções: {erro}"), cx
                            ),
                        }
                    }
                    Err(erro) => {
                        if let Some(edicao) = &mut painel.edicao {
                            edicao.salvando = false;
                        }
                        painel.erro_edicao = Some(erro);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

pub(super) fn instancia_publica(instancia: &Instance) -> api::InstanciaPublicaPerfilLauncherApi {
    api::InstanciaPublicaPerfilLauncherApi {
        id: instancia.id.clone(),
        nome: instancia.name.clone(),
        versao: instancia.version.clone(),
        carregador: instancia
            .loader_type
            .as_ref()
            .unwrap_or(&instancia.mc_type)
            .clone(),
        icone_url: instancia
            .icon
            .as_ref()
            .filter(|url| url.starts_with("https://") || url.starts_with("data:"))
            .cloned(),
        horas_jogadas: instancia.tempo_total_jogado_segundos as f64 / 3600.,
        ultima_vez: instancia.last_played.clone(),
    }
}

fn montar_captura(
    id: &str,
    publicadas: &[api::CapturaFavoritaPerfilLauncherApi],
    locais: &[midia::Captura],
) -> Result<api::CapturaApresentacaoLauncherApi, String> {
    if let Some(captura) = publicadas.iter().find(|captura| captura.id == id) {
        return Ok(api::CapturaApresentacaoLauncherApi {
            id: id.into(),
            nome: captura.nome.clone(),
            instancia_nome: captura.instancia_nome.clone(),
            criada_em: captura.criada_em.clone(),
            dados_url: captura.imagem_url.clone(),
        });
    }
    let captura = locais
        .iter()
        .find(|captura| captura.id == id)
        .ok_or("Uma captura selecionada não está disponível.")?;
    Ok(api::CapturaApresentacaoLauncherApi {
        id: id.into(),
        nome: captura.nome.clone(),
        instancia_nome: captura.instancia_nome.clone(),
        criada_em: captura
            .criada_em
            .map(chrono::DateTime::<chrono::Utc>::from)
            .map(|data| data.to_rfc3339()),
        dados_url: captura.ler()?.dados,
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn preserva_captura_publicada_quando_o_arquivo_local_nao_esta_disponivel() {
        let publicada = api::CapturaFavoritaPerfilLauncherApi {
            id: "outro-computador:foto".into(),
            nome: "foto".into(),
            instancia_nome: "Mundo antigo".into(),
            criada_em: None,
            imagem_url: "https://exemplo.test/captura.png".into(),
        };
        let captura = montar_captura(&publicada.id, std::slice::from_ref(&publicada), &[]).unwrap();
        assert_eq!(captura.dados_url, publicada.imagem_url);
        assert_eq!(captura.instancia_nome, publicada.instancia_nome);
        assert!(montar_captura("removida", &[], &[]).is_err());
    }

    #[test]
    fn mantem_a_ordem_das_escolhas_e_respeita_o_limite() {
        let mut emblemas = vec!["primeiro".into(), "segundo".into()];
        Edicao::alternar(&mut emblemas, "terceiro", 2);
        assert_eq!(emblemas, ["primeiro", "segundo"]);
        Edicao::alternar(&mut emblemas, "primeiro", 2);
        Edicao::alternar(&mut emblemas, "terceiro", 2);
        assert_eq!(emblemas, ["segundo", "terceiro"]);
    }
}
