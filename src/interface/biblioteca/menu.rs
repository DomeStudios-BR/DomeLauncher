use super::*;
use crate::interface::rolagem;
use gpui::{Div, MouseButton, MouseDownEvent, Pixels, Point, Size, Window};

pub(in crate::interface) enum Alvo {
    Fundo,
    Grupo(u64),
    Cartao(String),
}
pub(in crate::interface) struct Menu {
    ponto: Point<Pixels>,
    alvo: Alvo,
}

fn item(
    rotulo: impl Into<String>,
    figura: &'static str,
    cx: &mut Context<Launcher>,
    acao: impl Fn(&mut Launcher, &mut Window, &mut Context<Launcher>) + 'static,
) -> gpui::Stateful<Div> {
    let rotulo = rotulo.into();
    let (cor, fundo) = match rotulo.as_str() {
        "Jogar" => (0x6ee7b7ff, 0x10b98133),
        "Excluir grupo" | "Excluir instância" => (0xfca5a5cc, 0xef444433),
        _ => (0xffffffb3, 0xffffff26),
    };
    div()
        .id(gpui::SharedString::from(rotulo.clone()))
        .flex()
        .flex_shrink_0()
        .h(px(32.))
        .items_center()
        .gap(px(10.))
        .px_3()
        .rounded(px(8.))
        .cursor_pointer()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgba(cor))
        .hover(move |s| s.bg(rgba(fundo)))
        .child(icone(figura, 13.))
        .child(div().flex_1().text_ellipsis().child(rotulo))
        .on_click(cx.listener(move |t, _, w, cx| {
            t.menu_biblioteca = None;
            acao(t, w, cx);
            cx.notify()
        }))
}

fn titulo(nome: String, descricao: String) -> Div {
    div()
        .flex_shrink_0()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(rgba(0xffffff14))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_ellipsis()
                .child(nome),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(rgba(0xffffff59))
                .text_ellipsis()
                .child(descricao),
        )
}

fn separador() -> Div {
    div()
        .flex_shrink_0()
        .my_1()
        .border_t_1()
        .border_color(rgba(0xffffff14))
}

impl Launcher {
    pub(in crate::interface) fn abrir_menu_biblioteca(
        &mut self,
        alvo: Alvo,
        e: &MouseDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        self.foco.focus(w);
        self.menu_biblioteca = Some(Menu {
            ponto: e.position,
            alvo,
        });
        cx.notify();
    }

