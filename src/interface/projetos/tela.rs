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
    campo_com_altura(rotulo, campo, habilitado, None)
}

fn campo_com_altura(
    rotulo: &'static str,
    campo: &Campo,
    habilitado: bool,
    altura: Option<f32>,
) -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().text_color(rgba(0xffffff99)).child(rotulo))
        .child(
            painel().bg(rgb(0x1e1e1e)).child(
                Input::new(campo)
                    .appearance(false)
                    .disabled(!habilitado)
                    .when_some(altura, |input, h| input.h(px(h))),
            ),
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
            (Aba::Projetos, "Projetos", "pacote"),
            (Aba::Moderacao, "Moderação", "escudo"),
        ];
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_4()
            .when(lista.is_some_and(|l| l.pode_moderar), |pagina| {
                pagina.child(painel().flex().gap_1().p_1().children(abas.into_iter().map(
                    |(aba, rotulo, figura)| {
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
                                b.focusable()
                                    .tab_stop(true)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |tela, _, janela, cx| {
                                        tela.limpar_editor_projetos();
                                        tela.projetos.aba = aba;
                                        tela.projetos.filtro_estado = None;
                                        tela.projetos.erro = None;
                                        tela.projetos.aviso = None;
                                        tela.projetos
                                            .busca
                                            .update(cx, |c, cx| c.set_value("", janela, cx));
                                        cx.notify();
                                    }))
                            })
                            .child(icone(figura, 14.))
                            .child(rotulo)
                    },
                )))
            })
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

                            let aba = match estado.aba {
                                Aba::Projetos => proprio,
                                Aba::Moderacao => {
                                    lista.pode_moderar
                                        && estado.filtro_estado.is_none_or(|e| e == p.estado)
                                }
                            };
                            aba && format!(
                                "{} {} {} {}",
                                p.tipo,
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
        let moderando = estado.aba == Aba::Moderacao;
        let editar = estado.permitido() && !estado.ocupado;
        let titulo = if moderando {
            "Fila de moderação"
        } else {
            "Meus projetos"
        };
        div().w_full().flex().flex_col().gap_4()
            .child(div().flex().flex_wrap().items_center().justify_between().gap_3()
                .child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).child(titulo))
                .when(!moderando, |p| p.child(div().flex().flex_wrap().gap_2()
                    .child(botao("novo-modpack", "Novo modpack", Some("pacote"), Estilo::Destaque, editar && estado.servidor.is_none(), |tela, janela, cx| tela.abrir_editor_projeto(None, janela, cx), cx))
                    .child(botao("novo-servidor", "Novo servidor", Some("globo"), Estilo::Comum, editar && estado.servidor.is_none(), |tela, janela, cx| tela.abrir_editor_servidor(None, janela, cx), cx)))))
            .when(estado.ocupado || estado.erro.is_some() || estado.aviso.is_some(), |p| p.child(self.feedback_projeto()))
            .when(!moderando && !estado.permitido(), |p| {
                p.child(texto_secundario(
                    "A publicação de projetos está desativada para o seu perfil.",
                ))
            })
            .when(estado.servidor.is_none(), |p| p.child(div().flex().gap_2().child(campo_busca(&estado.busca))))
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
            .when(!moderando && estado.servidor.is_some(), |p| {
                p.children(estado.servidor.as_ref().map(|formulario| {
                    painel()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(div().font_weight(FontWeight::BOLD).child(if formulario.id.is_some() { "Editar servidor" } else { "Novo servidor" }))
                        .child(campo_rotulado("Nome", &formulario.nome, editar))
                        .child(campo_com_altura("Descrição", &formulario.resumo, editar, Some(120.)))
                        .child(campo_rotulado(
                            "Endereço Minecraft Java",
                            &formulario.endereco,
                            editar,
                        ))
                        .child(texto_secundario("Modpack do servidor (opcional)"))
                        .child(gpui_component::select::Select::new(&formulario.pacote).w_full())
                        .child(texto_secundario("Escolha uma versão publicada de um modpack seu. Ao jogar, o Dome procura essa versão na biblioteca ou instala uma cópia."))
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
            .when(projetos.is_empty() && estado.servidor.is_none(), |p| {
                p.child(painel().p_5().flex().items_center().gap_3().child(icone("pacote", 20.)).child(texto_secundario(if !moderando && estado.busca.read(cx).value().trim().is_empty() {
                    "Crie um modpack ou um servidor para começar. Você pode vincular os dois depois."
                } else {
                    "Nenhum projeto encontrado."
                })))
            })
            .when(estado.servidor.is_none(), |p| p.children(projetos.into_iter().map(|projeto| self.cartao_projeto_dome(projeto, editar, cx))))
    }

    fn cartao_projeto_dome(&self, projeto: &Projeto, editar: bool, cx: &mut Context<Self>) -> Div {
        let id = projeto.id.clone();
        let moderando = self.projetos.aba == Aba::Moderacao;
        let modpack = projeto.tipo != "servidor";
        let vinculo = projeto.modpack.as_ref().map(|v| {
            self.projetos
                .lista
                .as_ref()
                .and_then(|r| r.as_ref().ok())
                .and_then(|l| l.projetos.iter().find(|p| p.id == v.projeto))
                .and_then(|p| {
                    p.versoes
                        .iter()
                        .find(|item| item.id == v.versao)
                        .map(|item| format!("Modpack: {} · {}", p.nome, item.numero))
                })
                .unwrap_or_else(|| "Modpack indisponível".into())
        });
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
                    .child(texto_secundario(if moderando {format!("{} · {}", projeto.autor, if modpack { "Modpack" } else { "Servidor" })} else if modpack { "Modpack".into() } else { "Servidor Java".into() }))
                    .children(vinculo.map(|nome| div().text_xs().text_color(rgb(0x57cbb0)).child(nome)))
                    .children(projeto.endereco.as_ref().map(|endereco| texto_secundario(endereco.clone()))))
                .when(moderando && (!projeto.dono.is_empty() || estado == EstadoProjeto::Publicado), |p| {
                    let id = id.clone();
                    p.child(botao(SharedString::from(format!("menu-moderar-{}", id)), "⋮", None, Estilo::Comum, livre,
                        move |tela, _, cx| { tela.projetos.menu = (tela.projetos.menu.as_ref() != Some(&id)).then(|| id.clone()); cx.notify(); }, cx))
                }))
            .when(!projeto.descricao.is_empty(), |p| p.child(div().text_sm().text_color(rgba(0xffffffb3)).child(projeto.descricao.clone())))
            .when(!projeto.motivo.is_empty(), |p| p.child(texto_secundario(format!("Nota da moderação: {}", projeto.motivo))))
            .when(moderando && menu, |p| {
                p.child(painel().p_2().flex().flex_wrap().gap_2()
                    .when(!projeto.dono.is_empty(), |m| {
                        let projeto = projeto.clone();
                        m.child(botao(SharedString::from(format!("trusted-{id}")),
                            if projeto.trusted { "Remover Trusted" } else { "Conceder Trusted" },
                            Some("escudo"), Estilo::Comum, livre,
                            move |tela, _, cx| tela.confirmar_trusted(&projeto, cx), cx))
                    })
                    .when(estado == EstadoProjeto::Publicado, |m| m.children(
                        [("Retirar do Explorar", false), ("Retirar com nota", true)].into_iter().map(|(rotulo, nota)| {
                            let projeto = projeto.clone();
                            botao(rotulo, rotulo, None, Estilo::Comum, livre,
                                move |tela, janela, cx| tela.pedir_moderacao(projeto.clone(), Decisao::Retirar, nota, janela, cx), cx)
                        }))))
            })
            .when(moderando && estado == EstadoProjeto::Pendente, |p| {
                p.child(div().flex().gap_2().children([
                    (Decisao::Aprovar, "Aprovar", Estilo::Destaque),
                    (Decisao::Rejeitar, "Reprovar", Estilo::Perigo),
                ].into_iter().map(|(acao, rotulo, estilo)| {
                    let projeto = projeto.clone();
                    botao(SharedString::from(format!("{rotulo}-{id}")), rotulo, None, estilo, livre,
                        move |tela, janela, cx| tela.pedir_moderacao(projeto.clone(), acao, true, janela, cx), cx).flex_1()
                })))
            })
            .when(moderando, |p| {
                let codigo = id.clone();
                let alvo = projeto.modpack.as_ref().map(|v| (v.projeto.clone(), v.versao.clone()))
                    .or_else(|| projeto.versoes.last().map(|v| (id.clone(), v.id.clone())));
                p.child(botao(SharedString::from(format!("revisar-projeto-{id}")),
                    if detalhes { "Ocultar detalhes" } else { "Revisar conteúdo" }, Some("lista"), Estilo::Comum, livre,
                    move |tela, _, cx| {
                        tela.projetos.menu = None;
                        tela.projetos.detalhes = (!detalhes).then(|| codigo.clone());
                        tela.projetos.versao_revisada = None;
                        tela.projetos.inventario = None;
                        if let Some((projeto, versao)) = alvo.as_ref().filter(|_| !detalhes) {
                            tela.revisar_versao(projeto.clone(), versao.clone(), cx);
                        }
                        cx.notify();
                    }, cx))
            })
            .when(moderando && detalhes, |p| p.child(self.revisao_conteudo(projeto, cx)))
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

    fn revisao_conteudo(&self, projeto: &Projeto, cx: &mut Context<Self>) -> Div {
        let mut area = painel().p_3().flex().flex_col().gap_2();
        if !projeto.corpo.is_empty() {
            area = area.child(div().text_sm().child(projeto.corpo.clone()));
        }
        if self.projetos.versao_revisada.is_none() {
            return area.child(texto_secundario(if projeto.tipo == "servidor" {
                "Servidor sem modpack vinculado."
            } else {
                "Nenhuma versão enviada."
            }));
        }
        area = area.child(div().flex().flex_wrap().gap_2().children(
            projeto.versoes.iter().rev().map(|v| {
                let ativo = self.projetos.versao_revisada.as_ref() == Some(&v.id);
                let id = projeto.id.clone();
                let versao = v.id.clone();
                botao(
                    SharedString::from(format!("revisar-{versao}")),
                    format!("{} · Minecraft {} · {}", v.numero, v.minecraft, v.loader),
                    None,
                    if ativo {
                        Estilo::Destaque
                    } else {
                        Estilo::Comum
                    },
                    true,
                    move |tela, _, cx| tela.revisar_versao(id.clone(), versao.clone(), cx),
                    cx,
                )
            }),
        ));
        let arquivos = match &self.projetos.inventario {
            None => return area.child(texto_secundario("Lendo arquivos do modpack…")),
            Some(Err(e)) => {
                return area.child(texto_secundario(format!(
                    "Falha ao consultar arquivos: {e}"
                )));
            }
            Some(Ok(a)) if a.is_empty() => {
                return area.child(texto_secundario("Pacote sem arquivos."));
            }
            Some(Ok(a)) => a,
        };
        let mut grupos = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for caminho in arquivos {
            let (grupo, nome) = match caminho.split_once('/') {
                Some(("mods", nome)) => (0, nome),
                Some(("resourcepacks", nome)) => (1, nome),
                Some(("shaderpacks", nome)) => (2, nome),
                _ => (3, caminho.as_str()),
            };
            grupos[grupo].push(nome);
        }
        let mut lista = div().max_h(px(320.)).flex().flex_col().gap_2();
        for (titulo, itens) in [
            "Mods",
            "Resource packs",
            "Shaders",
            "Configurações e outros arquivos",
        ]
        .into_iter()
        .zip(grupos)
        {
            if !itens.is_empty() {
                lista = lista
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(format!("{titulo} ({})", itens.len())),
                    )
                    .child(texto_secundario(itens.join("\n")));
            }
        }
        area.child(rolagem::suave(
            SharedString::from(format!("inventario-{:?}", self.projetos.versao_revisada)),
            lista,
        ))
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
                Etapa::Informacoes => self.render_informacoes_modpack(editor, editar, janela, cx),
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
            .when(!novo && editor.etapa == Etapa::Informacoes, |p| {
                p.child(div().flex().justify_end().child(botao(
                    "salvar-edicao-modpack",
                    "Salvar alterações",
                    Some("salvar"),
                    Estilo::Destaque,
                    editar,
                    |tela, _, cx| tela.salvar_apresentacao(cx),
                    cx,
                )))
            })
    }

    fn render_informacoes_modpack(
        &self,
        editor: &Editor,
        editar: bool,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .flex_shrink_0()
                            .gap_3()
                            .child(
                                div()
                                    .size(px(84.))
                                    .rounded(px(12.))
                                    .overflow_hidden()
                                    .child(
                                        img(editor.previa_foto.clone().map_or_else(
                                            assets::icone_dome,
                                            gpui::ImageSource::from,
                                        ))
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
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(campo_rotulado("Nome do modpack", &editor.nome, editar))
                            .child(campo_rotulado("Resumo", &editor.resumo, editar)),
                    ),
            )
            .child(self.render_descricao_modpack(editor, editar, janela, cx))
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
                            .min_h(px(380.))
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
                    .child(erro.clone());
            }
        };
        let selecionados: Vec<_> = previa
            .arquivos
            .iter()
            .filter(|a| editor.selecionados.contains(&a.caminho))
            .collect();
        let embutidos = selecionados
            .iter()
            .filter(|a| a.configuracao)
            .map(|a| a.tamanho_bytes)
            .sum::<u64>();
        let tem_arquivos = previa
            .arquivos
            .iter()
            .any(|a| dados::caminho_publicavel(&a.caminho));
        let contar = |pasta: &str| {
            selecionados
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
                            .child("Conteúdo selecionado"),
                    )
                    .child(div().text_sm().text_color(rgb(0xb9d8b9)).child(format!(
                        "{} mods · {} resourcepacks · {} shaders",
                        contar("mods"),
                        contar("resourcepacks"),
                        contar("shaderpacks")
                    )))
                    .child(texto_secundario(
                        "Mods, resource packs e shaders começam marcados. Você pode desmarcar itens ou adicionar configurações.",
                    )),
            )
            .when(!tem_arquivos, |p| {
                p.child(texto_secundario(
                    "A instância não tem arquivos compatíveis com a publicação.",
                ))
            })
            .when(tem_arquivos, |p| p.child(botao(
                "selecionar-arquivos-modpack", "Selecionar arquivos", Some("pasta"), Estilo::Comum, editar,
                |tela, _, cx| {
                    if let Some(editor) = tela.projetos.editor.as_mut() {
                        editor.arquivos_abertos = true;
                        cx.notify();
                    }
                }, cx,
            )))
            .child(texto_secundario(format!(
                "{} arquivos de configuração · {:.1} MiB de até 64 MiB",
                selecionados
                    .iter()
                    .filter(|a| a.configuracao)
                    .count(),
                embutidos as f64 / 1_048_576.,
            )))
    }

    fn seletor_arquivos(&self, editor: &Editor, cx: &mut Context<Self>) -> Div {
        let Some(Ok(previa)) = &editor.previa else {
            return div();
        };
        let mut raiz = ItemPacote::default();
        let mut quantidade = 0;
        let mut bytes = 0;
        for arquivo in &previa.arquivos {
            let caminho = &arquivo.caminho;
            if !dados::caminho_publicavel(caminho) {
                continue;
            }
            if editor.selecionados.contains(caminho) {
                quantidade += 1;
                if arquivo.configuracao {
                    bytes += arquivo.tamanho_bytes;
                }
            }
            let mut item = &mut raiz;
            for nome in caminho.split('/') {
                item = item.filhos.entry(nome.to_owned()).or_default();
                item.arquivos.push(caminho.clone());
            }
        }
        painel()
            .w_full()
            .max_w(px(720.))
            .bg(rgb(0x171717))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child("Selecionar arquivos do modpack"),
            )
            .child(rolagem::suave(
                "arquivos-modpack",
                painel()
                    .p(px(6.))
                    .max_h(px(300.))
                    .bg(rgb(0x181818))
                    .border_1()
                    .border_color(rgb(0x363636))
                    .flex()
                    .flex_col()
                    .children(editor.listar(&raiz.filhos, "", 0, cx)),
            ))
            .child(texto_secundario(format!(
                "{quantidade} arquivos selecionados · configurações: {:.1} MiB de até 64 MiB",
                bytes as f64 / 1_048_576.
            )))
            .child(botao(
                "concluir-arquivos",
                "Concluir",
                None,
                Estilo::Destaque,
                true,
                |tela, _, cx| {
                    tela.fechar_janela_projetos(cx);
                },
                cx,
            ))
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
        let arquivos = self.projetos.editor.as_ref().filter(|e| e.arquivos_abertos);
        if arquivos.is_none() && modal.is_none() && confirmacao.is_none() {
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
            .children(arquivos.map(|editor| {
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_5()
                    .bg(rgba(0x000000c9))
                    .occlude()
                    .child(self.seletor_arquivos(editor, cx))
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
                                        if pedido.acao == "trusted" {
                                            "Confirmar"
                                        } else if pedido.acao == "retirar" {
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

#[derive(Default)]
struct ItemPacote {
    filhos: std::collections::BTreeMap<String, ItemPacote>,
    arquivos: Vec<String>,
}

impl Editor {
    fn listar(
        &self,
        itens: &std::collections::BTreeMap<String, ItemPacote>,
        pai: &str,
        nivel: u16,
        cx: &mut Context<Launcher>,
    ) -> Vec<Div> {
        let mut linhas = Vec::new();
        for (nome, item) in itens
            .iter()
            .filter(|(_, i)| !i.filhos.is_empty())
            .chain(itens.iter().filter(|(_, i)| i.filhos.is_empty()))
        {
            let caminho = if pai.is_empty() {
                nome.clone()
            } else {
                format!("{pai}/{nome}")
            };
            let marcar = item.arquivos.clone();
            let alternar_pasta = caminho.clone();
            let pasta = !item.filhos.is_empty();
            let aberto = self.pastas_abertas.contains(&caminho);
            let selecionados = item
                .arquivos
                .iter()
                .filter(|indice| self.selecionados.contains(*indice))
                .count();
            let completa = selecionados == item.arquivos.len();
            linhas.push(
                div()
                    .h(px(36.))
                    .flex_shrink_0()
                    .pl(px(f32::from(nivel.min(20)) * 18. + 6.))
                    .pr_2()
                    .flex()
                    .items_center()
                    .gap_1()
                    .rounded(px(4.))
                    .text_color(rgba(0xffffffb3))
                    .when(selecionados != 0, |linha| {
                        linha.text_color(rgb(0xffffff)).bg(rgba(if completa {
                            0x10b9811a
                        } else {
                            0x10b9810d
                        }))
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!("abrir-pasta-{caminho}")))
                            .size(px(28.))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .items_center()
                            .when(pasta, |seta| {
                                seta.cursor_pointer()
                                    .focusable()
                                    .tab_stop(true)
                                    .hover(|d| d.bg(rgba(0xffffff1a)))
                                    .child(icone(
                                        if aberto {
                                            "chevronBaixo"
                                        } else {
                                            "chevronDireita"
                                        },
                                        12.,
                                    ))
                                    .on_click(cx.listener(move |tela, _, _, cx| {
                                        if let Some(revisao) = &mut tela.projetos.editor {
                                            if !revisao.pastas_abertas.remove(&alternar_pasta) {
                                                revisao
                                                    .pastas_abertas
                                                    .insert(alternar_pasta.clone());
                                            }
                                            cx.notify();
                                        }
                                    }))
                            }),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("incluir-arquivo-{caminho}")))
                            .min_w_0()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .focusable()
                            .tab_stop(true)
                            .child(
                                div()
                                    .size(px(16.))
                                    .flex_shrink_0()
                                    .border_1()
                                    .border_color(rgba(0xffffff55))
                                    .rounded(px(3.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(selecionados != 0, |caixa| {
                                        caixa.bg(rgb(0x10b981)).text_color(rgb(0x101010))
                                    })
                                    .when(completa, |caixa| caixa.child(icone("checagem", 11.)))
                                    .when(!completa && selecionados != 0, |caixa| {
                                        caixa.child(div().w(px(8.)).h(px(2.)).bg(rgb(0x101010)))
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .when(pasta, |nome| nome.font_weight(FontWeight::SEMIBOLD))
                                    .child(nome.clone()),
                            )
                            .on_click(cx.listener(move |tela, _, _, cx| {
                                if let Some(revisao) = &mut tela.projetos.editor {
                                    for arquivo in &marcar {
                                        if completa {
                                            revisao.selecionados.remove(arquivo);
                                        } else {
                                            revisao.selecionados.insert(arquivo.clone());
                                        }
                                    }
                                    cx.notify();
                                }
                            })),
                    ),
            );
            if aberto {
                linhas.extend(self.listar(&item.filhos, &caminho, nivel.saturating_add(1), cx));
            }
        }
        linhas
    }
}
