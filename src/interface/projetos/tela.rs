use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, AppContext, Context, Div, ElementId, FontWeight, InteractiveElement,
    ObjectFit, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled,
    StyledImage, Window,
};
use gpui_component::input::Input;

use super::{
    dados, Aba, Campo, Conteudo, Decisao, Editor, EstadoProjeto, Etapa, Launcher, Projeto,
};
use crate::interface::{
    assets,
    componentes::{icone, painel, Dica},
    explorar::campo_busca,
    projeto, rolagem,
};

#[derive(Clone, Copy)]
enum Estilo {
    Comum,
    Destaque,
    Perigo,
}

fn botao(
    id: impl Into<ElementId>,
    texto: impl Into<SharedString>,
    figura: Option<&'static str>,
    estilo: Estilo,
    habilitado: bool,
    executar: impl Fn(&mut Launcher, &mut Window, &mut Context<Launcher>) + 'static,
    cx: &mut Context<Launcher>,
) -> Stateful<Div> {
    let (fundo, borda, texto_cor, passar) = match estilo {
        Estilo::Comum => (0x242424, 0x393939, 0xc8c8c8, 0x2a2a2a),
        Estilo::Destaque => (0x142c25, 0x235348, 0x57cbb0, 0x1b3b32),
        Estilo::Perigo => (0x2d1e1e, 0x623636, 0xf39595, 0x3d2121),
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .flex_shrink_0()
        .px_3()
        .py_2()
        .border_1()
        .border_color(rgb(borda))
        .bg(rgb(fundo))
        .text_color(rgb(texto_cor))
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .children(figura.map(|figura| icone(figura, 14.)))
        .child(texto.into())
        .when(habilitado, |b| {
            b.focusable()
                .tab_stop(true)
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(passar)))
                .on_click(cx.listener(move |tela, _, janela, cx| executar(tela, janela, cx)))
        })
        .when(!habilitado, |b| b.opacity(0.45))
}

fn ferramenta(
    titulo: &'static str,
    figura: &'static str,
    habilitado: bool,
    executar: impl Fn(&mut Launcher, &mut Window, &mut Context<Launcher>) + 'static,
    cx: &mut Context<Launcher>,
) -> Stateful<Div> {
    div()
        .id(figura)
        .size(px(32.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(0xaaaaaa))
        .child(icone(figura, 16.))
        .tooltip(move |_, app| app.new(|_| Dica(titulo)).into())
        .when(habilitado, |b| {
            b.focusable()
                .tab_stop(true)
                .cursor_pointer()
                .hover(|s| s.bg(rgb(0x20342e)).text_color(rgb(0x57cbb0)))
                .on_click(cx.listener(move |tela, _, janela, cx| executar(tela, janela, cx)))
        })
        .when(!habilitado, |b| b.opacity(0.5))
}

fn campo_rotulado(rotulo: &'static str, campo: &Campo, habilitado: bool) -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().text_color(rgba(0xffffff99)).child(rotulo))
        .child(
            painel()
                .bg(rgb(0x1e1e1e))
                .child(Input::new(campo).appearance(false).disabled(!habilitado)),
        )
}

fn texto_secundario(texto: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgba(0xffffff8c))
        .child(texto.into())
}

fn estado_projeto(estado: EstadoProjeto) -> Div {
    let (tom, fundo) = match estado {
        EstadoProjeto::Rascunho | EstadoProjeto::Retirado => (0xb0b0b0, 0x282828),
        EstadoProjeto::Pendente => (0xf7ce88, 0x382c1a),
        EstadoProjeto::Publicado => (0x6ee7b7, 0x163729),
        EstadoProjeto::Rejeitado => (0xfca5a5, 0x422424),
    };
    div()
        .px_2()
        .py_1()
        .rounded(px(4.))
        .bg(rgb(fundo))
        .text_color(rgb(tom))
        .text_size(px(11.))
        .child(estado.rotulo())
}

