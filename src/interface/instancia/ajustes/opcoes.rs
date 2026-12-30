use std::collections::BTreeMap;

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, AppContext, Context, Div, Entity, InteractiveElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::{
    input::{Input, InputEvent, InputState},
    select::{Select, SelectEvent, SelectItem, SelectState},
    IndexPath,
};

use crate::{
    aplicacao::configuracoes_jogo,
    interface::componentes::{acao, base_acao},
};

use super::{painel, secao, Launcher};

#[derive(Default)]
pub(super) struct Opcoes {
    abertas: bool,
    carregando: bool,
    salvando: bool,
    salvo: bool,
    erro: Option<String>,
    dados: Option<Dados>,
}

impl Opcoes {
    pub(super) fn gravando(&self) -> bool {
        self.salvando
    }
}

struct Dados {
    valores: BTreeMap<String, String>,
    campos: Vec<Campo>,
}

#[derive(Clone)]
enum Edicao {
    Numero(Entity<InputState>),
    Selecao(Entity<SelectState<Vec<Item>>>),
}

#[derive(Clone)]
struct Item {
    valor: String,
    titulo: SharedString,
}

impl SelectItem for Item {
    type Value = String;
    fn title(&self) -> SharedString {
        self.titulo.clone()
    }
    fn value(&self) -> &String {
        &self.valor
    }
}

#[derive(Clone, Copy)]
enum Conversao {
    Inteiro,
    Proporcao(u32),
    CampoVisao,
    Booleano,
}

#[derive(Clone, Copy)]
struct Definicao {
    chave: &'static str,
    titulo: &'static str,
    minimo: u32,
    maximo: u32,
    unidade: &'static str,
    conversao: Conversao,
    selecao: bool,
}

impl Definicao {
    const fn numero(
        chave: &'static str,
        titulo: &'static str,
        minimo: u32,
        maximo: u32,
        unidade: &'static str,
        conversao: Conversao,
        selecao: bool,
    ) -> Self {
        Self {
            chave,
            titulo,
            minimo,
            maximo,
            unidade,
            conversao,
            selecao,
        }
    }
    const fn booleana(chave: &'static str, titulo: &'static str) -> Self {
        Self::numero(chave, titulo, 0, 1, "", Conversao::Booleano, true)
    }

    fn para_interface(self, bruto: &str) -> String {
        if matches!(self.conversao, Conversao::Booleano) {
            return bruto.to_owned();
        }
        let Ok(valor) = bruto.parse::<f64>() else {
            return String::new();
        };
        let numero = match self.conversao {
            Conversao::CampoVisao => valor * 40. + 70.,
            Conversao::Proporcao(escala) => valor * f64::from(escala),
            _ => valor,
        };
        format!("{numero:.0}")
    }

    fn para_jogo(self, interface: &str) -> Result<String, String> {
        let interface = interface.trim();
        if interface.is_empty() || matches!(self.conversao, Conversao::Booleano) {
            return Ok(interface.to_owned());
        }
        let valor = interface
            .parse::<u32>()
            .ok()
            .filter(|valor| (self.minimo..=self.maximo).contains(valor))
            .ok_or_else(|| {
                format!(
                    "{} deve estar entre {} e {}.",
                    self.titulo, self.minimo, self.maximo
                )
            })?;
        let valor = match self.conversao {
            Conversao::CampoVisao => (f64::from(valor) - 70.) / 40.,
            Conversao::Proporcao(escala) => f64::from(valor) / f64::from(escala),
            _ => f64::from(valor),
        };
        Ok(valor.to_string())
    }

    fn itens(self) -> Vec<Item> {
        let padrao = Item {
            valor: String::new(),
            titulo: "Padrão do jogo".into(),
        };
        if matches!(self.conversao, Conversao::Booleano) {
            return vec![
                padrao,
                Item {
                    valor: "true".into(),
                    titulo: "Ativado".into(),
                },
                Item {
                    valor: "false".into(),
                    titulo: "Desativado".into(),
                },
            ];
        }
        std::iter::once(padrao)
            .chain((self.minimo..=self.maximo).map(|valor| {
                let titulo = match self.chave {
                    "renderDistance" => format!("{valor} chunks"),
                    "maxFps" if valor == self.maximo => "Ilimitado".into(),
                    "maxFps" => format!("{valor} FPS"),
                    "guiScale" if valor == 0 => "0 — Automática".into(),
                    _ => valor.to_string(),
                };
                Item {
                    valor: valor.to_string(),
                    titulo: titulo.into(),
                }
            }))
            .collect()
    }
}

