use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Div, ElementId, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Pixels, SharedString, Stateful, StatefulInteractiveElement, Styled,
};
use gpui_component::{input::Input, select::Select, slider::Slider};

use super::{Aba, Campos, PERFIS_JVM, RESOLUCOES};
use crate::comandos::configuracoes_java::{
    ConfiguracaoSincronizacaoInstancias, GlobalSettings, JavaInfo,
};
use crate::interface::{
    componentes::{icone, Dica},
    rolagem, Launcher,
};

impl Launcher {
    pub(in crate::interface) fn render_configuracoes(
        &self,
        largura: Pixels,
        cx: &mut Context<Self>,
    ) -> Div {
        let vista = &self.tela_configuracoes;
        let (Some(config), Some(campos)) = (&self.configuracoes, &vista.campos) else {
            return div().p_4().child("Carregando configurações…");
        };
        let largura_menu = px(192.);
        let (aba, titulo, _) = Aba::TODAS[vista.aba];
        let cor = self.acento();
        let menu =
            div()
                .w(largura_menu)
                .flex_shrink_0()
                .p_1()
                .flex()
                .flex_col()
                .gap_1()
                .border_1()
                .border_color(rgba(0xffffff1a))
                .bg(rgb(0x111111))
                .children(Aba::TODAS.into_iter().enumerate().map(
                    |(indice, (_, rotulo, figura))| {
                        let ativa = indice == vista.aba;
                        div()
                            .id(rotulo)
                            .track_focus(&vista.focos[indice])
                            .tab_stop(ativa)
                            .relative()
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(px(36.))
                            .px_2()
                            .border_1()
                            .border_color(rgba(0xffffff00))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgba(0xffffffa6))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(0xffffff0d)))
                            .when(ativa, |b| {
                                b.bg(cor.fundo(26))
                                    .border_color(cor.fundo(77))
                                    .text_color(cor.texto())
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(-1.))
                                            .top_0()
                                            .bottom_0()
                                            .w(px(1.))
                                            .bg(cor.claro()),
                                    )
                            })
                            .on_click(cx.listener(move |tela, _, janela, cx| {
                                tela.selecionar_aba_configuracoes(indice, janela, cx)
                            }))
                            .on_key_down(cx.listener(
                                move |tela, evento: &gpui::KeyDownEvent, janela, cx| {
                                    let n = Aba::TODAS.len();
                                    let destino = match evento.keystroke.key.as_str() {
                                        "up" => (indice + n - 1) % n,
                                        "down" => (indice + 1) % n,
                                        "home" => 0,
                                        "end" => n - 1,
                                        _ => return,
                                    };
                                    cx.stop_propagation();
                                    tela.selecionar_aba_configuracoes(destino, janela, cx);
                                },
                            ))
                            .child(icone(figura, 16.))
                            .child(rotulo)
                    },
                ));
        let painel = match aba {
            Aba::Launcher => self.aba_launcher(config, campos, cx),
            Aba::Desempenho => self.aba_desempenho(config, campos, cx),
            Aba::Java => self.aba_java(config, cx),
            Aba::Janela => self.aba_janela(config, campos, cx),
            Aba::Sincronizacao => self.aba_sincronizacao(config, campos, cx),
            Aba::Conta => self.aba_conta(cx),
        };

        coluna()
            .size_full()
            .min_h_0()
            .children(vista.erro.as_ref().map(|erro| {
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_4()
                    .border_1()
                    .border_color(rgba(0xf8717140))
                    .bg(rgba(0xef44441a))
                    .text_color(rgb(0xfca5a5))
                    .child(icone("alerta", 18.))
                    .child(div().flex_1().child(erro.clone()))
                    .child(
                        controle("fechar-erro-configuracao", "Fechar", Some("fechar")).on_click(
                            cx.listener(|tela, _, _, cx| {
                                tela.tela_configuracoes.erro = None;
                                cx.notify();
                            }),
                        ),
                    )
            }))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(if largura < px(1024.) {
                        px(12.)
                    } else {
                        px(20.)
                    })
                    .flex_1()
                    .min_h_0()
                    .child(menu)
                    .child(rolagem::suave(
                        titulo,
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .border_1()
                            .border_color(rgba(0xffffff1a))
                            .bg(rgb(0x171717))
                            .pr(px(15.))
                            .child(
                                div()
                                    .px_4()
                                    .py_3()
                                    .border_b_1()
                                    .border_color(rgba(0xffffff1a))
                                    .bg(rgb(0x111111))
                                    .text_xs()
                                    .line_height(px(16.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(titulo.to_uppercase()),
                            )
                            .child(if vista.animar_aba {
                                crate::interface::animacoes::aba(
                                    ("aba-configuracoes", vista.aba),
                                    painel.p_5(),
                                )
                                .into_any_element()
                            } else {
                                painel.p_5().into_any_element()
                            }),
                    )),
            )
    }

    fn aba_launcher(
        &self,
        config: &GlobalSettings,
        campos: &Campos,
        cx: &mut Context<Self>,
    ) -> Div {
        let cor = self.acento();
        let vista = &self.tela_configuracoes;
        let escolhendo = vista.pasta_aberta;
        let pode_escolher = !escolhendo && self.operacao.is_none();
        coluna()
            .child(coluna().gap_2()
                .child(div().text_sm().line_height(px(20.)).font_weight(FontWeight::MEDIUM).child("Pasta de instâncias"))
                .child(secundario("O launcher detectará e criará instâncias diretamente nesta pasta. Arquivos existentes não serão movidos."))
                .child(div().flex().gap_2()
                    .child(div().flex_1().min_w_0().px_3().flex().gap_2().items_center()
                        .border_1().border_color(rgba(0xffffff1a)).bg(rgba(0x00000033))
                        .child(div().text_color(cor.texto()).child(icone("pasta", 15.)))
                        .child(div().min_w_0().truncate().text_size(px(11.))
                            .text_color(rgba(0xffffff99)).child(config.instances_path.clone())))
                    .child(controle("pasta-config", "Escolher pasta", Some(if escolhendo { "carregando" } else { "pasta" }))
                        .when(pode_escolher, |b| b.on_click(cx.listener(|tela, _, _, cx| tela.escolher_pasta(cx))))
                        .when(!pode_escolher, |b| b.opacity(0.5)))))
            .child(self.chave("Discord Rich Presence", "Mostra no Discord quando você está no launcher e no Minecraft", config.discord_rpc_ativo,
                |cfg, valor| cfg.discord_rpc_ativo = valor, cx))
            .child(self.chave("Fechar ao Iniciar", "Encerra o launcher após iniciar o Minecraft, se não houver tarefas pendentes", config.close_on_launch,
                |cfg, valor| cfg.close_on_launch = valor, cx))
            .child(self.chave("Mostrar Snapshots", "Exibir versões snapshot na lista de versões", config.show_snapshots,
                |cfg, valor| cfg.show_snapshots = valor, cx))
            .child(self.seletor_de_cor(config, campos, cx))
    }

    fn aba_desempenho(
        &self,
        config: &GlobalSettings,
        campos: &Campos,
        cx: &mut Context<Self>,
    ) -> Div {
        let vista = &self.tela_configuracoes;
        let cor = self.acento();
        let ram = vista.ram_maquina.unwrap_or(0);
        let ram_alta = ram > 0 && config.ram_mb > ram * 3 / 4;
        coluna()
            .child(coluna().gap_3()
                .child(div().flex().justify_between().items_center().gap_2()
                    .child(div().flex().items_center().gap_2().text_sm().line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM).text_color(rgba(0xffffff99))
                        .child(icone("cpu", 14.)).child("Memória RAM padrão dos modpacks"))
                    .child(div().flex().gap_2().items_baseline()
                        .child(div().text_lg().font_weight(FontWeight::BOLD)
                            .text_color(if ram_alta { rgb(0xf59e0b) } else { cor.claro() })
                            .child(format!("{:.1} GB", f64::from(config.ram_mb) / 1024.)))
                        .when(ram > 0, |b| b.child(secundario(format!("/ {:.0} GB", f64::from(ram) / 1024.))))))
                .child(secundario("Este valor é usado por todos os modpacks que estiverem com a alocação própria desativada.").text_size(px(11.)))
                .children(vista.ram.as_ref().map(|slider| {
                    let fracao = (config.ram_mb as f32 / ram.max(1) as f32).min(1.);
                    div().relative().h(px(8.)).bg(rgba(0xffffff0d)).rounded_full()
                        .child(div().h_full().w(gpui::relative(fracao)).rounded_full()
                            .bg(if ram_alta { rgb(0xf59e0b) } else { cor.claro() }))
                        .child(Slider::new(slider).absolute().left_0().right_0().top(px(-8.)).opacity(0.))
                }))
                .when(ram > 0, |p| p.child(div().flex().justify_between().items_center().gap_2()
                    .child(secundario("512 MB"))
                    .child(div().flex().gap_2().children([2,4,8,16].into_iter().filter(|gb| gb * 1024 <= ram).map(|gb| {
                        controle_simples(("ram-preset", gb), format!("{gb}GB"), None)
                            .text_xs().font_weight(FontWeight::BOLD).px_2().py_0p5().rounded(px(4.))
                            .when(config.ram_mb == gb*1024, |b| b.bg(cor.fundo(51)).text_color(cor.claro()))
                            .on_click(cx.listener(move |tela, _, janela, cx| tela.definir_ram(gb*1024, janela, cx)))
                    })))
                    .child(secundario(format!("{:.0} GB", f64::from(ram.min(32768)) / 1024.)))))
                .when(ram_alta, |p| p.child(div().text_xs().text_color(rgb(0xfbbf24))
                    .child("Alocar mais de 75% da RAM pode causar instabilidade no sistema"))))
            .child(coluna().gap_3().border_t_1().border_color(rgba(0xffffff0d)).pt_4()
                .child(controle_simples("argumentos-jvm", "Argumentos JVM", Some("terminal"))
                    .child(div().ml_auto().child(icone(if vista.mostrar_jvm { "chevronCima" } else { "chevronBaixo" }, 14.)))
                    .on_click(cx.listener(|tela, _, _, cx| {
                        tela.tela_configuracoes.mostrar_jvm = !tela.tela_configuracoes.mostrar_jvm;
                        cx.notify();
                    })))
                .when(vista.mostrar_jvm, |p| p.child(div().flex().gap_2().children(PERFIS_JVM.into_iter().map(|(nome, descricao, args)| {
                    controle(nome, nome, None).flex_1().flex_col()
                        .when(config.java_args == args, |b| b.border_color(cor.fundo(77)).bg(cor.fundo(26)).text_color(cor.texto()))
                        .child(secundario(descricao))
                        .on_click(cx.listener(move |tela, _, janela, cx| {
                            if let Some(campos) = &tela.tela_configuracoes.campos {
                                campos.argumentos.update(cx, |estado, cx| estado.set_value(args, janela, cx));
                                tela.atualizar_configuracao(|cfg| cfg.java_args = args.into(), cx);
                            }
                        }))
                })))
                .child( entrada().child(Input::new(&campos.argumentos).appearance(false).h(px(96.)).font_family("monospace")))))
    }

    fn aba_java(&self, config: &GlobalSettings, cx: &mut Context<Self>) -> Div {
        let vista = &self.tela_configuracoes;
        let livre = !vista.buscando_java && vista.instalando_java.is_none();
        coluna()
            .child(self.chave(
                "Gerenciamento Automático",
                "Detecta e instala a versão correta de Java automaticamente",
                config.auto_java,
                |c, v| c.auto_java = v,
                cx,
            ))
            .child(
                coluna()
                    .gap_3()
                    .border_t_1()
                    .border_color(rgba(0xffffff0d))
                    .pt_4()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap_2()
                            .child(
                                controle_simples(
                                    "mostrar-java",
                                    format!("Instalações Detectadas ({})", vista.javas.len()),
                                    Some("escudo"),
                                )
                                .child(icone(
                                    if vista.mostrar_javas {
                                        "chevronCima"
                                    } else {
                                        "chevronBaixo"
                                    },
                                    12.,
                                ))
                                .on_click(cx.listener(
                                    |tela, _, _, cx| {
                                        tela.tela_configuracoes.mostrar_javas =
                                            !tela.tela_configuracoes.mostrar_javas;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                controle_simples(
                                    "redetectar-java",
                                    "Re-detectar",
                                    Some("recarregar"),
                                )
                                .text_xs()
                                .when(livre, |b| {
                                    b.on_click(cx.listener(|tela, _, _, cx| tela.detectar_java(cx)))
                                })
                                .when(!livre, |b| b.opacity(0.5)),
                            ),
                    )
                    .when(vista.mostrar_javas, |p| {
                        p.when(vista.buscando_java, |p| {
                            p.child(
                                div()
                                    .py_6()
                                    .text_center()
                                    .text_color(rgba(0xffffff4d))
                                    .child("Detectando instalações Java…"),
                            )
                        })
                        .when(!vista.buscando_java && vista.javas.is_empty(), |p| {
                            p.child(
                                div()
                                    .py_6()
                                    .text_center()
                                    .text_color(rgba(0xffffff4d))
                                    .child("Nenhuma instalação de Java encontrada"),
                            )
                        })
                        .children(
                            vista
                                .javas
                                .iter()
                                .map(|java| self.cartao_java(java, config, cx)),
                        )
                        .child(div().flex().gap_2().children([8, 17, 21].into_iter().map(
                            |versao| {
                                let gerenciado = vista
                                    .javas
                                    .iter()
                                    .any(|j| j.major == versao && j.is_managed);
                                let imagem = if vista.instalando_java == Some(versao) {
                                    "carregando"
                                } else if gerenciado {
                                    "checagem"
                                } else {
                                    "download"
                                };
                                controle(
                                    ("instalar-java", versao),
                                    format!("Java {versao}"),
                                    Some(imagem),
                                )
                                .flex_1()
                                .when(livre && !gerenciado, |b| {
                                    b.on_click(cx.listener(move |tela, _, _, cx| {
                                        tela.instalar_java_config(versao, cx)
                                    }))
                                })
                                .when(!livre || gerenciado, |b| b.opacity(0.5))
                            },
                        )))
                    }),
            )
    }

    fn cartao_java(
        &self,
        java: &JavaInfo,
        config: &GlobalSettings,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let cor = self.acento();
        let selecionado = config.java_path.as_deref() == Some(&java.path);
        let caminho = java.path.clone();
        div()
            .id(SharedString::from(format!("java-{}", java.path)))
            .p_3()
            .flex()
            .gap_3()
            .items_center()
            .border_1()
            .border_color(rgba(0xffffff0d))
            .bg(rgba(0xffffff05))
            .child(
                div()
                    .size(px(40.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if java.is_managed {
                        cor.fundo(26)
                    } else {
                        rgba(0xffffff0d)
                    })
                    .text_color(if java.is_managed {
                        cor.claro()
                    } else {
                        rgba(0xffffff4d)
                    })
                    .text_xs()
                    .font_weight(FontWeight::BLACK)
                    .child(java.major.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_wrap()
                            .child(
                                div()
                                    .text_sm()
                                    .line_height(px(20.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate()
                                    .child(java.vendor.clone()),
                            )
                            .child(etiqueta_java(java.version.clone()).font_family("monospace"))
                            .when(java.is_managed, |p| {
                                p.child(
                                    etiqueta_java("Dome")
                                        .bg(cor.fundo(25))
                                        .text_color(cor.claro()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.))
                            .font_family("monospace")
                            .line_height(px(16.))
                            .text_color(rgba(0xffffff33))
                            .child(java.path.clone()),
                    ),
            )
            .when(!config.auto_java, |p| {
                p.cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .child(
                        div()
                            .size(px(20.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .border_1()
                            .border_color(rgba(0xffffff1a))
                            .when(selecionado, |marca| {
                                marca
                                    .bg(cor.normal())
                                    .text_color(rgb(0x07120a))
                                    .child(icone("checagem", 12.))
                            }),
                    )
                    .when(selecionado, |p| {
                        p.bg(cor.fundo(26)).border_color(cor.fundo(51))
                    })
                    .on_click(cx.listener(move |tela, _, _, cx| {
                        tela.atualizar_configuracao(|cfg| cfg.java_path = Some(caminho.clone()), cx)
                    }))
            })
    }

    fn aba_janela(&self, config: &GlobalSettings, campos: &Campos, cx: &mut Context<Self>) -> Div {
        let cor = self.acento();
        let personalizada = !RESOLUCOES
            .iter()
            .any(|&(_, w, h)| config.width == w && config.height == h);
        coluna()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(rgba(0xffffff99))
                    .child("Resolução Inicial"),
            )
            .children(RESOLUCOES.chunks(3).map(|linha| {
                div()
                    .flex()
                    .gap_2()
                    .children(linha.iter().map(|&(rotulo, largura, altura)| {
                        controle(rotulo, rotulo, None)
                            .flex_1()
                            .py_2p5()
                            .font_weight(FontWeight::MEDIUM)
                            .bg(rgba(0xffffff08))
                            .border_color(rgba(0xffffff0d))
                            .text_color(rgba(0xffffff66))
                            .when(config.width == largura && config.height == altura, |b| {
                                b.bg(cor.fundo(26))
                                    .border_color(cor.fundo(102))
                                    .text_color(cor.texto())
                            })
                            .on_click(cx.listener(move |tela, _, janela, cx| {
                                tela.atualizar_configuracao(
                                    |cfg| {
                                        cfg.width = largura;
                                        cfg.height = altura;
                                    },
                                    cx,
                                );
                                if let Some(campos) = &tela.tela_configuracoes.campos {
                                    campos.largura.update(cx, |campo, cx| {
                                        campo.set_value(largura.to_string(), janela, cx)
                                    });
                                    campos.altura.update(cx, |campo, cx| {
                                        campo.set_value(altura.to_string(), janela, cx)
                                    });
                                }
                            }))
                    }))
            }))
            .when(personalizada, |p| {
                p.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            entrada()
                                .w(px(96.))
                                .child(Input::new(&campos.largura).appearance(false)),
                        )
                        .child(secundario("×"))
                        .child(
                            entrada()
                                .w(px(96.))
                                .child(Input::new(&campos.altura).appearance(false)),
                        ),
                )
            })
    }

    fn aba_sincronizacao(
        &self,
        config: &GlobalSettings,
        campos: &Campos,
        cx: &mut Context<Self>,
    ) -> Div {
        type Categoria = (
            &'static str,
            &'static str,
            bool,
            fn(&mut ConfiguracaoSincronizacaoInstancias, bool),
        );
        let cor = self.acento();
        let vista = &self.tela_configuracoes;
        let sincronizando = self.operacao.as_deref() == Some("sincronizacao-configuracoes")
            || vista.sincronizar_depois;
        let sync = &config.sincronizacao_instancias;
        let categorias: [Categoria; 5] = [
            (
                "Configurações de mods",
                "Pasta config",
                sync.configuracoes,
                |s, v| s.configuracoes = v,
            ),
            (
                "Opções do Minecraft",
                "Keybinds, sensibilidade e outras opções do arquivo options.txt",
                sync.opcoes,
                |s, v| s.opcoes = v,
            ),
            (
                "Pacotes de textura",
                "Pasta resourcepacks",
                sync.texturas,
                |s, v| s.texturas = v,
            ),
            ("Shaders", "Pasta shaderpacks", sync.shaders, |s, v| {
                s.shaders = v
            }),
            (
                "Servidores",
                "Arquivo servers.dat",
                sync.servidores,
                |s, v| s.servidores = v,
            ),
        ];
        let pode_sincronizar =
            !sincronizando && self.operacao.is_none() && sync.instancia_origem_id.is_some();
        coluna()
            .child(coluna().gap_0()
                .child(div().text_sm().line_height(px(20.)).font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(0xffffffb3)).child("Instância de origem"))
                .child(Select::new(&campos.origem).appearance(false)
                    .icon(gpui_component::Icon::empty().path("chevronBaixo"))
                    .h(px(44.)).border_1().border_color(rgba(0xffffff1a)).bg(rgb(0x101011))
                    .placeholder("Selecione uma instância").disabled(sincronizando))
                .child(secundario("Os itens escolhidos serão copiados desta instância para as atuais e para todas as novas instâncias.").mt_2()))
            .child(coluna().gap_2().border_t_1().border_color(rgba(0xffffff0d)).pt_4().children(
                categorias.into_iter().map(|(titulo, descricao, ativo, alterar)| self.chave(titulo, descricao, ativo,
                    move |cfg, valor| alterar(&mut cfg.sincronizacao_instancias, valor), cx))))
            .children(vista.mensagem_sync.as_ref().map(|m| div().text_xs().text_color(cor.texto()).child(m.clone())))
            .child(div().flex().child(controle("aplicar-sync", if sincronizando { "Aplicando…" } else { "Aplicar em todas agora" }, Some("recarregar"))
                .border_0().bg(cor.claro()).text_color(rgb(0x000000)).px_4().py_3().font_weight(FontWeight::BLACK)
                .when(pode_sincronizar, |b| b.on_click(cx.listener(|tela, _, _, cx| tela.sincronizar_configuracoes(cx))))
                .when(!pode_sincronizar, |b| b.opacity(0.45))))
    }

    fn aba_conta(&self, cx: &mut Context<Self>) -> Div {
        let discord = self
            .social_dome
            .perfil
            .as_ref()
            .and_then(|perfil| perfil.discord_username.as_deref());
        let conectado = self
            .social_dome
            .perfil
            .as_ref()
            .is_some_and(|perfil| perfil.discord_id.is_some());
        let vinculo = self.social_dome.operacao_social_em_andamento();
        let removendo = self.tela_configuracoes.removendo_contas;
        coluna()
            .gap_3()
            .child(linha_conta(
                "Discord opcional",
                discord.map_or_else(
                    || {
                        if conectado {
                            "Discord conectado".into()
                        } else {
                            "Conecte para futuras integrações. O social funciona sem ele.".into()
                        }
                    },
                    |nome| format!("Conectado como {nome}"),
                ),
                false,
                controle(
                    "vincular-discord",
                    if conectado {
                        "Conectado"
                    } else if vinculo {
                        "Conectando…"
                    } else {
                        "Conectar Discord"
                    },
                    None,
                )
                .bg(rgba(0x818cf81a))
                .border_color(rgba(0xa5b4fc40))
                .text_color(rgb(0xe0e7ff))
                .when(!conectado && !vinculo && !removendo, |b| {
                    b.on_click(cx.listener(|tela, _, _, cx| {
                        if tela.social_dome.perfil.is_some() {
                            tela.vincular_discord(cx);
                        } else {
                            tela.tela_configuracoes.erro =
                                Some("Entre com a Microsoft antes de conectar o Discord.".into());
                            cx.notify();
                        }
                    }))
                })
                .when(conectado || vinculo || removendo, |b| b.opacity(0.5)),
            ))
            .child(linha_conta(
                "Reexibir onboarding",
                "Testa as telas sem remover suas contas ou instâncias.",
                false,
                controle("reexibir-onboarding", "Reexibir", None)
                    .on_click(cx.listener(|tela, _, _, cx| tela.reexibir_onboarding(cx))),
            ))
            .child(linha_conta(
                "Esquecer contas deste dispositivo",
                "Remove Microsoft e sessão Dome, preservando mundos e instâncias.",
                true,
                controle(
                    "esquecer-contas",
                    if removendo {
                        "Limpando…"
                    } else {
                        "Esquecer tudo"
                    },
                    None,
                )
                .bg(rgba(0xef44441a))
                .border_color(rgba(0xf871714d))
                .text_color(rgb(0xfecaca))
                .when(!removendo && !vinculo, |b| {
                    b.on_click(
                        cx.listener(|tela, _, janela, cx| tela.esquecer_contas_config(janela, cx)),
                    )
                })
                .when(removendo || vinculo, |b| b.opacity(0.5)),
            ))
    }

    fn chave(
        &self,
        titulo: &'static str,
        descricao: &'static str,
        ativo: bool,
        alterar: impl Fn(&mut GlobalSettings, bool) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let cor = self.acento();
        let habilitada = !self.tela_configuracoes.sincronizar_depois
            && self.operacao.as_deref() != Some("sincronizacao-configuracoes");
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .child(
                        div()
                            .text_sm()
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(titulo),
                    )
                    .child(secundario(descricao).mt_0p5()),
            )
            .child(
                div()
                    .id(titulo)
                    .relative()
                    .w(px(44.))
                    .h(px(24.))
                    .flex_shrink_0()
                    .border_1()
                    .border_color(if ativo {
                        cor.fundo(115)
                    } else {
                        rgba(0xffffff26)
                    })
                    .bg(if ativo {
                        cor.fundo(64)
                    } else {
                        rgba(0xffffff0d)
                    })
                    .child(
                        crate::interface::animacoes::reposicionar(
                            "indicador-chave",
                            div()
                                .absolute()
                                .top(px(3.))
                                .left(px(if ativo { 23. } else { 3. }))
                                .size(px(16.))
                                .bg(if ativo { cor.claro() } else { rgba(0xffffff8c) }),
                        )
                        .com_mola(),
                    )
                    .tooltip(move |_, app| app.new(|_| Dica(titulo)).into())
                    .when(habilitada, |b| {
                        b.cursor_pointer()
                            .focusable()
                            .tab_stop(true)
                            .on_click(cx.listener(move |tela, _, _, cx| {
                                tela.atualizar_configuracao(|cfg| alterar(cfg, !ativo), cx)
                            }))
                    })
                    .when(!habilitada, |b| b.opacity(0.5)),
            )
    }
}

fn coluna() -> Div {
    div().flex().flex_col().gap_4()
}

fn secundario(texto: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .line_height(px(16.))
        .text_color(rgba(0xffffff66))
        .child(texto.into())
}

fn entrada() -> Div {
    div()
        .border_1()
        .border_color(rgba(0xffffff1a))
        .bg(rgba(0xffffff07))
}

fn controle(
    id: impl Into<ElementId>,
    rotulo: impl Into<SharedString>,
    figura: Option<&'static str>,
) -> Stateful<Div> {
    entrada()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .px_3()
        .py_2()
        .text_xs()
        .line_height(px(16.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(0xffffffb3))
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .hover(|b| b.border_color(rgba(0xffffff4d)))
        .children(figura.map(|figura| icone(figura, 14.)))
        .child(rotulo.into())
}

fn controle_simples(
    id: impl Into<ElementId>,
    rotulo: impl Into<SharedString>,
    figura: Option<&'static str>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .text_sm()
        .line_height(px(20.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgba(0xffffff99))
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .hover(|b| b.text_color(rgba(0xffffffcc)))
        .children(figura.map(|figura| icone(figura, 14.)))
        .child(rotulo.into())
}

fn etiqueta_java(texto: impl Into<SharedString>) -> Div {
    div()
        .px_1p5()
        .py_0p5()
        .rounded(px(4.))
        .text_size(px(10.))
        .line_height(px(16.))
        .bg(rgba(0xffffff0d))
        .text_color(rgba(0xffffff4d))
        .child(texto.into())
}

fn linha_conta(
    titulo: &'static str,
    descricao: impl Into<SharedString>,
    perigo: bool,
    botao: impl IntoElement,
) -> Div {
    entrada()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .p_4()
        .when(perigo, |p| {
            p.border_color(rgba(0xf8717133)).bg(rgba(0xef44440a))
        })
        .child(
            div()
                .flex_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .when(perigo, |p| p.text_color(rgb(0xfecaca)))
                        .child(titulo),
                )
                .child(secundario(descricao)),
        )
        .child(div().flex_shrink_0().child(botao))
}
