use std::{mem, time::Duration};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Div, Entity, FontWeight, InteractiveElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::{
    input::{Input, InputEvent, InputState},
    slider::{Slider, SliderEvent, SliderState},
};

use crate::{
    aplicacao::instancias_basicas,
    interface::{
        componentes::{acao, icone, painel},
        configuracoes::{controle_ram, PERFIS_JVM},
        Launcher, Pagina,
    },
};

mod ambiente;
mod opcoes;

#[derive(Default, PartialEq)]
struct Alteracoes {
    ram: Option<Option<u32>>,
    jvm: Option<String>,
    janela: Option<(u32, u32)>,
}

impl Alteracoes {
    fn combinar(&mut self, nova: Self) {
        self.ram = nova.ram.or(self.ram);
        self.jvm = nova.jvm.or_else(|| self.jvm.take());
        self.janela = nova.janela.or(self.janela);
    }
}

#[derive(Clone, Copy)]
enum Campo {
    Largura,
    Altura,
    Jvm,
}

pub(in crate::interface) struct Ajustes {
    aberto: bool,
    jvm_aberta: bool,
    ram_propria: bool,
    ram_mb: u32,
    slider: Option<Entity<SliderState>>,
    largura: Entity<InputState>,
    altura: Entity<InputState>,
    jvm: Entity<InputState>,
    pendentes: Alteracoes,
    revisao: u64,
    salvando: bool,
    jogo_depois: Option<Option<String>>,
    erro: Option<String>,
    opcoes: opcoes::Opcoes,
    ambiente: ambiente::Ambiente,
}

fn campo(
    id: &str,
    tipo: Campo,
    inicial: String,
    janela: &mut Window,
    cx: &mut Context<Launcher>,
) -> Entity<InputState> {
    let entrada = cx.new(|cx| {
        let mut campo = InputState::new(janela, cx);
        if matches!(tipo, Campo::Jvm) {
            campo = campo
                .multi_line(true)
                .rows(4)
                .placeholder("-XX:+UseG1GC ...");
        }
        campo.set_value(inicial, janela, cx);
        campo
    });
    let id = id.to_owned();
    cx.subscribe(&entrada, move |tela, _, evento, cx| {
        if matches!(evento, InputEvent::Change) {
            tela.editar_ajuste_instancia(&id, tipo, cx);
        }
    })
    .detach();
    entrada
}

impl Launcher {
    pub(super) fn abrir_ajustes_instancia(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Pagina::Instancia(id) = &self.pagina else {
            return;
        };
        self.preparar_ajustes_instancia(&id.clone(), janela, cx);
    }

    fn preparar_ajustes_instancia(
        &mut self,
        id: &str,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.configuracoes_instancias.contains_key(id) {
            return;
        }
        let Some(instancia) = self.instancias.iter().find(|instancia| instancia.id == id) else {
            return;
        };
        let global = self.configuracoes.as_ref();
        let largura = campo(
            id,
            Campo::Largura,
            instancia.width.unwrap_or(854).to_string(),
            janela,
            cx,
        );
        let altura = campo(
            id,
            Campo::Altura,
            instancia.height.unwrap_or(480).to_string(),
            janela,
            cx,
        );
        let jvm = campo(
            id,
            Campo::Jvm,
            instancia
                .java_args
                .clone()
                .unwrap_or_else(|| global.map_or_else(String::new, |g| g.java_args.clone())),
            janela,
            cx,
        );
        self.configuracoes_instancias.insert(
            id.to_owned(),
            Ajustes {
                largura,
                altura,
                jvm,
                aberto: false,
                jvm_aberta: false,
                ram_propria: instancia.memory.is_some(),
                ram_mb: instancia
                    .memory
                    .unwrap_or_else(|| global.map_or(4096, |g| g.ram_mb)),
                slider: None,
                pendentes: Alteracoes::default(),
                revisao: 0,
                salvando: false,
                jogo_depois: None,
                erro: None,
                opcoes: opcoes::Opcoes::default(),
                ambiente: ambiente::Ambiente::novo(instancia, janela, cx),
            },
        );
        self.carregar_ram(cx);
    }

