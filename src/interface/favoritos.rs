use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};

use crate::{
    aplicacao::mods_conteudo::ModSearchResult,
    favoritos::{Colecao, Edicao, GrupoFavoritos, ProjetoFavorito, ServicoFavoritos},
    launcher::ModPlatform,
};

use super::{
    componentes::{acao, icone, Dica},
    Launcher, Pagina,
};

pub(super) struct Favoritos {
    servico: ServicoFavoritos,
    perfil: Option<String>,
    geracao: u64,
    colecao: Colecao,
    filtro: Entity<InputState>,
    nome_grupo: Entity<InputState>,
    tipo: &'static str,
    editando: Option<Option<String>>,
    carregando: bool,
    sincronizando: bool,
    erro: Option<String>,
}

impl Favoritos {
    pub fn novo(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        let filtro = cx.new(|cx| InputState::new(janela, cx).placeholder("Buscar nos favoritos"));
        cx.subscribe(&filtro, |_, _, evento, cx| {
            if matches!(evento, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let nome_grupo = cx.new(|cx| InputState::new(janela, cx).placeholder("Nome do grupo"));
        cx.subscribe(&nome_grupo, |t, _, evento, cx| {
            if matches!(evento, InputEvent::PressEnter { .. }) {
                t.salvar_nome_favorito(cx);
            }
        })
        .detach();
        Self {
            servico: ServicoFavoritos::default(),
            perfil: None,
            geracao: 0,
            colecao: Colecao::default(),
            filtro,
            tipo: "todos",
            editando: None,
            carregando: false,
            sincronizando: false,
            erro: None,
            nome_grupo,
        }
    }
}

impl Launcher {
    pub(super) fn carregar_favoritos(&mut self, cx: &mut Context<Self>) {
        let perfil = self
            .social_dome
            .perfil
            .as_ref()
            .map(|perfil| perfil.perfil_id.clone());
        if self.favoritos.perfil != perfil {
            self.atualizar_contagens_explorar(cx);
        }
        let tela = &mut self.favoritos;
        if tela.perfil == perfil && (tela.carregando || tela.sincronizando) {
            return;
        }
        if tela.perfil != perfil {
            tela.perfil = perfil.clone();
            tela.colecao = Colecao::default();
            tela.sincronizando = false;
            tela.editando = None;
        }
        tela.geracao += 1;
        tela.carregando = true;
        tela.erro = None;
        let geracao = tela.geracao;
        let servico = tela.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.abrir(perfil).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                if tela.favoritos.geracao != geracao {
                    return;
                }
                tela.favoritos.carregando = false;
                match resultado {
                    Ok(mut colecao) => {
                        colecao.organizar();
                        tela.favoritos.colecao = colecao;
                        tela.sincronizar_favoritos(cx);
                    }
                    Err(erro) => tela.favoritos.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn sincronizar_favoritos(&mut self, cx: &mut Context<Self>) {
        let Some(perfil) = self.favoritos.perfil.clone() else {
            return;
        };
        if self.favoritos.sincronizando || self.favoritos.carregando {
            return;
        }
        self.favoritos.sincronizando = true;
        let geracao = self.favoritos.geracao;
        let (servico, social) = (
            self.favoritos.servico.clone(),
            self.social_dome.servico.clone(),
        );
        let tarefa = self
            .runtime
            .spawn(async move { servico.sincronizar(social, perfil).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                if tela.favoritos.geracao != geracao {
                    return;
                }
                tela.favoritos.sincronizando = false;
                match resultado {
                    Ok(mut colecao) => {
                        colecao.organizar();
                        tela.favoritos.colecao = colecao;
                        tela.favoritos.erro = None;
                    }
                    Err(erro) => tela.favoritos.erro = Some(erro),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn editar_favorito(&mut self, edicao: Edicao, cx: &mut Context<Self>) {
        if self.favoritos.carregando {
            self.mostrar_erro("Aguarde a alteração anterior dos favoritos.", cx);
            return;
        }
        let salvando_nome = matches!(edicao, Edicao::CriarGrupo(_) | Edicao::Renomear(..));
        self.favoritos.carregando = true;
        let geracao = self.favoritos.geracao;
        let perfil = self.favoritos.perfil.clone();
        let servico = self.favoritos.servico.clone();
        let tarefa = self
            .runtime
            .spawn(async move { servico.editar(perfil, edicao).await });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|resultado| resultado);
            let _ = tela.update(cx, |tela, cx| {
                if tela.favoritos.geracao != geracao {
                    return;
                }
                tela.favoritos.carregando = false;
                match resultado {
                    Ok(mut colecao) => {
                        colecao.organizar();
                        tela.favoritos.colecao = colecao;
                        if salvando_nome {
                            tela.favoritos.editando = None;
                        }
                        tela.sincronizar_favoritos(cx);
                    }
                    Err(erro) => tela.mostrar_erro(erro, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn projetos_favoritos(&self) -> &[ProjetoFavorito] {
        &self.favoritos.colecao.favoritos
    }

    pub(super) fn tem_projeto_favorito(&self, projetos: &[&ProjetoFavorito]) -> bool {
        projetos.iter().any(|projeto| {
            self.favoritos
                .colecao
                .favoritos
                .iter()
                .any(|f| f.chave() == projeto.chave())
        })
    }

    pub(super) fn botao_favorito_projeto(
        &self,
        item: ProjetoFavorito,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let existe = self
            .favoritos
            .colecao
            .favoritos
            .iter()
            .any(|atual| atual.source == item.source && atual.id == item.id);
        let dica = if existe {
            "Remover dos favoritos"
        } else {
            "Adicionar aos favoritos"
        };
        div()
            .id(SharedString::from(format!("favoritar-{}", item.chave())))
            .size(px(36.))
            .rounded_xl()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(rgba(0xffffff0d))
            .text_color(rgba(0xffffff66))
            .hover(|estilo| estilo.bg(rgba(0xffffff1a)).text_color(rgba(0xffffffb3)))
            .when(existe, |botao| {
                botao.bg(rgba(0xec489933)).text_color(rgb(0xf472b6))
            })
            .child(icone("coracao", 16.))
            .tooltip(move |_, app| app.new(|_| Dica(dica)).into())
            .on_click(cx.listener(move |tela, _, _, cx| {
                cx.stop_propagation();
                tela.editar_favorito(Edicao::Favorito(item.clone(), !existe), cx)
            }))
    }

    fn iniciar_nome_favorito(
        &mut self,
        grupo: Option<&GrupoFavoritos>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.favoritos.editando = Some(grupo.map(|g| g.id.clone()));
        let nome = grupo.map_or("Novo Grupo", |g| g.nome.as_str()).to_owned();
        self.favoritos.nome_grupo.update(cx, |campo, cx| {
            campo.set_value(nome, janela, cx);
            campo.focus(janela, cx);
            janela.on_next_frame(|w, cx| {
                w.dispatch_action(Box::new(gpui_component::input::SelectAll), cx)
            });
        });
        cx.notify();
    }

    fn salvar_nome_favorito(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.favoritos.editando.clone() else {
            return;
        };
        let nome = self.favoritos.nome_grupo.read(cx).value().trim().to_owned();
        if nome.is_empty() {
            return;
        }
        let edicao = match id {
            Some(id) => Edicao::Renomear(id, nome),
            None => Edicao::CriarGrupo(nome),
        };
        self.editar_favorito(edicao, cx);
    }

    fn confirmar_exclusao_grupo(
        &mut self,
        grupo: &GrupoFavoritos,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = grupo.id.clone();
        let geracao = self.favoritos.geracao;
        let resposta = janela.prompt(
            gpui::PromptLevel::Warning,
            "Excluir grupo?",
            Some(&format!(
                "Os favoritos de “{}” serão movidos para outro grupo.",
                grupo.nome
            )),
            &["Cancelar", "Excluir grupo"],
            cx,
        );
        cx.spawn(async move |tela, cx| {
            if resposta.await == Ok(1) {
                let _ = tela.update(cx, |t, cx| {
                    if t.favoritos.geracao == geracao {
                        t.editar_favorito(Edicao::ExcluirGrupo(id), cx);
                    }
                });
            }
        })
        .detach();
    }
}

mod tela;

pub(super) fn item_do_resultado(projeto: &ModSearchResult, tipo: &str) -> Option<ProjetoFavorito> {
    let fonte = match projeto.platform {
        ModPlatform::Modrinth => "modrinth",
        ModPlatform::CurseForge => "curseforge",
        ModPlatform::Ftb => return None,
    };
    Some(ProjetoFavorito {
        id: projeto.id.clone(),
        source: fonte.into(),
        title: projeto.name.clone(),
        description: projeto.description.clone(),
        icon_url: projeto.icon_url.clone().unwrap_or_default(),
        author: projeto.author.clone(),
        tipo: projeto.project_type.as_deref().unwrap_or(tipo).to_owned(),
        slug: projeto.slug.clone().unwrap_or_else(|| projeto.id.clone()),
        downloads: projeto.download_count,
    })
}
