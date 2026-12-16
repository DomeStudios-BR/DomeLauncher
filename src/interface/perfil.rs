use std::sync::Arc;

mod edicao;
mod galeria;
mod midia;
mod ordem;
mod tela_edicao;

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, AppContext, ClipboardItem, Context, Div, Entity, FontWeight, Image,
    ImageSource, IntoElement, ObjectFit, ParentElement, Resource, StatefulInteractiveElement,
    Styled, StyledImage, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};

use crate::{
    comandos::social_launcher::{
        self as api, ComentarioPerfilLauncherApi, PerfilSocialLauncherApi,
    },
    dome_social::api_publica,
};

use super::{
    assets,
    componentes::{acao, painel, texto_minecraft},
    Launcher, Pagina,
};

#[derive(Clone, Copy, Default, PartialEq)]
enum Aba {
    #[default]
    Geral,
    Atividade,
    Instancias,
    Capturas,
    Analises,
}

pub(super) struct TelaPerfil {
    geracao: u64,
    dados: Option<PerfilSocialLauncherApi>,
    comentarios: Vec<ComentarioPerfilLauncherApi>,
    analises: Vec<serde_json::Value>,
    banner: Option<Arc<Image>>,
    avatar: Option<Arc<Image>>,
    aba: Aba,
    entrada: Entity<InputState>,
    nome: Entity<InputState>,
    handle: Entity<InputState>,
    bio: Entity<InputState>,
    editando: bool,
    edicao: Option<edicao::Edicao>,
    galeria: galeria::Galeria,
    ordem: ordem::Ordem,
    versao_edicao: u64,
    erro_edicao: Option<String>,
    enviando: bool,
    erro: Option<String>,
}