const CAMPOS: [Definicao; 11] = [
    Definicao::numero(
        "renderDistance",
        "Distância de renderização",
        2,
        64,
        "chunks",
        Conversao::Inteiro,
        true,
    ),
    Definicao::numero(
        "maxFps",
        "Limite de FPS",
        0,
        260,
        "260 = ilimitado",
        Conversao::Inteiro,
        true,
    ),
    Definicao::numero(
        "fov",
        "Campo de visão",
        30,
        110,
        "graus",
        Conversao::CampoVisao,
        false,
    ),
    Definicao::numero(
        "gamma",
        "Brilho",
        0,
        100,
        "%",
        Conversao::Proporcao(100),
        false,
    ),
    Definicao::numero(
        "mouseSensitivity",
        "Sensibilidade do mouse",
        0,
        200,
        "%",
        Conversao::Proporcao(200),
        false,
    ),
    Definicao::numero(
        "guiScale",
        "Escala da interface",
        0,
        3,
        "0 = automática",
        Conversao::Inteiro,
        true,
    ),
    Definicao::numero(
        "soundCategory_master",
        "Volume geral",
        0,
        100,
        "%",
        Conversao::Proporcao(100),
        false,
    ),
    Definicao::numero(
        "soundCategory_music",
        "Música",
        0,
        100,
        "%",
        Conversao::Proporcao(100),
        false,
    ),
    Definicao::booleana("fullscreen", "Tela cheia"),
    Definicao::booleana("autoJump", "Pulo automático"),
    Definicao::booleana("invertYMouse", "Inverter eixo Y do mouse"),
];

#[derive(Clone)]
struct Campo {
    definicao: Definicao,
    edicao: Edicao,
}

impl Campo {
    fn novo(
        mut definicao: Definicao,
        valores: &BTreeMap<String, String>,
        id: &str,
        janela: &mut Window,
        cx: &mut Context<Launcher>,
    ) -> Self {
        definicao.chave = match definicao.chave {
            "soundCategory_master" if valores.contains_key("sound") => "sound",
            "soundCategory_music" if valores.contains_key("music") => "music",
            chave => chave,
        };
        let valor = definicao.para_interface(
            valores
                .get(definicao.chave)
                .map(String::as_str)
                .unwrap_or(""),
        );
        let id = id.to_owned();
        let edicao = if definicao.selecao {
            let itens = definicao.itens();
            let indice = itens
                .iter()
                .position(|item| item.valor == valor)
                .unwrap_or(0);
            let campo =
                cx.new(|cx| SelectState::new(itens, Some(IndexPath::new(indice)), janela, cx));
            cx.subscribe(&campo, move |tela, _, _: &SelectEvent<Vec<Item>>, cx| {
                tela.opcoes_editadas(&id, cx)
            })
            .detach();
            Edicao::Selecao(campo)
        } else {
            let campo = cx.new(|cx| {
                let mut campo = InputState::new(janela, cx).placeholder("Padrão do jogo");
                campo.set_value(valor, janela, cx);
                campo
            });
            cx.subscribe(&campo, move |tela, _, evento, cx| {
                if matches!(evento, InputEvent::Change) {
                    tela.opcoes_editadas(&id, cx);
                }
            })
            .detach();
            Edicao::Numero(campo)
        };
        Self { definicao, edicao }
    }

    fn valor(&self, cx: &gpui::App) -> String {
        match &self.edicao {
            Edicao::Numero(entrada) => entrada.read(cx).value().trim().to_owned(),
            Edicao::Selecao(selecao) => selecao
                .read(cx)
                .selected_value()
                .cloned()
                .unwrap_or_default(),
        }
    }

    fn render(&self, indisponivel: bool, id: &str, cx: &mut Context<Launcher>) -> Div {
        let controle = match &self.edicao {
            Edicao::Numero(campo) => painel()
                .bg(rgb(0x202020))
                .child(Input::new(campo).appearance(false).disabled(indisponivel)),
            Edicao::Selecao(campo) => div().child(
                Select::new(campo)
                    .appearance(false)
                    .icon(gpui_component::Icon::empty().path("chevronBaixo"))
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgb(0x202020))
                    .disabled(indisponivel),
            ),
        };
        let numerico = !matches!(self.definicao.conversao, Conversao::Booleano);
        let controle = controle.when(numerico && !indisponivel, |controle| {
            let campo = self.clone();
            let id = id.to_owned();
            controle.on_scroll_wheel(cx.listener(
                move |tela, evento: &gpui::ScrollWheelEvent, janela, cx| {
                    let dy = evento.delta.pixel_delta(janela.line_height()).y;
                    if evento.modifiers.control || dy == px(0.) {
                        return;
                    }
                    cx.stop_propagation();
                    let atual = campo.valor(cx);
                    let novo = campo.definicao.rolar(&atual, dy > px(0.));
                    if atual == novo {
                        return;
                    }
                    match &campo.edicao {
                        Edicao::Numero(entrada) => {
                            entrada.update(cx, |entrada, cx| entrada.set_value(novo, janela, cx))
                        }
                        Edicao::Selecao(selecao) => selecao.update(cx, |selecao, cx| {
                            selecao.set_selected_value(&novo, janela, cx)
                        }),
                    }
                    tela.opcoes_editadas(&id, cx);
                },
            ))
        });
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .text_xs()
                    .text_color(rgba(0xffffff99))
                    .child(self.definicao.titulo),
            )
            .child(controle)
            .when(!self.definicao.selecao, |area| {
                area.child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgba(0xffffff4d))
                        .child(self.definicao.unidade),
                )
            })
    }
}