    fn abrir_desempenho_instancia(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(ajustes) = self.configuracoes_instancias.get_mut(id) else {
            return;
        };
        ajustes.aberto = !ajustes.aberto;
        if ajustes.aberto && ajustes.slider.is_none() {
            let limite = self
                .tela_configuracoes
                .ram_maquina
                .unwrap_or(32768)
                .clamp(512, 32768);
            let controle = controle_ram(limite, ajustes.ram_mb);
            ajustes.ram_mb = controle.value().start() as u32;
            let slider = cx.new(|_| controle);
            let destino = id.to_owned();
            cx.subscribe(&slider, move |tela, _, SliderEvent::Change(valor), cx| {
                if let Some(ajustes) = tela
                    .configuracoes_instancias
                    .get_mut(&destino)
                    .filter(|a| a.ram_propria)
                {
                    let ram = valor.start() as u32;
                    ajustes.ram_mb = ram;
                    tela.agendar_ajustes(
                        &destino,
                        Alteracoes {
                            ram: Some(Some(ram)),
                            ..Alteracoes::default()
                        },
                        cx,
                    );
                }
            })
            .detach();
            ajustes.slider = Some(slider);
        }
        cx.notify();
    }

    fn editar_ajuste_instancia(&mut self, id: &str, tipo: Campo, cx: &mut Context<Self>) {
        let Some(ajustes) = self.configuracoes_instancias.get_mut(id) else {
            return;
        };
        let mut alteracoes = Alteracoes::default();
        match tipo {
            Campo::Jvm => alteracoes.jvm = Some(ajustes.jvm.read(cx).value().trim().to_owned()),
            Campo::Largura | Campo::Altura => {
                let largura = ajustes.largura.read(cx).value().parse::<u32>();
                let altura = ajustes.altura.read(cx).value().parse::<u32>();
                if let (Ok(largura @ 320..=7680), Ok(altura @ 240..=4320)) = (largura, altura) {
                    alteracoes.janela = Some((largura, altura));
                } else {
                    // Uma edição incompleta cancela apenas a resolução ainda não gravada.
                    ajustes.pendentes.janela = None;
                    return;
                }
            }
        }
        self.agendar_ajustes(id, alteracoes, cx);
    }