impl Launcher {
    pub(in crate::interface) fn render_projetos(
        &self,
        largura: gpui::Pixels,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let estado = &self.projetos;
        let livre = !estado.ocupado;
        if estado.perfil.is_none() {
            return painel()
                .p_5()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgba(0xffffffa6))
                        .child("Entre na sua conta Dome para gerenciar seus projetos."),
                )
                .child(botao(
                    "entrar-projetos",
                    "Entrar",
                    None,
                    Estilo::Destaque,
                    !self.social_dome.conectando,
                    |tela, _, cx| tela.iniciar_social(cx),
                    cx,
                ))
                .children(
                    self.social_dome
                        .erro
                        .as_ref()
                        .map(|erro| texto_secundario(erro.clone())),
                );
        }
        let lista = estado.lista.as_ref().and_then(|r| r.as_ref().ok());
        let abas = [
            (Aba::Modpacks, "Modpacks", "pacote"),
            (Aba::Servidores, "Servidores", "globo"),
            (Aba::Moderacao, "Moderação", "escudo"),
        ];
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                painel().flex().gap_1().p_1().children(
                    abas.into_iter()
                        .filter(|(aba, _, _)| {
                            *aba != Aba::Moderacao || lista.is_some_and(|l| l.pode_moderar)
                        })
                        .map(|(aba, rotulo, figura)| {
                            let ativo = estado.aba == aba;
                            div()
                                .id(rotulo)
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_3()
                                .py_2()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgba(0xffffff8c))
                                .when(ativo, |b| b.bg(rgb(0x10b981)).text_color(rgb(0x000000)))
                                .when(livre, |b| {
                                    b.focusable().tab_stop(true).cursor_pointer().on_click(
                                        cx.listener(move |tela, _, janela, cx| {
                                            tela.limpar_editor_projetos();
                                            tela.projetos.aba = aba;
                                            tela.projetos.filtro_estado = None;
                                            tela.projetos.erro = None;
                                            tela.projetos.aviso = None;
                                            tela.projetos
                                                .busca
                                                .update(cx, |c, cx| c.set_value("", janela, cx));
                                            cx.notify();
                                        }),
                                    )
                                })
                                .child(icone(figura, 14.))
                                .child(rotulo)
                        }),
                ),
            )
            .map(|pagina| match &estado.lista {
                None => pagina.child(texto_secundario("Carregando projetos…")),
                Some(Err(erro)) => pagina.child(
                    painel()
                        .p_3()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().flex_1().child(erro.clone()))
                        .child(botao(
                            "recarregar-projetos",
                            "Tentar novamente",
                            Some("recarregar"),
                            Estilo::Comum,
                            livre,
                            |tela, _, cx| tela.carregar_projetos(cx),
                            cx,
                        )),
                ),
                Some(Ok(lista)) => {
                    if let Some(editor) = estado.editor.as_ref().filter(|_| !estado.modal) {
                        return pagina.child(self.render_editor_modpack(editor, janela, cx));
                    }
                    let filtro = estado.busca.read(cx).value().trim().to_lowercase();
                    let projetos: Vec<_> = lista
                        .projetos
                        .iter()
                        .filter(|p| {
                            let proprio = p.dono == lista.perfil_id;
                            let servidor = p.tipo == "servidor";
                            let aba = match estado.aba {
                                Aba::Modpacks => proprio && !servidor,
                                Aba::Servidores => proprio && servidor,
                                Aba::Moderacao => {
                                    estado.filtro_estado.is_none_or(|e| e == p.estado)
                                }
                            };
                            aba && format!(
                                "{} {} {}",
                                p.nome,
                                p.autor,
                                p.endereco.as_deref().unwrap_or_default()
                            )
                            .to_lowercase()
                            .contains(&filtro)
                        })
                        .collect();
                    pagina.child(self.render_lista_projetos(projetos, largura, cx))
                }
            })
    }

    fn feedback_projeto(&self) -> Div {
        let estado = &self.projetos;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children(estado.erro.as_ref().map(|erro| {
                div()
                    .text_sm()
                    .text_color(rgb(0xf39595))
                    .child(erro.clone())
            }))
            .children(estado.aviso.as_ref().map(|aviso| {
                div()
                    .text_sm()
                    .text_color(rgb(0x6ee7b7))
                    .child(aviso.clone())
            }))
            .when(estado.ocupado, |area| {
                area.child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .text_xs()
                        .child(icone("carregando", 14.))
                        .child("Preparando e enviando…"),
                )
            })
    }

    fn render_lista_projetos(
        &self,
        projetos: Vec<&Projeto>,
        _largura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> Div {
        let estado = &self.projetos;
        let modpacks = estado.aba == Aba::Modpacks;
        let servidores = estado.aba == Aba::Servidores;
        let moderando = estado.aba == Aba::Moderacao;
        let editar = estado.permitido() && !estado.ocupado;
        let titulo = match estado.aba {
            Aba::Modpacks => "Meus modpacks",
            Aba::Servidores => "Meus servidores",
            Aba::Moderacao => "Fila de moderação",
        };
        let novo = if modpacks {
            "Novo modpack"
        } else {
            "Novo servidor"
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_4()
            .when(modpacks, |p| p.p_6())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::BOLD)
                            .child(titulo),
                    )
                    .when(!moderando, |p| {
                        p.child(botao(
                            "novo-projeto",
                            novo,
                            Some("mais"),
                            Estilo::Destaque,
                            editar,
                            move |tela, janela, cx| {
                                if modpacks {
                                    tela.abrir_editor_projeto(None, janela, cx);
                                } else {
                                    tela.abrir_editor_servidor(None, janela, cx);
                                }
                            },
                            cx,
                        ))
                    }),
            )
            .child(self.feedback_projeto())
            .when(!moderando && !estado.permitido(), |p| {
                p.child(texto_secundario(
                    "A publicação de projetos está desativada para o seu perfil.",
                ))
            })
            .child(div().flex().gap_2().child(campo_busca(&estado.busca)))
            .when(moderando, |p| {
                p.child(
                    div().flex().flex_wrap().gap_2().children(
                        [
                            None,
                            Some(EstadoProjeto::Rascunho),
                            Some(EstadoProjeto::Pendente),
                            Some(EstadoProjeto::Publicado),
                            Some(EstadoProjeto::Rejeitado),
                            Some(EstadoProjeto::Retirado),
                        ]
                        .into_iter()
                        .map(|filtro| {
                            let nome = filtro.map_or("Todos os estados", EstadoProjeto::rotulo);
                            botao(
                                nome,
                                nome,
                                None,
                                if estado.filtro_estado == filtro {
                                    Estilo::Destaque
                                } else {
                                    Estilo::Comum
                                },
                                !estado.ocupado,
                                move |tela, _, cx| {
                                    tela.projetos.filtro_estado = filtro;
                                    tela.projetos.menu = None;
                                    cx.notify();
                                },
                                cx,
                            )
                        }),
                    ),
                )
            })
            .when(servidores && estado.servidor.is_some(), |p| {
                p.children(estado.servidor.as_ref().map(|formulario| {
                    painel()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(campo_rotulado("Nome", &formulario.nome, editar))
                        .child(campo_rotulado("Descrição", &formulario.resumo, editar))
                        .child(campo_rotulado(
                            "Endereço Minecraft Java",
                            &formulario.endereco,
                            editar,
                        ))
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(botao(
                                    "cancelar-servidor-dome",
                                    "Cancelar",
                                    None,
                                    Estilo::Comum,
                                    !estado.ocupado,
                                    |tela, _, cx| {
                                        tela.projetos.servidor = None;
                                        cx.notify();
                                    },
                                    cx,
                                ))
                                .child(botao(
                                    "salvar-servidor-dome",
                                    "Salvar rascunho",
                                    Some("salvar"),
                                    Estilo::Destaque,
                                    editar,
                                    |tela, _, cx| tela.salvar_servidor(cx),
                                    cx,
                                )),
                        )
                }))
            })
            .when(projetos.is_empty(), |p| {
                p.child(texto_secundario(if modpacks {
                    "Você ainda não tem modpacks."
                } else {
                    "Nenhum projeto encontrado."
                }))
            })
            .children(
                projetos
                    .into_iter()
                    .map(|projeto| self.cartao_projeto_dome(projeto, editar, cx)),
            )
    }

    fn cartao_projeto_dome(&self, projeto: &Projeto, editar: bool, cx: &mut Context<Self>) -> Div {
        let id = projeto.id.clone();
        let moderando = self.projetos.aba == Aba::Moderacao;
        let modpack = projeto.tipo != "servidor";
        let livre = !self.projetos.ocupado;
        let detalhes = self.projetos.detalhes.as_deref() == Some(&id);
        let menu = self.projetos.menu.as_deref() == Some(&id);
        let estado = projeto.estado;
        let imagem = projeto.imagem.clone();
        painel().p_4().w_full().flex().flex_col().gap_3().bg(rgb(0x1b1b1b))
            .child(div().flex().items_start().gap_3()
                .child(div().size(px(52.)).rounded(px(8.)).overflow_hidden().flex_shrink_0().flex().items_center().justify_center()
                    .bg(rgba(0xffffff0d)).map(|area| {
                        if let Some(imagem) = imagem { area.child(img(imagem).size_full().object_fit(ObjectFit::Cover)) }
                        else if modpack { area.child(img(assets::icone_dome()).size_full().object_fit(ObjectFit::Cover)) }
                        else { area.child(icone("globo", 21.)) }
                    }))
                .child(div().flex_1().min_w_0().flex().flex_col().gap_1()
                    .child(div().flex().gap_2().items_center().flex_wrap()
                        .child(div().font_weight(FontWeight::BOLD).child(projeto.nome.clone()))
                        .child(estado_projeto(estado)))
                    .when(moderando, |p| p.child(texto_secundario(format!("{} · {}", projeto.autor, if modpack { "Modpack" } else { "Servidor" }))))
                    .children(projeto.endereco.as_ref().map(|endereco| texto_secundario(endereco.clone()))))
                .when(moderando && matches!(estado, EstadoProjeto::Pendente | EstadoProjeto::Publicado), |p| {
                    let id = id.clone();
                    p.child(botao(SharedString::from(format!("menu-moderar-{}", id)), "⋮", None, Estilo::Comum, livre,
                        move |tela, _, cx| { tela.projetos.menu = (tela.projetos.menu.as_ref() != Some(&id)).then(|| id.clone()); cx.notify(); }, cx))
                }))
            .when(!projeto.descricao.is_empty(), |p| p.child(div().text_sm().text_color(rgba(0xffffffb3)).child(projeto.descricao.clone())))
            .when(!projeto.motivo.is_empty(), |p| p.child(texto_secundario(format!("Nota da moderação: {}", projeto.motivo))))
            .when(moderando, |p| {
                let codigo = id.clone();
                p.child(botao(SharedString::from(format!("revisar-projeto-{}", id)),
                    if detalhes { "Ocultar detalhes" } else { "Revisar conteúdo" }, Some("lista"), Estilo::Comum, livre,
                    move |tela, _, cx| {
                        tela.projetos.detalhes = (tela.projetos.detalhes.as_ref() != Some(&codigo)).then(|| codigo.clone());
                        cx.notify();
                    }, cx))
            })
            .when(moderando && detalhes, |p| {
                p.child(rolagem::suave(SharedString::from(format!("revisao-dome-{}", id)), div().max_h(px(256.)).p_2()
                    .flex().flex_col().gap_2()
                    .when(!projeto.corpo.is_empty(), |p| p.child(projeto.corpo.clone()))
                    .children(projeto.versoes.iter().map(|v| texto_secundario(format!("{} · Minecraft {} · {}", v.numero, v.minecraft, v.loader))))))
            })
            .when(moderando && modpack && estado == EstadoProjeto::Rascunho && !projeto.versoes.is_empty(), |p| {
                let projeto = projeto.clone();
                p.child(botao(SharedString::from(format!("publicar-rascunho-{}", id)), "Publicar", Some("escudo"), Estilo::Destaque, livre,
                    move |tela, janela, cx| tela.pedir_moderacao(projeto.clone(), Decisao::Aprovar, true, janela, cx), cx))
            })
            .when(moderando && menu, |p| {
                let opcoes = if estado == EstadoProjeto::Pendente {
                    [(Decisao::Aprovar, "Aprovar", true), (Decisao::Rejeitar, "Rejeitar", true)]
                } else {
                    [(Decisao::Retirar, "Retirar do Explorar", false), (Decisao::Retirar, "Retirar com nota", true)]
                };
                p.child(painel().flex().flex_wrap().gap_2().p_2().children(opcoes.into_iter().map(|(acao, rotulo, nota)| {
                    let projeto = projeto.clone();
                    botao(rotulo, rotulo, None, Estilo::Comum, livre,
                        move |tela, janela, cx| tela.pedir_moderacao(projeto.clone(), acao, nota, janela, cx), cx)
                })))
            })
            .when(!moderando, |p| {
                let editar_projeto = projeto.clone();
                let excluir = projeto.clone();
                let enviar = projeto.clone();
                let retirar = projeto.clone();
                p.child(div().flex().flex_wrap().gap_2()
                    .child(botao(SharedString::from(format!("editar-projeto-{}", id)), if modpack { "Gerenciar" } else { "Editar" },
                        Some("lapis"), Estilo::Comum, if modpack { livre } else { editar },
                        move |tela, janela, cx| {
                            if modpack { tela.abrir_editor_projeto(Some(editar_projeto.clone()), janela, cx); }
                            else { tela.abrir_editor_servidor(Some(editar_projeto.clone()), janela, cx); }
                        }, cx))
                    .when(!modpack && estado == EstadoProjeto::Publicado, |p| p.child(
                        botao(SharedString::from(format!("retirar-servidor-{}", id)), "Retirar do Explorar", None, Estilo::Comum, editar,
                            move |tela, _, cx| tela.pedir_retirada_projeto(&retirar, cx), cx)))
                    .when(!modpack && !matches!(estado, EstadoProjeto::Pendente | EstadoProjeto::Publicado), |p| p.child(
                        botao(SharedString::from(format!("enviar-servidor-{}", id)), "Enviar para análise", None, Estilo::Destaque, editar,
                            move |tela, _, cx| tela.enviar_analise(&enviar, cx), cx)))
                    .child(botao(SharedString::from(format!("excluir-projeto-{}", id)), "Excluir", Some("lixeira"),
                        Estilo::Perigo, editar, move |tela, _, cx| tela.pedir_exclusao_projeto(&excluir, None, cx), cx)))
            })
            .children(self.projetos.moderar.as_ref().filter(|pedido| pedido.projeto.id == id).map(|pedido| {
                painel().p_3().flex().flex_col().gap_3()
                    .map(|area| match &pedido.nota {
                        Some(nota) => area.child(campo_rotulado("Nota para o autor (opcional)", nota, livre)),
                        None => area.child("Retirar este projeto do Explorar sem deixar uma nota para o autor?"),
                    })
                    .child(div().flex().gap_2()
                        .child(botao("cancelar-moderacao", "Cancelar", None, Estilo::Comum, livre,
                            |tela, _, cx| { tela.projetos.moderar = None; cx.notify(); }, cx))
                        .child(botao("confirmar-moderacao", pedido.decisao.confirmar(), Some("escudo"), Estilo::Destaque,
                            livre, |tela, _, cx| tela.moderar_projeto(cx), cx)))
            }))
    }

    fn render_editor_modpack(
        &self,
        editor: &Editor,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let editar = self.projetos.permitido() && !self.projetos.ocupado && !editor.anexando;
        let livre = !self.projetos.ocupado;
        let novo = editor.projeto.is_none();
        let etapas = editor.etapas();
        let etapa_atual = etapas.iter().position(|e| *e == editor.etapa).unwrap_or(0);
        div()
            .flex()
            .flex_col()
            .gap_5()
            .p_6()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .min_w_0()
                            .child(botao(
                                "voltar-editor-modpack",
                                "Voltar",
                                Some("setaEsquerda"),
                                Estilo::Comum,
                                livre,
                                |tela, _, cx| {
                                    tela.limpar_editor_projetos();
                                    tela.projetos.erro = None;
                                    tela.projetos.aviso = None;
                                    cx.notify();
                                },
                                cx,
                            ))
                            .child(
                                div()
                                    .text_size(px(22.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(
                                        editor
                                            .projeto
                                            .as_ref()
                                            .map_or("Novo modpack".to_owned(), |p| p.nome.clone()),
                                    ),
                            ),
                    )
                    .when(novo, |p| {
                        p.child(texto_secundario(format!(
                            "{} / {}",
                            etapa_atual + 1,
                            etapas.len()
                        )))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .border_b_1()
                    .border_color(rgb(0x333333))
                    .children(etapas.iter().copied().enumerate().map(|(indice, etapa)| {
                        let ativa = editor.etapa == etapa;
                        botao(
                            etapa.titulo(),
                            if novo {
                                format!("{}  {}", indice + 1, etapa.titulo())
                            } else {
                                etapa.titulo().into()
                            },
                            None,
                            if ativa {
                                Estilo::Destaque
                            } else {
                                Estilo::Comum
                            },
                            livre
                                && (!novo || etapa == Etapa::Conteudo || editor.conteudo.is_some()),
                            move |tela, _, cx| {
                                if let Some(editor) = tela.projetos.editor.as_mut() {
                                    tela.videos_descricao.clear();
                                    editor.corpo.update(cx, |c, _| c.interromper_video());
                                    editor.etapa = etapa;
                                }
                                tela.projetos.erro = None;
                                cx.notify();
                            },
                            cx,
                        )
                    })),
            )
            .child(self.feedback_projeto())
            .child(match editor.etapa {
                Etapa::Conteudo => self.render_conteudo_modpack(editor, editar, cx),
                Etapa::Informacoes => self.render_informacoes_modpack(editor, editar, cx),
                Etapa::Descricao => self.render_descricao_modpack(editor, editar, janela, cx),
                Etapa::Versao => self.render_campos_versao(editor, editar, cx),
                Etapa::Revisao => self.render_revisao_modpack(editor, cx),
                Etapa::Versoes => self.render_versoes_modpack(editor, editar, cx),
                Etapa::Configuracoes => self.render_configuracao_modpack(editor, editar, cx),
            })
            .when(novo, |p| {
                p.child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .when(etapa_atual > 0, |p| {
                            p.child(botao(
                                "etapa-anterior",
                                "Voltar etapa",
                                Some("setaEsquerda"),
                                Estilo::Comum,
                                editar,
                                |tela, _, cx| tela.mover_etapa(-1, cx),
                                cx,
                            ))
                        })
                        .map(|p| {
                            if editor.etapa == Etapa::Revisao {
                                p.child(botao(
                                    "publicar-modpack",
                                    "Enviar para análise",
                                    Some("upload"),
                                    Estilo::Destaque,
                                    editar,
                                    |tela, janela, cx| tela.publicar_projeto(janela, cx),
                                    cx,
                                ))
                            } else {
                                p.child(botao(
                                    "continuar-etapa",
                                    "Continuar",
                                    Some("setaDireita"),
                                    Estilo::Destaque,
                                    editar,
                                    |tela, _, cx| tela.mover_etapa(1, cx),
                                    cx,
                                ))
                            }
                        }),
                )
            })
            .when(
                !novo && matches!(editor.etapa, Etapa::Informacoes | Etapa::Descricao),
                |p| {
                    p.child(div().flex().justify_end().child(botao(
                        "salvar-edicao-modpack",
                        "Salvar alterações",
                        Some("salvar"),
                        Estilo::Destaque,
                        editar,
                        |tela, _, cx| tela.salvar_apresentacao(cx),
                        cx,
                    )))
                },
            )
    }

    fn render_informacoes_modpack(
        &self,
        editor: &Editor,
        editar: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(campo_rotulado("Nome do modpack", &editor.nome, editar))
            .child(campo_rotulado("Resumo", &editor.resumo, editar))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .size(px(84.))
                            .rounded(px(12.))
                            .overflow_hidden()
                            .child(
                                img(editor
                                    .previa_foto
                                    .clone()
                                    .map_or_else(assets::icone_dome, gpui::ImageSource::from))
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                            ),
                    )
                    .child(botao(
                        "foto-projeto",
                        "Editar ícone",
                        Some("imagem"),
                        Estilo::Comum,
                        editar && !editor.foto_pendente,
                        |tela, janela, cx| tela.abrir_editor_icone_projeto(janela, cx),
                        cx,
                    ))
                    .when(editor.foto_pendente, |p| {
                        p.child(texto_secundario("Preparando foto…"))
                    }),
            )
    }

    fn render_descricao_modpack(
        &self,
        editor: &Editor,
        editar: bool,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let corpo = editor.corpo.read(cx).value().to_owned();
        let editar_corpo = editar && editor.link_descricao.is_none();
        div()
            .flex()
            .flex_col()
            .gap_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_3()
                    .gap_2()
                    .child(div().font_weight(FontWeight::BOLD).child("Descrição"))
                    .child(div().flex().gap_2().child(botao(
                        "previa-descricao-projeto",
                        if editor.previa_descricao {
                            "Editar descrição"
                        } else {
                            "Prévia"
                        },
                        Some("lista"),
                        Estilo::Comum,
                        true,
                        |tela, _, cx| {
                            if let Some(editor) = tela.projetos.editor.as_mut() {
                                editor.corpo.update(cx, |c, _| c.interromper_video());
                                editor.previa_descricao = !editor.previa_descricao;
                                editor.link_descricao = None;
                                tela.videos_descricao.clear();
                            }
                            cx.notify();
                        },
                        cx,
                    ))),
            )
            .when(!editor.previa_descricao, |area| {
                use super::descricao::Formato;
                area.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .p_2()
                        .bg(rgb(0x181818))
                        .border_1()
                        .border_color(rgb(0x383838))
                        .children(
                            [
                                (Formato::Negrito, "Negrito", "editor-Bold"),
                                (Formato::Italico, "Itálico", "editor-Italic"),
                                (Formato::Titulo, "Título", "editor-Heading2"),
                                (Formato::Lista, "Lista", "editor-List"),
                                (Formato::Numerada, "Lista numerada", "editor-ListOrdered"),
                                (Formato::Citacao, "Citação", "editor-Quote"),
                            ]
                            .map(|(formato, titulo, figura)| {
                                ferramenta(
                                    titulo,
                                    figura,
                                    editar_corpo,
                                    move |tela, janela, cx| {
                                        tela.formatar_descricao(formato, janela, cx)
                                    },
                                    cx,
                                )
                            }),
                        )
                        .child(ferramenta(
                            "Link",
                            "editor-Link",
                            editar_corpo,
                            Launcher::abrir_link_descricao,
                            cx,
                        ))
                        .children(
                            [
                                ("left", "Alinhar à esquerda", "editor-AlignLeft"),
                                ("center", "Centralizar", "editor-AlignCenter"),
                                ("right", "Alinhar à direita", "editor-AlignRight"),
                            ]
                            .map(|(lado, titulo, figura)| {
                                ferramenta(
                                    titulo,
                                    figura,
                                    editar_corpo,
                                    move |tela, janela, cx| {
                                        tela.formatar_descricao(Formato::Alinhar(lado), janela, cx)
                                    },
                                    cx,
                                )
                            }),
                        )
                        .children(
                            [
                                (false, "Desfazer", "editor-Undo2"),
                                (true, "Refazer", "editor-Redo2"),
                            ]
                            .map(|(refazer, titulo, figura)| {
                                ferramenta(
                                    titulo,
                                    figura,
                                    editar_corpo,
                                    move |tela, janela, cx| {
                                        let Some(editor) = &tela.projetos.editor else {
                                            return;
                                        };
                                        editor.corpo.update(cx, |campo, cx| {
                                            campo.historico(refazer, janela, cx)
                                        });
                                    },
                                    cx,
                                )
                            }),
                        )
                        .children(
                            [
                                (false, "Anexar imagem", "editor-ImagePlus"),
                                (true, "Anexar vídeo", "editor-Video"),
                            ]
                            .map(|(video, titulo, figura)| {
                                ferramenta(
                                    titulo,
                                    figura,
                                    editar_corpo,
                                    move |tela, janela, cx| {
                                        tela.escolher_midia_projeto(video, janela, cx)
                                    },
                                    cx,
                                )
                            }),
                        ),
                )
                .when(editor.anexando, |area| {
                    area.child(texto_secundario("Enviando anexo..."))
                })
                .children(editor.link_descricao.as_ref().map(|(endereco, _)| {
                    div()
                        .flex()
                        .items_end()
                        .gap_2()
                        .child(div().flex_1().child(campo_rotulado(
                            "Endereço do link",
                            endereco,
                            editar,
                        )))
                        .child(botao(
                            "aplicar-vinculo-descricao",
                            "Aplicar link",
                            None,
                            Estilo::Destaque,
                            editar,
                            |tela, janela, cx| tela.inserir_link_descricao(janela, cx),
                            cx,
                        ))
                        .child(botao(
                            "cancelar-vinculo-descricao",
                            "Cancelar",
                            None,
                            Estilo::Comum,
                            editar,
                            |tela, janela, cx| {
                                if let Some(editor) = tela.projetos.editor.as_mut() {
                                    editor.link_descricao = None;
                                    editor.corpo.update(cx, |campo, cx| campo.focus(janela, cx));
                                    tela.projetos.erro = None;
                                    cx.notify();
                                }
                            },
                            cx,
                        ))
                }))
            })
            .map(|p| {
                if editor.previa_descricao {
                    p.child(if corpo.trim().is_empty() {
                        div()
                            .p_3()
                            .child("Escreva uma descrição para visualizar a prévia.")
                    } else {
                        div().p_3().child(self.descricao_com_videos(
                            "previa-descricao",
                            &projeto::formatar_descricao_projeto(&corpo),
                            janela,
                            cx,
                        ))
                    })
                } else {
                    p.child(
                        div()
                            .min_h(px(300.))
                            .bg(rgb(0x181818))
                            .border_b_1()
                            .border_l_1()
                            .border_r_1()
                            .border_color(rgb(0x383838))
                            .child({
                                editor
                                    .corpo
                                    .update(cx, |campo, _| campo.habilitado = editar_corpo);
                                editor.corpo.clone()
                            }),
                    )
                }
            })
    }

    fn render_conteudo_modpack(
        &self,
        editor: &Editor,
        editar: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let filtro = editor
            .busca_instancia
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let instancias: Vec<_> = self
            .instancias
            .iter()
            .filter(|instancia| {
                self.pode_publicar_instancia(&instancia.id)
                    && instancia.name.to_lowercase().contains(&filtro)
            })
            .collect();
        let id = editor.conteudo.as_ref().and_then(|fonte| match fonte {
            Conteudo::Instancia(id) => Some(id),
            Conteudo::Arquivo(_) => None,
        });
        let anexado = editor.conteudo.as_ref().and_then(|fonte| match fonte {
            Conteudo::Arquivo(caminho) => Some(dados::nome_arquivo(caminho)),
            Conteudo::Instancia(_) => None,
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child("Instância da biblioteca"),
                    )
                    .child(botao(
                        "anexar-dome",
                        anexado.unwrap_or("Anexar .dome").to_owned(),
                        Some("arquivoTexto"),
                        Estilo::Comum,
                        editar,
                        |tela, _, cx| tela.anexar_modpack(cx),
                        cx,
                    )),
            )
            .child(div().flex().child(campo_busca(&editor.busca_instancia)))
            .when(instancias.is_empty(), |p| {
                p.child(texto_secundario(if filtro.is_empty() {
                    "Nenhuma instância própria disponível."
                } else {
                    "Nenhuma instância encontrada."
                }))
            })
            .child(rolagem::suave(
                "instancias-publicaveis",
                div().max_h(px(192.)).flex().flex_wrap().gap_2().children(
                    instancias.into_iter().map(|instancia| {
                        let chave = instancia.id.clone();
                        botao(
                            SharedString::from(format!("instancia-publicavel-{}", chave)),
                            instancia.name.clone(),
                            Some("pacote"),
                            if id == Some(&chave) {
                                Estilo::Destaque
                            } else {
                                Estilo::Comum
                            },
                            editar,
                            move |tela, janela, cx| {
                                tela.selecionar_instancia_modpack(&chave, janela, cx)
                            },
                            cx,
                        )
                    }),
                ),
            ))
            .when(id.is_some(), |p| {
                p.child(self.render_arquivos_modpack(editor, editar, cx))
            })
    }

    fn render_arquivos_modpack(
        &self,
        editor: &Editor,
        editar: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(previa) = &editor.previa else {
            return texto_secundario("Lendo arquivos da instância…");
        };
        let previa = match previa {
            Ok(previa) => previa,
            Err(erro) => {
                return div()
                    .text_sm()
                    .text_color(rgb(0xf39595))
                    .child(erro.clone())
            }
        };
        let mut pastas = std::collections::BTreeMap::<&str, Vec<_>>::new();
        for arquivo in previa
            .arquivos
            .iter()
            .filter(|arquivo| dados::caminho_publicavel(&arquivo.caminho))
        {
            pastas
                .entry(arquivo.caminho.split('/').next().unwrap_or_default())
                .or_default()
                .push(arquivo);
        }
        let selecionados: Vec<_> = previa
            .arquivos
            .iter()
            .filter(|a| editor.selecionados.contains(&a.caminho))
            .collect();
        let embutidos = selecionados
            .iter()
            .filter(|a| dados::caminho_publicavel(&a.caminho))
            .map(|a| a.tamanho_bytes)
            .sum::<u64>();
        let contar = |pasta: &str| {
            previa
                .arquivos
                .iter()
                .filter(|a| a.caminho.starts_with(&format!("{pasta}/")))
                .count()
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                painel()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .border_1()
                    .border_color(rgb(0x2f4a2f))
                    .bg(rgb(0x182418))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child("Já incluídos automaticamente"),
                    )
                    .child(div().text_sm().text_color(rgb(0xb9d8b9)).child(format!(
                        "{} mods · {} resourcepacks · {} shaders",
                        contar("mods"),
                        contar("resourcepacks"),
                        contar("shaderpacks")
                    )))
                    .child(texto_secundario(
                        "Não precisa selecionar mods, resourcepacks nem shaders: eles sempre entram no modpack. \
                         O launcher referencia cada um pelo Modrinth ou pelo CurseForge, e o que não estiver em \
                         nenhum dos dois é hospedado pela Dome. Quem instalar baixa tudo automaticamente.",
                    )),
            )
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child("Configurações enviadas no pacote (opcional)"),
            )
            .when(pastas.is_empty(), |p| {
                p.child(texto_secundario(
                    "A instância não tem configurações para enviar.",
                ))
            })
            .child(rolagem::suave(
                "arquivos-modpack",
                painel()
                    .p_2()
                    .max_h(px(250.))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(pastas.into_iter().map(|(pasta, arquivos)| {
                        let caminhos: Vec<_> = arquivos.iter().map(|a| a.caminho.clone()).collect();
                        let selecionada = caminhos.iter().all(|c| editor.selecionados.contains(c));
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(botao(
                                SharedString::from(format!("pasta-modpack-{}", pasta)),
                                format!("{pasta} ({})", caminhos.len()),
                                Some(if selecionada { "checagem" } else { "pasta" }),
                                if selecionada {
                                    Estilo::Destaque
                                } else {
                                    Estilo::Comum
                                },
                                editar,
                                move |tela, _, cx| {
                                    if let Some(editor) = tela.projetos.editor.as_mut() {
                                        for caminho in &caminhos {
                                            if selecionada {
                                                editor.selecionados.remove(caminho);
                                            } else {
                                                editor.selecionados.insert(caminho.clone());
                                            }
                                        }
                                        cx.notify();
                                    }
                                },
                                cx,
                            ))
                            .children(arquivos.into_iter().filter(|a| a.caminho != pasta).map(
                                |arquivo| {
                                    let chave = arquivo.caminho.clone();
                                    let selecionado = editor.selecionados.contains(&chave);
                                    div().pl_4().child(botao(
                                        SharedString::from(format!("arquivo-modpack-{}", chave)),
                                        chave.clone(),
                                        Some(if selecionado {
                                            "checagem"
                                        } else {
                                            "arquivoTexto"
                                        }),
                                        if selecionado {
                                            Estilo::Destaque
                                        } else {
                                            Estilo::Comum
                                        },
                                        editar,
                                        move |tela, _, cx| {
                                            if let Some(editor) = tela.projetos.editor.as_mut() {
                                                if !editor.selecionados.remove(&chave) {
                                                    editor.selecionados.insert(chave.clone());
                                                }
                                                cx.notify();
                                            }
                                        },
                                        cx,
                                    ))
                                },
                            ))
                    })),
            ))
            .child(texto_secundario(format!(
                "{} arquivos de configuração · {:.1} MiB de até 64 MiB",
                selecionados
                    .iter()
                    .filter(|a| dados::caminho_publicavel(&a.caminho))
                    .count(),
                embutidos as f64 / 1_048_576.,
            )))
    }

    fn render_campos_versao(&self, editor: &Editor, editar: bool, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(campo_rotulado("Número da versão", &editor.numero, editar).flex_1())
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_sm().text_color(rgba(0xffffff99)).child("Canal"))
                            .child(
                                div().flex().gap_1().children(
                                    [("release", "Estável"), ("beta", "Beta"), ("alpha", "Alpha")]
                                        .into_iter()
                                        .map(|(canal, rotulo)| {
                                            botao(
                                                rotulo,
                                                rotulo,
                                                None,
                                                if editor.canal == canal {
                                                    Estilo::Destaque
                                                } else {
                                                    Estilo::Comum
                                                },
                                                editar,
                                                move |tela, _, cx| {
                                                    if let Some(editor) =
                                                        tela.projetos.editor.as_mut()
                                                    {
                                                        editor.canal = canal;
                                                    }
                                                    cx.notify();
                                                },
                                                cx,
                                            )
                                        }),
                                ),
                            ),
                    ),
            )
            .child(campo_rotulado("Notas da versão", &editor.notas, editar))
    }

    fn render_revisao_modpack(&self, editor: &Editor, cx: &mut Context<Self>) -> Div {
        let nome = editor.nome.read(cx).value().trim().to_owned();
        let resumo = editor.resumo.read(cx).value().trim().to_owned();
        let numero = editor.numero.read(cx).value().trim().to_owned();
        let origem = editor.conteudo.as_ref().map(|origem| match origem {
            Conteudo::Arquivo(caminho) => dados::nome_arquivo(caminho).to_owned(),
            Conteudo::Instancia(id) => self
                .instancias
                .iter()
                .find(|i| &i.id == id)
                .map_or(id.clone(), |i| i.name.clone()),
        });
        painel()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(if nome.is_empty() {
                        "Sem nome".into()
                    } else {
                        nome
                    }),
            )
            .child(texto_secundario(resumo))
            .children(origem.map(|origem| texto_secundario(format!("Conteúdo · {origem}"))))
            .child(texto_secundario(format!(
                "Versão {numero} · {}",
                rotulo_canal(editor.canal)
            )))
            .child(texto_secundario(
                "O modpack aparecerá no Explorar depois da aprovação.",
            ))
    }

    fn render_versoes_modpack(&self, editor: &Editor, editar: bool, cx: &mut Context<Self>) -> Div {
        let mut painel_versoes = div().flex().flex_col().gap_3().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().font_weight(FontWeight::BOLD).child("Versões"))
                .child(botao(
                    "nova-versao",
                    if editor.nova_versao {
                        "Cancelar nova versão"
                    } else {
                        "Nova versão"
                    },
                    Some("mais"),
                    Estilo::Destaque,
                    editar,
                    |tela, _, cx| {
                        if let Some(editor) = tela.projetos.editor.as_mut() {
                            editor.nova_versao = !editor.nova_versao;
                        }
                        cx.notify();
                    },
                    cx,
                )),
        );
        match &editor.versoes {
            None => painel_versoes = painel_versoes.child(texto_secundario("Carregando versões…")),
            Some(Err(erro)) => {
                painel_versoes = painel_versoes.child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xf39595))
                        .child(erro.clone()),
                )
            }
            Some(Ok(versoes)) if versoes.is_empty() => {
                painel_versoes = painel_versoes.child(texto_secundario("Nenhuma versão enviada."))
            }
            Some(Ok(versoes)) => {
                painel_versoes = painel_versoes.children(versoes.iter().map(|versao| {
                    let alvo = versao.clone();
                    let projeto = editor.projeto.clone();
                    painel()
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::BOLD)
                                                .child(versao.numero.clone()),
                                        )
                                        .child(texto_secundario(format!(
                                            "{} · Minecraft {} · {}",
                                            rotulo_canal(&versao.canal),
                                            versao.minecraft.join(", "),
                                            versao.loaders.join(", ")
                                        ))),
                                )
                                .child(botao(
                                    SharedString::from(format!("excluir-versao-{}", versao.id)),
                                    "Excluir",
                                    Some("lixeira"),
                                    Estilo::Perigo,
                                    editar,
                                    move |tela, _, cx| {
                                        if let Some(projeto) = &projeto {
                                            tela.pedir_exclusao_projeto(projeto, Some(&alvo), cx);
                                        }
                                    },
                                    cx,
                                )),
                        )
                        .when(!versao.notas.is_empty(), |p| {
                            p.child(texto_secundario(versao.notas.clone()))
                        })
                }));
            }
        }
        painel_versoes.when(editor.nova_versao, |p| {
            p.child(
                painel()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.render_conteudo_modpack(editor, editar, cx))
                    .child(self.render_campos_versao(editor, editar, cx))
                    .child(texto_secundario(
                        "Enviar a versão tira o modpack do Explorar até uma nova aprovação.",
                    ))
                    .child(div().flex().justify_end().child(botao(
                        "publicar-nova-versao",
                        "Enviar para análise",
                        Some("upload"),
                        Estilo::Destaque,
                        editar,
                        |tela, janela, cx| tela.publicar_projeto(janela, cx),
                        cx,
                    ))),
            )
        })
    }

    fn render_configuracao_modpack(
        &self,
        editor: &Editor,
        editar: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(projeto) = editor.projeto.clone() else {
            return div();
        };
        let retirar = projeto.clone();
        let analisar = projeto.clone();
        let estado = projeto.estado;
        painel()
            .p_4()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(div().font_weight(FontWeight::BOLD).child("Disponibilidade"))
            .child(estado_projeto(estado))
            .when(!projeto.motivo.is_empty(), |p| {
                p.child(texto_secundario(format!(
                    "Nota da moderação: {}",
                    projeto.motivo
                )))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .when(estado == EstadoProjeto::Publicado, |p| {
                        p.child(botao(
                            "retirar-modpack",
                            "Retirar do Explorar",
                            None,
                            Estilo::Comum,
                            editar,
                            move |tela, _, cx| tela.pedir_retirada_projeto(&retirar, cx),
                            cx,
                        ))
                    })
                    .when(
                        !matches!(estado, EstadoProjeto::Publicado | EstadoProjeto::Pendente),
                        |p| {
                            p.child(botao(
                                "enviar-modpack",
                                "Enviar para análise",
                                Some("upload"),
                                Estilo::Destaque,
                                editar,
                                move |tela, _, cx| tela.enviar_analise(&analisar, cx),
                                cx,
                            ))
                        },
                    )
                    .child(botao(
                        "excluir-configuracao-modpack",
                        "Excluir projeto",
                        Some("lixeira"),
                        Estilo::Perigo,
                        editar,
                        move |tela, _, cx| tela.pedir_exclusao_projeto(&projeto, None, cx),
                        cx,
                    )),
            )
    }

    pub(in crate::interface) fn sobreposicoes_projetos(
        &self,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let modal = self
            .projetos
            .editor
            .as_ref()
            .filter(|_| self.projetos.modal);
        let confirmacao = self.projetos.confirmacao.as_ref();
        if modal.is_none() && confirmacao.is_none() {
            return div();
        }
        let altura_editor = janela.viewport_size().height * 0.90;
        div()
            .absolute()
            .inset_0()
            .children(modal.map(|editor| {
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_5()
                    .bg(rgba(0x000000c9))
                    .occlude()
                    .child(rolagem::suave(
                        "publicador-biblioteca",
                        painel()
                            .w_full()
                            .max_w(px(900.))
                            .max_h(altura_editor)
                            .bg(rgb(0x171717))
                            .child(self.render_editor_modpack(editor, janela, cx)),
                    ))
            }))
            .children(confirmacao.map(|pedido| {
                let livre = !self.projetos.ocupado;
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_5()
                    .bg(rgba(0x000000c9))
                    .occlude()
                    .child(
                        painel()
                            .w_full()
                            .max_w(px(470.))
                            .p_5()
                            .bg(rgb(0x171717))
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_lg()
                                    .child(pedido.titulo.clone()),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgba(0xffffffb3))
                                    .child(pedido.descricao.clone()),
                            )
                            .child(self.feedback_projeto())
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .gap_2()
                                    .child(botao(
                                        "cancelar-confirmacao-projeto",
                                        "Cancelar",
                                        None,
                                        Estilo::Comum,
                                        livre,
                                        |tela, _, cx| {
                                            tela.projetos.confirmacao = None;
                                            cx.notify();
                                        },
                                        cx,
                                    ))
                                    .child(botao(
                                        "aceitar-confirmacao-projeto",
                                        if pedido.acao == "retirar" {
                                            "Retirar"
                                        } else {
                                            "Excluir"
                                        },
                                        None,
                                        Estilo::Perigo,
                                        livre,
                                        |tela, _, cx| tela.confirmar_projeto(cx),
                                        cx,
                                    )),
                            ),
                    )
            }))
    }
}

fn rotulo_canal(canal: &str) -> &str {
    match canal {
        "release" => "Estável",
        "beta" => "Beta",
        "alpha" => "Alpha",
        _ => canal,
    }
}