    pub(in crate::interface) fn render_menu_biblioteca(
        &self,
        tamanho: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let menu = self.menu_biblioteca.as_ref()?;
        let base = div()
            .flex()
            .flex_col()
            .p_1p5()
            .max_h(tamanho.height - px(18.));
        let prefs = &self.preferencias_biblioteca;
        let corpo = match &menu.alvo {
            Alvo::Fundo => base
                .child(item("Criar instância", "mais", cx, |t, w, cx| {
                    t.abrir_criacao(w, cx)
                }))
                .child(item("Criar grupo", "pastaMais", cx, |t, w, cx| {
                    t.criar_grupo(w, cx)
                }))
                .child(item("Importar instância", "upload", cx, |t, _, cx| {
                    t.importar(cx)
                }))
                .child(item("Selecionar várias", "checagem", cx, |t, _, _| {
                    t.preferencias_biblioteca.selecao = Some(Default::default())
                }))
                .child(separador())
                .child(item(
                    "Atualizar biblioteca",
                    "recarregar",
                    cx,
                    |t, _, cx| t.recarregar_instancias(cx),
                ))
                .child(item(
                    if prefs.lista {
                        "Exibir como grade"
                    } else {
                        "Exibir como lista"
                    },
                    if prefs.lista { "grade" } else { "lista" },
                    cx,
                    |t, _, cx| {
                        t.preferencias_biblioteca.lista = !t.preferencias_biblioteca.lista;
                        t.salvar_biblioteca(cx)
                    },
                )),
            Alvo::Grupo(id) => {
                let id = *id;
                let g = prefs.grupos.todos().iter().find(|g| g.id == id)?;
                let nome = g.nome.clone();
                let ids: indexmap::IndexSet<_> = self
                    .instancias
                    .iter()
                    .filter(|i| prefs.grupo(&i.id) == id)
                    .map(|i| i.id.clone())
                    .collect();
                let vazio = ids.is_empty();
                base.child(titulo(nome.clone(), format!("{} instâncias", ids.len())))
                    .child(item("Renomear grupo", "lapis", cx, move |t, w, cx| {
                        t.editar_grupo(id, nome.clone(), w, cx)
                    }))
                    .child(
                        item("Selecionar instâncias", "checagem", cx, move |t, _, _| {
                            if !vazio {
                                t.preferencias_biblioteca.selecao = Some(ids.clone())
                            }
                        })
                        .when(vazio, |d| d.opacity(0.35)),
                    )
                    .child(item(
                        if g.recolhido {
                            "Expandir grupo"
                        } else {
                            "Recolher grupo"
                        },
                        if g.recolhido {
                            "setaDireita"
                        } else {
                            "chevronBaixo"
                        },
                        cx,
                        move |t, _, cx| {
                            if let Some(g) = t.preferencias_biblioteca.grupos.obter(id) {
                                g.recolhido = !g.recolhido;
                                t.salvar_biblioteca(cx)
                            }
                        },
                    ))
                    .when(prefs.grupos.todos().len() > 1, |d| {
                        d.child(separador()).child(item(
                            "Excluir grupo",
                            "lixeira",
                            cx,
                            move |t, _, _| t.preferencias_biblioteca.excluindo = Some(id),
                        ))
                    })
            }
            Alvo::Cartao(id) => {
                let instancia = self.instancias.iter().find(|i| i.id == *id)?;
                self.menu_cartao(base, instancia, cx)
            }
        };
        let fechar =
            |t: &mut Launcher, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Launcher>| {
                t.menu_biblioteca = None;
                cx.stop_propagation();
                cx.notify()
            };
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(fechar))
                .on_mouse_down(MouseButton::Right, cx.listener(fechar))
                .child(
                    gpui::anchored()
                        .position(menu.ponto)
                        .snap_to_window_with_margin(px(8.))
                        .child(
                            div()
                                .w(px(240.))
                                .rounded(px(12.))
                                .shadow_xl()
                                .overflow_hidden()
                                .border_1()
                                .border_color(rgba(0xffffff26))
                                .bg(rgb(0x171719))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                                .child(rolagem::suave("menu-biblioteca", corpo)),
                        ),
                ),
        )
    }

    fn menu_cartao(&self, base: Div, i: &Instance, cx: &mut Context<Self>) -> Div {
        let prefs = &self.preferencias_biblioteca;
        let selecionada = prefs
            .selecao
            .as_ref()
            .is_some_and(|ids| ids.contains(&i.id));
        let modpack = self.modpacks_instalados.get(&i.id);
        let grupo = prefs.grupo(&i.id);
        let id = i.id.clone();
        let nome = i.name.clone();
        let jogar = id.clone();
        let gerenciar = id.clone();
        let versao_id = id.clone();
        let selecionar = id.clone();
        let pasta = id.clone();
        let exportar = id.clone();
        base.child(titulo(nome.clone(), versao(i)))
            .child(item(
                if self.execucoes.get(&id) == Some(&true) {
                    "Encerrar"
                } else {
                    "Jogar"
                },
                "tocar",
                cx,
                move |t, _, cx| t.jogar(jogar.clone(), cx),
            ))
            .child(item(
                "Gerenciar instância",
                "lapis",
                cx,
                move |t, _, cx| t.navegar(Pagina::Instancia(gerenciar.clone()), cx),
            ))
            .child(if modpack.is_some() {
                item(
                    "Trocar versão do modpack",
                    "recarregar",
                    cx,
                    move |t, _, cx| t.navegar(Pagina::VersaoModpack(versao_id.clone()), cx),
                )
            } else {
                item("Trocar versão", "recarregar", cx, move |t, w, cx| {
                    t.abrir_versao_biblioteca(&versao_id, w, cx)
                })
            })
            .when(
                modpack.is_some_and(|m| matches!(m.source.as_str(), "modrinth" | "curseforge")),
                |d| {
                    let id = id.clone();
                    d.child(item("Escrever análise", "estrela", cx, move |t, w, cx| {
                        t.abrir_analise_biblioteca(id.clone(), w, cx)
                    }))
                },
            )
            .child(item(
                if selecionada {
                    "Remover da seleção"
                } else {
                    "Selecionar"
                },
                "checagem",
                cx,
                move |t, _, _| {
                    t.preferencias_biblioteca.alternar_selecao(&selecionar);
                },
            ))
            .child(item("Abrir pasta", "pasta", cx, move |t, _, cx| {
                t.abrir_pasta(&pasta, cx)
            }))
            .when(
                modpack.is_none() && self.pode_publicar_instancia(&id),
                |d| {
                    let id = id.clone();
                    d.child(item("Publicar modpack", "upload", cx, move |t, w, cx| {
                        t.publicar_instancia_biblioteca(&id, w, cx)
                    }))
                },
            )
            .when(
                self.social_dome.perfil.is_some()
                    && self.publicacao_social_da_instancia(&id).is_none(),
                |d| {
                    let id = id.clone();
                    let nome = nome.clone();
                    d.child(item(
                        "Tornar pública para amigos",
                        "pessoas",
                        cx,
                        move |t, _, cx| t.preparar_publicacao(id.clone(), nome.clone(), true, cx),
                    ))
                },
            )
            .when_some(self.publicacao_social_da_instancia(&id), |d, p| {
                d.child(item(
                    "Tornar privada para amigos",
                    "pessoas",
                    cx,
                    move |t, _, cx| t.tornar_publicacao_privada(p.clone(), cx),
                ))
            })
            .child(item(
                "Exportar",
                if prefs.exportando.front() == Some(&id) {
                    "carregando"
                } else {
                    "download"
                },
                cx,
                move |t, _, cx| t.exportar(vec![exportar.clone()], false, cx),
            ))
            .when(prefs.grupos.todos().len() > 1, |d| {
                let mut d = d.child(
                    div()
                        .flex_shrink_0()
                        .px_3()
                        .py_1()
                        .text_size(px(9.))
                        .text_color(rgba(0xffffff40))
                        .child("MOVER PARA GRUPO"),
                );
                for g in prefs.grupos.todos() {
                    let destino = g.id;
                    let origem = id.clone();
                    let atual = destino == grupo;
                    d = d.child(
                        item(g.nome.clone(), "pasta", cx, move |t, _, cx| {
                            if !atual {
                                t.mover_para_grupo([origem.clone()].into(), destino, cx)
                            }
                        })
                        .id(("mover-menu", destino))
                        .when(atual, |d| d.opacity(0.4).child("Atual")),
                    );
                }
                d
            })
            .child(separador())
            .child(item("Excluir instância", "lixeira", cx, move |t, _, _| {
                t.preferencias_biblioteca.confirmar_exclusao =
                    Some(vec![(id.clone(), nome.clone())])
            }))
    }
}
