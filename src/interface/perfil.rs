use std::sync::Arc;

mod cartoes;
mod edicao;
mod galeria;
mod midia;
mod ordem;
mod tela_edicao;
mod visual;
use gpui::InteractiveElement;
use visual::*;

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

use super::{assets, componentes::acao, Launcher, Pagina};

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
    pub(super) geracao: u64,
    pub(super) retorno: Option<Result<&'static str, String>>,
    dados: Option<PerfilSocialLauncherApi>,
    comentarios: Vec<ComentarioPerfilLauncherApi>,
    analises: Vec<serde_json::Value>,
    banner: Option<Arc<Image>>,
    avatar: Option<Arc<Image>>,
    aba: Aba,
    abas_fixas: std::rc::Rc<std::cell::Cell<bool>>,
    pub(super) destino: std::cell::Cell<Option<gpui::Pixels>>,
    pub(super) rolagem: gpui::ScrollHandle,
    posicoes: [std::rc::Rc<std::cell::Cell<gpui::Pixels>>; 5],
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
            retorno: None,
            dados: None,
            comentarios: Vec::new(),
            analises: Vec::new(),
            banner: None,
            avatar: None,
            aba: Aba::Geral,
            abas_fixas: Default::default(),
            destino: Default::default(),
            rolagem: Default::default(),
            posicoes: Default::default(),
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
        self.perfil_tela.galeria.liberar_exceto(&[], cx);
        self.perfil_tela.galeria = galeria::Galeria::default();
        let geracao = self.perfil_tela.geracao;
        let Pagina::Perfil(destino) = self.pagina.clone() else {
            return;
        };
        let painel = &mut self.perfil_tela;
        painel.dados = None;
        painel.retorno = None;
        painel.ordem = ordem::Ordem::default();
        painel.comentarios.clear();
        painel.analises.clear();
        painel.banner = None;
        painel.avatar = None;
        painel.aba = Aba::Geral;
        painel.rolagem.set_offset(Default::default());
        painel.abas_fixas.set(false);
        painel.destino.set(None);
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
            return painel.erro.clone().map_or_else(carregando, |erro| {
                div()
                    .size_full()
                    .min_h(px(480.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .items_center()
                    .justify_center()
                    .bg(rgb(0x080808))
                    .child(div().font_weight(FontWeight::BOLD).child(
                        if self.social_dome.perfil.is_some() {
                            "Não foi possível carregar este perfil"
                        } else {
                            "Conecte sua conta para abrir o perfil"
                        },
                    ))
                    .when(self.social_dome.perfil.is_none(), |d| {
                        d.child(
                            self.primario_perfil("conectar-perfil", "Conectar conta")
                                .on_click(cx.listener(|t, _, _, cx| t.abrir_login(cx))),
                        )
                    })
                    .when(self.social_dome.perfil.is_some(), |d| {
                        d.child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(0xfca5a5))
                                .child(erro),
                        )
                    })
            });
        };
        let margem = (largura * 0.03).clamp(px(20.), px(44.));
        let estreito = largura <= px(1120.);
        let (status, cor, borda) = if !dados.online || dados.aparecer_offline == Some(true) {
            ("OFFLINE", 0x888888, rgb(0x555555))
        } else if dados.status.as_deref() == Some("ausente") {
            ("AUSENTE", 0xffc04e, rgb(0xffc04e))
        } else {
            ("ON-LINE", 0x61d48e, self.acento().normal())
        };
        let altura = (largura * 0.32).clamp(px(290.), px(430.));
        let identificador = if dados.handle.trim().is_empty() {
            &dados.perfil_id
        } else {
            &dados.handle
        };
        let compartilhar = format!("Dome • {} (@{})", dados.nome_social, identificador);
        let nome = dados.nome_social.clone();
        let handle = dados.handle.clone();
        let edicao = painel.edicao.as_ref();
        let capa = imagem_opcional(
            edicao.map_or_else(|| painel.banner.clone(), |e| e.banner.previa.clone()),
            edicao.map_or(dados.banner_perfil_url.as_deref(), |e| {
                e.banner.url.as_deref()
            }),
            "perfil-banner.png",
        );
        let avatar_url = edicao.map_or(dados.avatar_perfil_url.as_deref(), |e| {
            e.avatar.url.as_deref()
        });
        let avatar_fallback = self.avatar_social_url(dados, proprio, 256);
        let avatar = imagem_opcional(
            edicao.map_or_else(|| painel.avatar.clone(), |e| e.avatar.previa.clone()),
            avatar_url.or(avatar_fallback.as_deref()),
            "perfil-avatar.svg",
        );
        let centro = || div().w_full().max_w(px(1320.)).mx_auto().px(margem);
        let destaque = dados
            .emblemas_exibidos
            .first()
            .and_then(|e| imagem_publica(&e.imagem_url));
        let tamanho = (largura * 0.03).clamp(px(25.), px(38.));
        div()
            .w_full()
            .bg(rgb(0x080808))
            .font_family("Sora")
            .text_color(rgb(0xf5f5f2))
            .text_size(px(14.))
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .h(altura)
                    .flex_none()
                    .overflow_hidden()
                    .bg(rgb(0x35100d))
                    .child(capa.size_full().object_fit(ObjectFit::Cover))
                    .child(sombras())
                    .children(self.botoes_midia_perfil(edicao::AlvoImagem::Banner, cx)),
            )
            .child(
                centro()
                    .relative()
                    .mt(px(-74.))
                    .min_h(px(162.))
                    .flex()
                    .gap(px(24.))
                    .items_end()
                    .child(
                        div()
                            .relative()
                            .flex_none()
                            .size(px(164.))
                            .p(px(5.))
                            .border_1()
                            .border_color(borda)
                            .bg(rgb(0x111111))
                            .shadow_xl()
                            .child(
                                div()
                                    .size_full()
                                    .p(px(2.))
                                    .bg(gpui::linear_gradient(
                                        135.,
                                        gpui::linear_color_stop(borda, 0.),
                                        gpui::linear_color_stop(rgb(0x171717), 0.5),
                                    ))
                                    .child(
                                        div()
                                            .size_full()
                                            .p(px(6.))
                                            .bg(rgb(0x0d0d0d))
                                            .child(avatar.size_full().object_fit(ObjectFit::Cover)),
                                    ),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .right(px(8.))
                                    .bottom(px(8.))
                                    .size(px(18.))
                                    .border_4()
                                    .border_color(rgb(0x101010))
                                    .bg(rgb(if status == "OFFLINE" { 0x666666 } else { cor })),
                            )
                            .children(self.botoes_midia_perfil(edicao::AlvoImagem::Avatar, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pt(px(78.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(9.))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(tamanho)
                                            .line_height(tamanho * 1.1)
                                            .font_weight(FontWeight::BOLD)
                                            .child(nome.clone()),
                                    )
                                    .children(destaque.map(|i| {
                                        div()
                                            .size(px(30.))
                                            .flex_none()
                                            .p(px(2.))
                                            .bg(rgb(0x141414))
                                            .border_1()
                                            .border_color(self.acento().fundo(128))
                                            .child(i.size_full().object_fit(ObjectFit::Contain))
                                    }))
                                    .child(
                                        pixel(status, 9.)
                                            .flex_none()
                                            .px(px(7.))
                                            .py(px(4.))
                                            .text_color(rgb(cor))
                                            .border_1()
                                            .border_color(rgba((cor << 8) | 89))
                                            .bg(rgba((cor << 8) | 20)),
                                    ),
                            )
                            .when(!handle.is_empty(), |d| {
                                d.child(
                                    div()
                                        .mt(px(5.))
                                        .mb(px(13.))
                                        .text_size(px(12.))
                                        .line_height(px(18.))
                                        .text_color(rgb(0x70706e))
                                        .child(format!("@{handle}")),
                                )
                            })
                            .when(edicao.is_some() || !dados.bio.is_empty(), |d| {
                                d.child(self.bio_perfil(dados, cx))
                            }),
                    )
                    .child(
                        div()
                            .w(px(if estreito { 280. } else { 320. }))
                            .flex_none()
                            .mt(px(77.))
                            .flex()
                            .flex_col()
                            .when(
                                edicao.is_some() || !dados.emblemas_exibidos.is_empty(),
                                |d| {
                                    d.child(
                                        self.emblemas_perfil(dados, cx)
                                            .justify_end()
                                            .pb(px(10.))
                                            .border_b_1()
                                            .border_color(rgb(0x2c2c2c)),
                                    )
                                },
                            )
                            .child(
                                div()
                                    .pt(px(10.))
                                    .flex()
                                    .flex_wrap()
                                    .justify_end()
                                    .gap(px(8.))
                                    .when(proprio && edicao.is_none() && !painel.editando, |d| {
                                        d.child(
                                            self.primario_perfil("editar-perfil", "Editar perfil")
                                                .on_click(cx.listener(|t, _, j, cx| {
                                                    t.editar_apresentacao_perfil(j, cx)
                                                })),
                                        )
                                    })
                                    .when(!proprio, |d| d.child(self.amizade_perfil(dados, cx)))
                                    .child(botao("compartilhar-perfil", "Compartilhar").on_click(
                                        cx.listener(move |t, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                compartilhar.clone(),
                                            ));
                                            t.perfil_tela.retorno = Some(Ok("Perfil copiado!"));
                                            cx.notify();
                                        }),
                                    ))
                                    .when(proprio && edicao.is_none(), |d| {
                                        d.child(
                                            botao("editar-identidade", "•••")
                                                .w(px(40.))
                                                .px_0()
                                                .on_click(cx.listener(
                                                    move |tela, _, janela, cx| {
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
                                                    },
                                                )),
                                        )
                                    }),
                            )
                            .children(painel.retorno.as_ref().map(|retorno| {
                                let (texto, cor) = match retorno {
                                    Ok(texto) => (texto.to_string(), rgb(0x6ee7b7)),
                                    Err(erro) => (erro.clone(), rgb(0xfca5a5)),
                                };
                                div()
                                    .pt_2()
                                    .text_right()
                                    .text_xs()
                                    .text_color(cor)
                                    .child(texto)
                            })),
                    ),
            )
            .child(
                div()
                    .mt(px(12.))
                    .h(px(58.))
                    .flex_none()
                    .when(!painel.abas_fixas.get(), |d| {
                        d.child(self.abas_perfil(dados, largura, cx))
                    }),
            )
            .child(
                centro()
                    .relative()
                    .child(painel.marcador(Aba::Geral))
                    .flex()
                    .flex_col()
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
                    .child(
                        div()
                            .mt(px(28.))
                            .flex()
                            .items_start()
                            .gap(px(22.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(22.))
                                    .children(self.secoes_do_perfil(dados, estreito, cx))
                                    .child(self.comentarios_perfil(cx)),
                            )
                            .child(self.lateral_perfil(
                                dados,
                                px(if estreito { 275. } else { 320. }),
                                cx,
                            )),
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
                let proprio = self.pagina == Pagina::Perfil(None);
                let conteudo = match secao {
                    Secao::Capturas if proprio || !dados.capturas_favoritas.is_empty() => {
                        self.capturas_perfil(dados, false, cx)
                    }
                    Secao::Atividade if proprio || !dados.instancias_recentes.is_empty() => {
                        self.atividade_perfil(dados, cx)
                    }
                    Secao::Instancias if proprio || !dados.instancias_favoritas.is_empty() => {
                        self.instancias_perfil_editaveis(dados, compacto, cx)
                    }
                    Secao::Analises if proprio || !painel.analises.is_empty() => {
                        self.analises_perfil(cx)
                    }
                    _ => return None,
                };
                Some(
                    self.secao_ordenavel(secao, conteudo, cx)
                        .relative()
                        .child(painel.marcador(aba)),
                )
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

impl Launcher {
    pub(super) fn avatar_social_url(
        &self,
        perfil: &PerfilSocialLauncherApi,
        proprio: bool,
        tamanho: u16,
    ) -> Option<String> {
        let ativo = if proprio {
            self.estado.as_ref().and_then(|estado| {
                let conta = estado.account.try_lock().ok()?;
                uuid::Uuid::parse_str(conta.as_ref()?.uuid.trim()).ok()
            })
        } else {
            None
        };
        let mut vinculados = perfil
            .conta_minecraft_principal_uuid
            .as_deref()
            .into_iter()
            .chain(
                perfil
                    .contas_minecraft_vinculadas
                    .iter()
                    .map(|conta| conta.uuid.as_str()),
            );
        if let Some(uuid) =
            ativo.or_else(|| vinculados.find_map(|id| uuid::Uuid::parse_str(id.trim()).ok()))
        {
            return Some(format!(
                "https://mc-heads.net/head/{}/{tamanho}",
                uuid.simple()
            ));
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
}

impl TelaPerfil {
    fn marcador(&self, aba: Aba) -> impl IntoElement {
        let fixas = self.abas_fixas.clone();
        let posicao = self.posicoes[aba as usize].clone();
        let rolagem = self.rolagem.clone();
        gpui::canvas(
            move |bounds, janela, _| {
                if aba == Aba::Geral {
                    let fixar = bounds.origin.y < rolagem.bounds().origin.y + px(58.);
                    if fixas.replace(fixar) != fixar {
                        janela.request_animation_frame();
                    }
                }
                posicao.set(bounds.origin.y - rolagem.bounds().origin.y - rolagem.offset().y);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size(px(1.))
    }
}
impl Launcher {
    fn ir_para_secao(&mut self, aba: Aba) {
        let painel = &mut self.perfil_tela;
        painel.aba = aba;
        let recuo = if aba == Aba::Geral { px(70.) } else { px(145.) };
        let y = (painel.posicoes[aba as usize].get() - recuo)
            .clamp(px(0.), painel.rolagem.max_offset().height);
        painel.destino.set(Some(-y));
    }
}

impl Launcher {
    pub(super) fn abas_perfil_fixas(
        &self,
        largura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let painel = &self.perfil_tela;
        if !matches!(self.pagina, Pagina::Perfil(_)) || !painel.abas_fixas.get() {
            return None;
        }
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .child(self.abas_perfil(painel.dados.as_ref()?, largura, cx)),
        )
    }
    fn abas_perfil(
        &self,
        dados: &PerfilSocialLauncherApi,
        largura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> Div {
        let painel = &self.perfil_tela;
        let proprio = self.pagina == Pagina::Perfil(None);
        let edicao = painel.edicao.as_ref();
        let margem = (largura * 0.03).clamp(px(20.), px(44.));
        let opcoes = [
            (Aba::Geral, "VISÃO GERAL", None, true),
            (
                Aba::Atividade,
                "ATIVIDADE",
                None,
                !dados.instancias_recentes.is_empty(),
            ),
            (
                Aba::Instancias,
                "INSTÂNCIAS",
                Some(if proprio {
                    self.instancias.len()
                } else {
                    dados.instancias_favoritas.len()
                }),
                !dados.instancias_favoritas.is_empty(),
            ),
            (
                Aba::Capturas,
                "CAPTURAS",
                Some(if edicao.is_some() && !painel.galeria.capturas.is_empty() {
                    painel.galeria.capturas.len()
                } else {
                    dados.capturas_favoritas.len()
                }),
                !dados.capturas_favoritas.is_empty(),
            ),
            (
                Aba::Analises,
                "ANÁLISES",
                Some(painel.analises.len()),
                !painel.analises.is_empty(),
            ),
        ];
        div()
            .w_full()
            .max_w(px(1320.))
            .mx_auto()
            .px(margem)
            .bg(rgba(0x080808f2))
            .h(px(58.))
            .flex_none()
            .flex()
            .gap(px(34.))
            .border_b_1()
            .border_color(rgb(0x262626))
            .children(opcoes.into_iter().filter(|o| proprio || o.3).map(
                |(aba, rotulo, total, _)| {
                    div()
                        .id(rotulo)
                        .relative()
                        .h_full()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(6.))
                        .cursor_pointer()
                        .focusable()
                        .tab_stop(true)
                        .text_color(rgb(0x767674))
                        .hover(|s| s.text_color(rgb(0xffffff)))
                        .child(pixel(rotulo, 10.))
                        .children(total.map(|n| {
                            div()
                                .min_w(px(20.))
                                .h(px(18.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(rgb(0x242424))
                                .text_color(rgb(0xaaaaaa))
                                .text_size(px(9.))
                                .child(n.to_string())
                        }))
                        .when(aba == painel.aba, |d| {
                            d.text_color(rgb(0xffffff)).child(
                                div()
                                    .absolute()
                                    .bottom(px(-1.))
                                    .left_0()
                                    .right_0()
                                    .h(px(3.))
                                    .bg(self.acento().normal()),
                            )
                        })
                        .on_click(cx.listener(move |t, _, _, cx| {
                            t.ir_para_secao(aba);
                            cx.notify()
                        }))
                },
            ))
    }
}