    fn agendar_ajustes(&mut self, id: &str, alteracoes: Alteracoes, cx: &mut Context<Self>) {
        let Some(ajustes) = self.configuracoes_instancias.get_mut(id) else {
            return;
        };
        ajustes.pendentes.combinar(alteracoes);
        ajustes.revisao += 1;
        ajustes.erro = None;
        let revisao = ajustes.revisao;
        let id = id.to_owned();
        cx.spawn(async move |tela, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(180))
                .await;
            let _ = tela.update(cx, |tela, cx| {
                if tela
                    .configuracoes_instancias
                    .get(&id)
                    .is_some_and(|a| a.revisao == revisao)
                {
                    tela.gravar_ajustes_instancia(&id, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn gravar_ajustes_instancia(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let Some(ajustes) = self
            .configuracoes_instancias
            .get_mut(id)
            .filter(|a| !a.salvando && a.pendentes != Alteracoes::default())
        else {
            return;
        };
        ajustes.salvando = true;
        ajustes.erro = None;
        let alteracoes = mem::take(&mut ajustes.pendentes);
        let id = id.to_owned();
        let alvo = id.clone();
        let jvm = alteracoes.jvm.clone();
        let (largura, altura) = alteracoes.janela.unzip();
        let ram = alteracoes.ram;
        let tarefa = self.runtime.spawn(async move {
            instancias_basicas::update_instance_settings(
                &estado,
                alvo,
                ram.flatten(),
                ram.map(|r| r.is_some()),
                jvm.clone(),
                jvm.map(|_| true),
                None,
                largura,
                altura,
            )
            .await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let Some(ajustes) = tela.configuracoes_instancias.get_mut(&id) else {
                    return;
                };
                ajustes.salvando = false;
                match resultado {
                    Ok(()) => {
                        if let Some(instancia) = tela.instancias.iter_mut().find(|i| i.id == id) {
                            if let Some(ram) = alteracoes.ram {
                                instancia.memory = ram;
                            }
                            if let Some(jvm) = alteracoes.jvm {
                                instancia.java_args = Some(jvm);
                            }
                            if let Some((largura, altura)) = alteracoes.janela {
                                instancia.width = Some(largura);
                                instancia.height = Some(altura);
                            }
                        }
                        if ajustes.pendentes != Alteracoes::default() {
                            tela.gravar_ajustes_instancia(&id, cx);
                        } else if let Some(endereco) = ajustes.jogo_depois.take() {
                            tela.executar_jogo(id.clone(), endereco, cx);
                        }
                        tela.concluir_fechamento_ajustes(cx);
                    }
                    Err(erro) => {
                        let mut reenviar = alteracoes;
                        reenviar.combinar(mem::take(&mut ajustes.pendentes));
                        ajustes.pendentes = reenviar;
                        ajustes.erro = Some(erro.clone());
                        if ajustes.jogo_depois.take().is_some()
                            || std::mem::take(&mut tela.fechar_depois_ajustes)
                        {
                            tela.mostrar_erro(erro, cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::interface) fn ajustes_impedem_jogo(
        &mut self,
        id: &str,
        endereco: Option<String>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(ajustes) = self.configuracoes_instancias.get_mut(id) else {
            return false;
        };
        if !ajustes.salvando && ajustes.pendentes == Alteracoes::default() {
            return false;
        }
        ajustes.jogo_depois = Some(endereco);
        self.gravar_ajustes_instancia(id, cx);
        true
    }

    pub(in crate::interface) fn pode_fechar_ajustes_instancias(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        let pendentes: Vec<_> = self
            .configuracoes_instancias
            .iter()
            .filter(|(_, ajustes)| {
                ajustes.salvando
                    || ajustes.pendentes != Alteracoes::default()
                    || ajustes.opcoes.gravando()
                    || ajustes.ambiente.migrando
            })
            .map(|(id, _)| id.clone())
            .collect();
        if pendentes.is_empty() {
            return true;
        }
        self.fechar_depois_ajustes = true;
        for id in pendentes {
            self.gravar_ajustes_instancia(&id, cx);
        }
        false
    }

    fn concluir_fechamento_ajustes(&mut self, cx: &mut Context<Self>) {
        if self.fechar_depois_ajustes && self.pode_fechar_ajustes_instancias(cx) {
            self.fechar_depois_ajustes = false;
            if self.pode_fechar_configuracoes(cx) {
                let janela = self.tela_configuracoes.janela;
                cx.defer(move |app| {
                    let _ = janela.update(app, |_, janela, _| janela.remove_window());
                });
            }
        }
    }

    pub(super) fn ajustes_da_instancia(&self, id: &str, cx: &mut Context<Self>) -> Option<Div> {
        let ajustes = self.configuracoes_instancias.get(id)?;
        let destino = id.to_owned();
        Some(
            div()
                .w_full()
                .max_w(px(768.))
                .flex()
                .flex_col()
                .gap_5()
                .child(self.secao_ambiente(id, &ajustes.ambiente, cx))
                .when(!ajustes.ambiente.migrando, |corpo| {
                    corpo
                        .child(
                            secao(
                                "Desempenho",
                                "cpu",
                                self.acento().texto(),
                                ajustes.aberto,
                                cx,
                                move |tela, _, cx| {
                                    tela.abrir_desempenho_instancia(&destino, cx);
                                },
                            )
                            .when(ajustes.aberto, |secao| {
                                secao.child(self.desempenho_instancia(id, ajustes, cx))
                            }),
                        )
                        .child(self.secao_opcoes_jogo(id, &ajustes.opcoes, cx))
                }),
        )
    }

    fn desempenho_instancia(&self, id: &str, ajustes: &Ajustes, cx: &mut Context<Self>) -> Div {
        let total = self
            .tela_configuracoes
            .ram_maquina
            .unwrap_or(32768)
            .max(512);
        let limite = total.min(32768);
        let cor = self.acento();
        let propria = ajustes.ram_propria;
        let ram = if propria {
            ajustes.ram_mb
        } else {
            self.configuracoes.as_ref().map_or(4096, |g| g.ram_mb)
        };
        let proporcao = ram as f32 / total as f32;
        let id_chave = id.to_owned();
        let id_jvm = id.to_owned();
        div().p_5().flex().flex_col().gap_4().border_t_1().border_color(rgba(0xffffff14))
            .child(div().id("ram-propria-instancia").w(px(185.)).flex().items_center().gap_2p5().cursor_pointer().focusable().tab_stop(true)
                .child(rotulo("ALOCAÇÃO PRÓPRIA"))
                .child(div().relative().w(px(44.)).h(px(24.)).border_1()
                    .border_color(if propria { cor.fundo(140) } else { rgba(0xffffff26) })
                    .bg(if propria { cor.fundo(64) } else { rgba(0xffffff0a) })
                    .child(crate::interface::animacoes::reposicionar("indicador-ram", div().absolute().top_1().left(px(if propria { 24. } else { 4. })).size(px(14.)).bg(rgb(0xffffff))).com_mola()))
                .on_click(cx.listener(move |tela, _, _, cx| {
                    if let Some(ajustes) = tela.configuracoes_instancias.get_mut(&id_chave) {
                        ajustes.ram_propria = !ajustes.ram_propria;
                        let ram = ajustes.ram_propria.then_some(ajustes.ram_mb);
                        tela.agendar_ajustes(&id_chave, Alteracoes { ram: Some(ram), ..Alteracoes::default() }, cx);
                    }
                })))
            .child(div().flex().flex_wrap().justify_between().items_end().gap_3()
                .child(div().child(titulo("Memória RAM do modpack", "cpu")).child(ajuda(if propria {
                    "Este modpack utiliza uma alocação exclusiva."
                } else { "Usando a memória RAM padrão definida nas configurações do Launcher." })))
                .child(div().flex().items_baseline().gap_1().text_color(cor.claro())
                    .child(div().text_lg().font_weight(FontWeight::BLACK).child(format!("{:.1} GB", ram as f32 / 1024.)))
                    .child(rotulo(format!("/ {:.0} GB", total as f32 / 1024.)))))
            .child(div().relative().h(px(8.)).bg(rgba(0xffffff0f))
                .when(!propria, |barra| barra.opacity(0.55))
                .child(div().h_full().w(gpui::relative(proporcao.min(1.)))
                    .bg(if proporcao > 0.75 { rgb(0xfbbf24) } else { cor.claro() }))
                .children(ajustes.slider.as_ref().filter(|_| propria).map(|slider| {
                    Slider::new(slider).absolute().left_0().right_0().top(px(-8.)).opacity(0.)
                })))
            .child(div().flex().justify_between().items_center().when(!propria,|d|d.opacity(0.55))
                .child(rotulo("512 MB"))
                .child(div().flex().gap_2().children([2,4,8,16].into_iter().filter(|v| v * 1024 <= limite).map(|gb| {
                    let id = id.to_owned();
                    div().id(("ram-instancia-preset",gb)).px_1p5().py_0p5().text_size(px(10.)).font_weight(FontWeight::BOLD).text_color(rgba(0xffffff59)).child(format!("{gb} GB"))
                        .when(ram == gb * 1024, |b| b.text_color(cor.claro()))
                        .when(!propria, |b| b.cursor_not_allowed())
                        .when(propria, |b| b.cursor_pointer().hover(|d|d.text_color(rgba(0xffffffb3))).on_click(cx.listener(move |tela, _, janela, cx| {
                            let Some(ajustes) = tela.configuracoes_instancias.get_mut(&id) else { return };
                            ajustes.ram_mb = gb * 1024;
                            if let Some(slider) = &ajustes.slider {
                                slider.update(cx, |slider, cx| slider.set_value((gb * 1024) as f32, janela, cx));
                            }
                            tela.agendar_ajustes(&id, Alteracoes { ram: Some(Some(gb * 1024)), ..Alteracoes::default() }, cx);
                        })))
                })))
                .child(rotulo(format!("{:.0} GB", limite as f32 / 1024.))))
            .when(proporcao > 0.75, |area| area.child(div().flex().items_center().gap_2().text_size(px(10.)).text_color(rgba(0xfcd34db3)).child(icone("alerta",12.)).child("Mais de 75% da RAM pode deixar o sistema instável.")))
            .child(div().flex().flex_col().gap_3().pt_4().border_t_1().border_color(rgba(0xffffff14))
                .child(div().child(titulo("Resolução da janela", "monitor")).child(ajuda("Tamanho usado ao iniciar esta instância em modo janela.")))
                .child(div().max_w(px(448.)).flex().items_end().gap_2()
                    .child(entrada("LARGURA", &ajustes.largura, false))
                    .child(div().pb_2().child("×"))
                    .child(entrada("ALTURA", &ajustes.altura, false))))
            .child(div().flex().flex_col().gap_3().pt_4().border_t_1().border_color(rgba(0xffffff14))
                .child(div().id("jvm-instancia").cursor_pointer().focusable().tab_stop(true).flex().justify_between()
                    .child(titulo("Argumentos JVM", "terminal"))
                    .child(icone(if ajustes.jvm_aberta { "chevronCima" } else { "chevronBaixo" }, 13.))
                    .on_click(cx.listener(move |tela, _, _, cx| {
                        if let Some(ajustes) = tela.configuracoes_instancias.get_mut(&id_jvm) {
                            ajustes.jvm_aberta = !ajustes.jvm_aberta;
                            cx.notify();
                        }
                    })))
                .when(ajustes.jvm_aberta, |area| area
                    .child(div().flex().gap_2().children(PERFIS_JVM.into_iter().map(|(nome, descricao, args)| {
                        let id = id.to_owned();
                        painel().id(nome).flex_1().min_w_0().bg(rgba(0xffffff06)).p_3().text_size(px(11.)).cursor_pointer().hover(|d|d.bg(rgba(0xffffff0d)))
                            .when(ajustes.jvm.read(cx).value() == args, |b| b.bg(cor.fundo(26)).border_color(cor.fundo(77)))
                            .child(div().font_weight(FontWeight::BOLD).child(nome)).child(div().mt_0p5().text_size(px(9.)).opacity(0.6).child(descricao))
                            .on_click(cx.listener(move |tela, _, janela, cx| {
                                if let Some(ajustes) = tela.configuracoes_instancias.get(&id) {
                                    ajustes.jvm.update(cx, |campo, cx| campo.set_value(args, janela, cx));
                                    tela.editar_ajuste_instancia(&id, Campo::Jvm, cx);
                                }
                            }))
                    })))
                    .child(painel().bg(rgba(0xffffff06)).p_2().child(Input::new(&ajustes.jvm).appearance(false).h(px(96.)).font_family("monospace").text_xs()))))
            .children(ajustes.erro.as_ref().map(|erro| {
                let id = id.to_owned();
                div().flex().gap_2().items_center().text_color(rgb(0xfca5a5))
                    .child(erro.clone())
                    .child(acao("tentar-ajustes", "Tentar novamente", "recarregar").on_click(
                        cx.listener(move |tela, _, _, cx| tela.gravar_ajustes_instancia(&id, cx)),
                    ))
            }))
    }
}

fn secao(
    nome: &'static str,
    figura: &'static str,
    acento: gpui::Rgba,
    aberta: bool,
    cx: &mut Context<Launcher>,
    acionar: impl Fn(&mut Launcher, &mut Window, &mut Context<Launcher>) + 'static,
) -> Div {
    div()
        .flex_shrink_0()
        .max_w(px(768.))
        .w_full()
        .border_1()
        .border_color(rgba(0xffffff1a))
        .bg(rgb(0x171717))
        .child(
            div()
                .id(nome)
                .flex()
                .items_center()
                .gap_3()
                .px_5()
                .py_4()
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .hover(|b| b.bg(rgba(0xffffff06)))
                .child(
                    div()
                        .size(px(36.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .border_1()
                        .border_color(rgba(0xffffff1a))
                        .bg(rgba(0xffffff06))
                        .text_color(acento)
                        .child(icone(figura, 15.)),
                )
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(nome),
                )
                .child(div().text_color(rgba(0xffffff66)).child(icone(
                    if aberta {
                        "chevronCima"
                    } else {
                        "chevronBaixo"
                    },
                    15.,
                )))
                .on_click(cx.listener(move |tela, _, janela, cx| acionar(tela, janela, cx))),
        )
}

fn titulo(texto: &'static str, figura: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_sm()
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(0xffffffd9))
        .child(icone(figura, 13.))
        .child(texto)
}

fn rotulo(texto: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(0xffffff73))
        .child(texto.into())
}

fn ajuda(texto: &'static str) -> Div {
    div()
        .mt_1()
        .text_size(px(11.))
        .text_color(rgba(0xffffff73))
        .child(texto)
}

fn entrada(nome: &'static str, campo: &Entity<InputState>, desabilitado: bool) -> Div {
    div()
        .min_w_0()
        .flex_1()
        .flex()
        .flex_col()
        .gap_1()
        .child(rotulo(nome))
        .child(
            painel()
                .bg(rgba(0xffffff06))
                .child(Input::new(campo).appearance(false).disabled(desabilitado)),
        )
}