impl Definicao {
    fn rolar(self, atual: &str, subir: bool) -> String {
        let minimo = i64::from(self.minimo);
        let valor = atual
            .parse::<i64>()
            .unwrap_or(minimo - 1)
            .saturating_add(if subir { 1 } else { -1 });
        if valor < minimo {
            String::new()
        } else {
            valor.min(i64::from(self.maximo)).to_string()
        }
    }
}

impl Dados {
    fn alteracoes(&self, cx: &gpui::App) -> Result<BTreeMap<String, String>, String> {
        self.campos
            .iter()
            .filter_map(|campo| {
                let definicao = campo.definicao;
                let valor = campo.valor(cx);
                let anterior = self
                    .valores
                    .get(definicao.chave)
                    .map(String::as_str)
                    .unwrap_or("");
                (valor != definicao.para_interface(anterior)).then(|| {
                    definicao
                        .para_jogo(&valor)
                        .map(|valor| (definicao.chave.to_owned(), valor))
                })
            })
            .collect()
    }
}

impl Launcher {
    fn opcoes_editadas(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(ajustes) = self.configuracoes_instancias.get_mut(id) {
            ajustes.opcoes.salvo = false;
            ajustes.opcoes.erro = None;
            cx.notify();
        }
    }

    fn carregar_opcoes_jogo(&mut self, id: &str, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let Some(ajustes) = self.configuracoes_instancias.get_mut(id) else {
            return;
        };
        let opcoes = &mut ajustes.opcoes;
        if opcoes.carregando || opcoes.salvando {
            return;
        }
        opcoes.carregando = true;
        opcoes.erro = None;
        opcoes.salvo = false;
        let id = id.to_owned();
        let alvo = id.clone();
        let tarefa = self.runtime.spawn(async move {
            configuracoes_jogo::obter_configuracoes_jogo(alvo, &estado).await
        });
        cx.spawn_in(janela, async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = cx.update(|janela, app| {
                let _ = tela.update(app, |tela, cx| {
                    let dados = resultado.map(|valores| {
                        let campos = CAMPOS
                            .into_iter()
                            .map(|definicao| Campo::novo(definicao, &valores, &id, janela, cx))
                            .collect();
                        Dados { valores, campos }
                    });
                    let Some(ajustes) = tela.configuracoes_instancias.get_mut(&id) else {
                        return;
                    };
                    let opcoes = &mut ajustes.opcoes;
                    opcoes.carregando = false;
                    match dados {
                        Ok(dados) => opcoes.dados = Some(dados),
                        Err(erro) => opcoes.erro = Some(erro),
                    }
                    cx.notify();
                });
            });
        })
        .detach();
        cx.notify();
    }

    fn salvar_opcoes_jogo(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let Some(ajustes) = self.configuracoes_instancias.get_mut(id) else {
            return;
        };
        let opcoes = &mut ajustes.opcoes;
        let Some(dados) = opcoes.dados.as_ref().filter(|_| !opcoes.salvando) else {
            return;
        };
        let alteracoes = match dados.alteracoes(cx) {
            Ok(alteracoes) if alteracoes.is_empty() => return,
            Ok(alteracoes) => alteracoes,
            Err(erro) => {
                opcoes.erro = Some(erro);
                cx.notify();
                return;
            }
        };
        opcoes.salvando = true;
        opcoes.erro = None;
        let id = id.to_owned();
        let alvo = id.clone();
        let tarefa = self.runtime.spawn(async move {
            configuracoes_jogo::salvar_configuracoes_jogo(alvo, alteracoes, &estado).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let Some(ajustes) = tela.configuracoes_instancias.get_mut(&id) else {
                    return;
                };
                let opcoes = &mut ajustes.opcoes;
                opcoes.salvando = false;
                match resultado {
                    Ok(valores) => {
                        if let Some(dados) = opcoes.dados.as_mut() {
                            dados.valores = valores;
                        }
                        opcoes.salvo = true;
                        tela.concluir_fechamento_ajustes(cx);
                    }
                    Err(erro) => {
                        opcoes.erro = Some(erro.clone());
                        if std::mem::take(&mut tela.fechar_depois_ajustes) {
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

    pub(super) fn secao_opcoes_jogo(
        &self,
        id: &str,
        opcoes: &Opcoes,
        cx: &mut Context<Self>,
    ) -> Div {
        let destino = id.to_owned();
        secao(
            "Opções do Minecraft",
            "engrenagem",
            self.acento().texto(),
            opcoes.abertas,
            cx,
            move |tela, janela, cx| {
                let Some(ajustes) = tela.configuracoes_instancias.get_mut(&destino) else {
                    return;
                };
                let opcoes = &mut ajustes.opcoes;
                opcoes.abertas = !opcoes.abertas;
                if opcoes.abertas && opcoes.dados.is_none() {
                    tela.carregar_opcoes_jogo(&destino, janela, cx);
                }
                cx.notify();
            },
        )
        .when(opcoes.abertas, |secao| {
            secao.child(
                div()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .border_t_1()
                    .border_color(rgba(0xffffff14))
                    .when(opcoes.carregando, |area| area.child("Carregando opções…"))
                    .children(opcoes.dados.as_ref().map(|dados| {
                        let salvar = id.to_owned();
                        let acento = self.acento();
                        let habilitado = !opcoes.carregando
                            && !opcoes.salvando
                            && !dados.alteracoes(cx).is_ok_and(|a| a.is_empty());
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(div().grid().grid_cols(2).gap_4().children(
                                dados.campos.iter().map(|campo| {
                                    campo.render(opcoes.salvando || opcoes.carregando, id, cx)
                                }),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .pt_4()
                                    .border_t_1()
                                    .border_color(rgba(0xffffff14))
                                    .child(
                                        base_acao(
                                            "salvar-opcoes-instancia",
                                            if opcoes.salvando {
                                                "Salvando…"
                                            } else {
                                                "Salvar opções"
                                            },
                                            "salvar",
                                        )
                                        .px_4()
                                        .gap_2()
                                        .border_0()
                                        .bg(acento.normal())
                                        .text_color(rgb(0x000000))
                                        .when(!habilitado, |b| b.opacity(0.4).cursor_not_allowed())
                                        .when(
                                            habilitado,
                                            |b| {
                                                b.hover(move |estilo| estilo.bg(acento.claro()))
                                                    .on_click(cx.listener(move |tela, _, _, cx| {
                                                        tela.salvar_opcoes_jogo(&salvar, cx)
                                                    }))
                                            },
                                        ),
                                    )
                                    .when(opcoes.salvo, |area| {
                                        area.child(
                                            div()
                                                .text_xs()
                                                .text_color(self.acento().claro())
                                                .child("Opções salvas."),
                                        )
                                    }),
                            )
                    }))
                    .children(opcoes.erro.as_ref().map(|erro| {
                        let id = id.to_owned();
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .text_color(rgb(0xfca5a5))
                            .child(erro.clone())
                            .child(
                                acao(
                                    "recarregar-opcoes-instancia",
                                    "Recarregar opções",
                                    "recarregar",
                                )
                                .on_click(cx.listener(
                                    move |tela, _, janela, cx| {
                                        tela.carregar_opcoes_jogo(&id, janela, cx)
                                    },
                                )),
                            )
                    })),
            )
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn converte_valores_do_options_txt_sem_perder_a_escala_da_interface() {
        for (chave, exibido, arquivo) in [
            ("fov", "90", "0.5"),
            ("fov", "30", "-1"),
            ("mouseSensitivity", "100", "0.5"),
            ("gamma", "80", "0.8"),
            ("soundCategory_master", "40", "0.4"),
            ("maxFps", "260", "260"),
            ("guiScale", "0", "0"),
        ] {
            let campo = CAMPOS.iter().find(|campo| campo.chave == chave).unwrap();
            assert_eq!(campo.para_interface(arquivo), exibido);
            assert_eq!(campo.para_jogo(exibido).unwrap(), arquivo);
            assert_eq!(campo.para_jogo("").unwrap(), "");
            assert!(campo.para_jogo(&(campo.maximo + 1).to_string()).is_err());
        }
    }

    #[test]
    fn alterna_entre_padrao_e_minimo_e_respeita_maximo() {
        for campo in CAMPOS
            .iter()
            .filter(|d| !matches!(d.conversao, Conversao::Booleano))
        {
            assert_eq!(campo.rolar("", true), campo.minimo.to_string());
            assert_eq!(campo.rolar("", false), "");
            assert_eq!(campo.rolar(&campo.minimo.to_string(), false), "");
            assert_eq!(
                campo.rolar(&campo.maximo.to_string(), true),
                campo.maximo.to_string()
            );
            assert_eq!(
                campo.rolar(&campo.maximo.to_string(), false),
                (campo.maximo - 1).to_string()
            );
        }
    }
}