impl TelaPerfil {
    pub fn novo(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        let entrada =
            cx.new(|cx| InputState::new(janela, cx).placeholder("Escreva algo no perfil..."));
        cx.subscribe_in(&entrada, janela, |tela, _, evento, janela, cx| {
            if matches!(evento, InputEvent::PressEnter { secondary: false }) {
                tela.comentar_perfil(janela, cx);
            }
        })
        .detach();
        let bio = cx.new(|cx| {
            InputState::new(janela, cx)
                .multi_line(true)
                .rows(3)
                .placeholder("Escreva algo sobre você...")
        });
        cx.subscribe(&bio, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self {
            geracao: 0,
            dados: None,
            comentarios: Vec::new(),
            analises: Vec::new(),
            banner: None,
            avatar: None,
            aba: Aba::Geral,
            entrada,
            nome: cx.new(|cx| InputState::new(janela, cx).placeholder("Nome social")),
            handle: cx.new(|cx| InputState::new(janela, cx).placeholder("@handle")),
            bio,
            editando: false,
            edicao: None,
            galeria: galeria::Galeria::default(),
            ordem: ordem::Ordem::default(),
            versao_edicao: 0,
            erro_edicao: None,
            enviando: false,
            erro: None,
        }
    }
}

impl Launcher {
    pub(super) fn carregar_perfil(&mut self, cx: &mut Context<Self>) {
        self.perfil_tela.geracao += 1;
        self.perfil_tela.versao_edicao += 1;
        self.perfil_tela.edicao = None;
        self.perfil_tela.erro_edicao = None;
        self.perfil_tela.galeria = galeria::Galeria::default();
        let geracao = self.perfil_tela.geracao;
        let Pagina::Perfil(destino) = self.pagina.clone() else {
            return;
        };
        let painel = &mut self.perfil_tela;
        painel.dados = None;
        painel.ordem = ordem::Ordem::default();
        painel.comentarios.clear();
        painel.analises.clear();
        painel.banner = None;
        painel.avatar = None;
        painel.aba = Aba::Geral;
        painel.editando = false;
        painel.enviando = false;
        painel.erro = None;
        let servico = self.social_dome.servico.clone();
        let runtime = self.runtime.clone();
        let consulta = runtime.spawn(async move {
            let token = servico.token().await?;
            let base = api_publica();
            let dados =
                api::get_launcher_social_profile(base.clone(), token.clone(), destino.clone())
                    .await?;
            let ordem = if destino.is_none() {
                let id = dados.perfil_id.clone();
                tokio::task::spawn_blocking(move || ordem::carregar(&id))
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .unwrap_or_default()
            } else {
                ordem::Ordem::default()
            };
            Ok::<_, String>((base, token, destino, dados, ordem))
        });

        cx.spawn(async move |tela, cx| {
            let resultado = consulta
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let Ok((base, token, destino, dados, ordem)) = resultado else {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.perfil_tela.geracao == geracao {
                        tela.perfil_tela.erro = resultado.err();
                        cx.notify();
                    }
                });
                return;
            };
            let _ = tela.update(cx, |tela, cx| {
                if tela.perfil_tela.geracao == geracao {
                    tela.perfil_tela.dados = Some(dados);
                    tela.perfil_tela.ordem = ordem;
                    cx.notify();
                }
            });
            let detalhes = runtime.spawn(async move {
                tokio::join!(
                    api::get_launcher_profile_comments(
                        base.clone(),
                        token.clone(),
                        destino.clone()
                    ),
                    api::listar_analises_perfil(base, token, destino),
                )
            });
            if let Ok((comentarios, analises)) = detalhes.await {
                let _ = tela.update(cx, |tela, cx| {
                    if tela.perfil_tela.geracao == geracao {
                        for comentario in comentarios.unwrap_or_default() {
                            if !tela
                                .perfil_tela
                                .comentarios
                                .iter()
                                .any(|atual| atual.id == comentario.id)
                            {
                                tela.perfil_tela.comentarios.push(comentario);
                            }
                        }
                        tela.perfil_tela.analises = analises.unwrap_or_default();
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn comentar_perfil(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Pagina::Perfil(destino) = self.pagina.clone() else {
            return;
        };
        let painel = &mut self.perfil_tela;
        if painel.enviando {
            return;
        }
        let texto = painel.entrada.read(cx).value().trim().to_owned();
        if texto.is_empty() {
            return;
        }
        painel.enviando = true;
        painel.erro = None;
        let geracao = painel.geracao;
        let servico = self.social_dome.servico.clone();
        let conteudo = texto.clone();
        let tarefa = self.runtime.spawn(async move {
            api::post_launcher_profile_comment(
                api_publica(),
                servico.token().await?,
                conteudo,
                destino,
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
                    let painel = &mut tela.perfil_tela;
                    if painel.geracao != geracao {
                        return;
                    }
                    painel.enviando = false;
                    match resultado {
                        Ok(comentario) => {
                            painel.comentarios.insert(0, comentario);
                            if painel.entrada.read(cx).value().trim() == texto {
                                painel
                                    .entrada
                                    .update(cx, |campo, cx| campo.set_value("", janela, cx));
                            }
                        }
                        Err(erro) => painel.erro = Some(erro),
                    }
                    cx.notify();
                })
            });
        })
        .detach();
        cx.notify();
    }

    fn salvar_perfil(&mut self, cx: &mut Context<Self>) {
        let painel = &mut self.perfil_tela;
        if painel.enviando {
            return;
        }
        let nome = painel.nome.read(cx).value().trim().to_owned();
        let handle = painel
            .handle
            .read(cx)
            .value()
            .trim()
            .trim_start_matches('@')
            .to_ascii_lowercase();
        let Some(perfil_id) = painel.dados.as_ref().map(|perfil| perfil.perfil_id.clone()) else {
            return;
        };
        let geracao = painel.geracao;
        painel.enviando = true;
        painel.erro = None;

        let servico = self.social_dome.servico.clone();
        let tarefa = self.runtime.spawn(async move {
            let resposta = api::save_launcher_social_profile(
                api_publica(),
                servico.token_para_perfil(&perfil_id).await?,
                api::PayloadSalvarPerfilSocialLauncherApi {
                    nome_social: Some(nome),
                    bio: None,
                    handle: Some(handle),
                    conta_minecraft_principal_uuid: None,
                    instancias_recentes: None,
                    instancias_favoritas: None,
                },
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
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                let painel = &mut tela.perfil_tela;
                if painel.geracao != geracao {
                    return;
                }
                painel.enviando = false;
                match resultado {
                    Ok(perfil) => {
                        tela.social_dome.perfil = Some(perfil.clone());
                        painel.dados = Some(perfil);
                        painel.editando = false;
                    }
                    Err(erro) => painel.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn render_perfil(
        &self,
        largura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let painel = &self.perfil_tela;
        let proprio = self.pagina == Pagina::Perfil(None);
        let Some(dados) = painel.dados.as_ref() else {
            return div().p_6().child(
                painel
                    .erro
                    .clone()
                    .unwrap_or_else(|| "Carregando perfil…".into()),
            );
        };
        let altura = (largura * 0.32).clamp(px(290.), px(430.));
        let compartilhar = format!("Dome • {} (@{})", dados.nome_social, dados.handle);
        let nome = dados.nome_social.clone();
        let handle = dados.handle.clone();
        let edicao = painel.edicao.as_ref();
        let capa = imagem_opcional(
            edicao.map_or_else(|| painel.banner.clone(), |e| e.banner.previa.clone()),
            edicao.map_or(dados.banner_perfil_url.as_deref(), |e| {
                e.banner.url.as_deref()
            }),
            "perfil-banner.svg",
        );
        let avatar_url = edicao.map_or(dados.avatar_perfil_url.as_deref(), |e| {
            e.avatar.url.as_deref()
        });
        let avatar_fallback = avatar_social_url(dados);
        let avatar = imagem_opcional(
            edicao.map_or_else(|| painel.avatar.clone(), |e| e.avatar.previa.clone()),
            avatar_url.or(avatar_fallback.as_deref()),
            "perfil-avatar.svg",
        );
        let opcoes = [
            (Aba::Geral, "VISÃO GERAL"),
            (Aba::Atividade, "ATIVIDADE"),
            (Aba::Instancias, "INSTÂNCIAS"),
            (Aba::Capturas, "CAPTURAS"),
            (Aba::Analises, "ANÁLISES"),
        ];
        div()
            .w_full()
            .bg(rgb(0x0b0b0b))
            .flex()
            .flex_col()
            .pb_10()
            .child(
                div()
                    .relative()
                    .h(altura)
                    .overflow_hidden()
                    .bg(rgb(0x35100d))
                    .child(capa.size_full().object_fit(ObjectFit::Cover))
                    .children(self.botoes_midia_perfil(edicao::AlvoImagem::Banner, cx)),
            )
            .child(
                div()
                    .relative()
                    .mt(px(-74.))
                    .w_full()
                    .max_w(px(1320.))
                    .mx_auto()
                    .min_h(px(164.))
                    .px_6()
                    .flex()
                    .gap_6()
                    .items_end()
                    .child(
                        div()
                            .relative()
                            .size(px(164.))
                            .p(px(7.))
                            .border_1()
                            .border_color(self.acento().normal())
                            .bg(rgb(0x171717))
                            .child(avatar.size_full().object_fit(ObjectFit::Cover))
                            .children(self.botoes_midia_perfil(edicao::AlvoImagem::Avatar, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(texto_minecraft(nome.clone(), 36.))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgba(0xffffff8c))
                                    .child(format!("@{}", dados.handle)),
                            )
                            .child(
                                div()
                                    .mt_2()
                                    .text_xs()
                                    .text_color(self.acento().texto())
                                    .child(if dados.online { "Online" } else { "Offline" }),
                            )
                            .child(self.bio_perfil(dados, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(self.emblemas_perfil(dados, cx))
                            .when(
                                proprio && painel.edicao.is_none() && !painel.editando,
                                |acoes| {
                                    acoes
                                        .child(
                                            acao("editar-perfil", "Editar perfil", "lapis")
                                                .on_click(cx.listener(|tela, _, janela, cx| {
                                                    tela.editar_apresentacao_perfil(janela, cx)
                                                })),
                                        )
                                        .child(
                                            acao(
                                                "editar-identidade",
                                                "Editar identidade",
                                                "pessoa",
                                            )
                                            .on_click(
                                                cx.listener(move |tela, _, janela, cx| {
                                                    tela.perfil_tela.nome.update(
                                                        cx,
                                                        |campo, cx| {
                                                            campo.set_value(
                                                                nome.clone(),
                                                                janela,
                                                                cx,
                                                            )
                                                        },
                                                    );
                                                    tela.perfil_tela.handle.update(
                                                        cx,
                                                        |campo, cx| {
                                                            campo.set_value(
                                                                handle.clone(),
                                                                janela,
                                                                cx,
                                                            )
                                                        },
                                                    );
                                                    tela.perfil_tela.editando = true;
                                                    tela.perfil_tela.erro = None;
                                                    cx.notify();
                                                }),
                                            ),
                                        )
                                },
                            )
                            .child(
                                acao("compartilhar-perfil", "Compartilhar", "copia").on_click(
                                    cx.listener(move |tela, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            compartilhar.clone(),
                                        ));
                                        tela.mostrar_erro("Perfil copiado.", cx);
                                    }),
                                ),
                            ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .max_w(px(1320.))
                    .mx_auto()
                    .px_6()
                    .mt_6()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .border_b_1()
                            .border_color(rgba(0xffffff19))
                            .children(opcoes.into_iter().map(|(aba, rotulo)| {
                                acao(rotulo, rotulo, "chevronDireita")
                                    .when(aba == painel.aba, |botao| {
                                        botao.text_color(self.acento().texto())
                                    })
                                    .on_click(cx.listener(move |tela, _, _, cx| {
                                        tela.perfil_tela.aba = aba;
                                        cx.notify();
                                    }))
                            })),
                    )
                    .children(self.barra_edicao_perfil(cx))
                    .when(painel.editando && proprio, |area| {
                        area.child(
                            super::componentes::painel()
                                .p_4()
                                .flex()
                                .gap_2()
                                .child(div().flex_1().child(Input::new(&painel.nome)))
                                .child(div().flex_1().child(Input::new(&painel.handle)))
                                .child(
                                    acao("salvar-perfil", "Salvar", "checagem").on_click(
                                        cx.listener(|tela, _, _, cx| tela.salvar_perfil(cx)),
                                    ),
                                )
                                .child(acao("cancelar-perfil", "Cancelar", "fechar").on_click(
                                    cx.listener(|tela, _, _, cx| {
                                        tela.perfil_tela.editando = false;
                                        cx.notify();
                                    }),
                                )),
                        )
                    })
                    .children(self.secoes_do_perfil(dados, largura <= px(680.), cx))
                    .when(
                        painel.aba == Aba::Geral || painel.edicao.is_some(),
                        |area| {
                            area.child(
                                secao("Comentários")
                                    .child(
                                        div()
                                            .flex()
                                            .gap_2()
                                            .child(
                                                div().flex_1().child(Input::new(&painel.entrada)),
                                            )
                                            .child(
                                                acao("comentar-perfil", "Publicar", "setaDireita")
                                                    .on_click(cx.listener(
                                                        |tela, _, janela, cx| {
                                                            tela.comentar_perfil(janela, cx)
                                                        },
                                                    )),
                                            ),
                                    )
                                    .children(painel.comentarios.iter().map(|comentario| {
                                        item(
                                            comentario.autor_nome.clone(),
                                            comentario.conteudo.clone(),
                                        )
                                    })),
                            )
                        },
                    )
                    .children(
                        painel
                            .erro
                            .clone()
                            .map(|erro| div().text_xs().text_color(rgb(0xfca5a5)).child(erro)),
                    ),
            )
    }

    fn secoes_do_perfil(
        &self,
        dados: &PerfilSocialLauncherApi,
        compacto: bool,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        use ordem::Secao;
        let painel = &self.perfil_tela;
        let ordem = painel
            .edicao
            .as_ref()
            .map_or(painel.ordem, |edicao| edicao.ordem);
        ordem
            .secoes()
            .into_iter()
            .filter_map(|secao| {
                let aba = match secao {
                    Secao::Capturas => Aba::Capturas,
                    Secao::Atividade => Aba::Atividade,
                    Secao::Instancias => Aba::Instancias,
                    Secao::Analises => Aba::Analises,
                };
                if painel.edicao.is_none() && painel.aba != Aba::Geral && painel.aba != aba {
                    return None;
                }
                let conteudo = match secao {
                    Secao::Capturas => self.capturas_perfil(dados, compacto, cx),
                    Secao::Atividade => self::secao("Atividade recente").children(
                        dados.instancias_recentes.iter().map(|instancia| {
                            item(
                                instancia.nome.clone(),
                                format!("{} · {}", instancia.carregador, instancia.versao),
                            )
                        }),
                    ),
                    Secao::Instancias => self.instancias_perfil_editaveis(dados, cx),
                    Secao::Analises => {
                        self::secao("Análises").children(painel.analises.iter().map(|analise| {
                            item(
                                analise["projetoNome"]
                                    .as_str()
                                    .unwrap_or("Análise")
                                    .to_owned(),
                                analise["conteudo"].as_str().unwrap_or_default().to_owned(),
                            )
                        }))
                    }
                };
                Some(self.secao_ordenavel(secao, conteudo, cx))
            })
            .collect()
    }
}

fn imagem_publica(fonte: &str) -> Option<gpui::Img> {
    let url = url::Url::parse(fonte).ok()?;
    (url.scheme() == "https").then(|| img(fonte.to_owned()))
}

fn imagem_opcional(
    imagem: Option<Arc<Image>>,
    url: Option<&str>,
    padrao: &'static str,
) -> gpui::Img {
    if let Some(imagem) = imagem {
        img(imagem)
    } else if let Some(imagem) = url.and_then(imagem_publica) {
        imagem
    } else {
        img(ImageSource::Resource(Resource::Embedded(padrao.into())))
    }
}

pub(super) fn avatar_social_url(perfil: &PerfilSocialLauncherApi) -> Option<String> {
    let uuid = perfil
        .conta_minecraft_principal_uuid
        .as_deref()
        .into_iter()
        .chain(
            perfil
                .contas_minecraft_vinculadas
                .iter()
                .map(|conta| conta.uuid.as_str()),
        )
        .find_map(|uuid| uuid::Uuid::parse_str(uuid).ok());
    if let Some(uuid) = uuid {
        return Some(format!("https://mc-heads.net/head/{}/128", uuid.simple()));
    }
    let (Some(id), Some(avatar)) = (&perfil.discord_id, &perfil.discord_avatar) else {
        return None;
    };
    if id.is_empty()
        || !id.bytes().all(|c| c.is_ascii_digit())
        || avatar.is_empty()
        || !avatar
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return None;
    }
    Some(format!(
        "https://cdn.discordapp.com/avatars/{id}/{avatar}.png?size=128"
    ))
}

fn secao(titulo: &'static str) -> Div {
    painel()
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .bg(rgb(0x121212))
        .child(div().text_xl().font_weight(FontWeight::BOLD).child(titulo))
}

fn item(titulo: String, descricao: String) -> Div {
    painel()
        .p_3()
        .bg(rgb(0x161616))
        .child(div().text_sm().font_weight(FontWeight::BOLD).child(titulo))
        .child(
            div()
                .mt_1()
                .text_xs()
                .text_color(rgba(0xffffffaa))
                .child(descricao),
        )
}
