use std::{cmp::Ordering, rc::Rc};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, rgba, AppContext, Context, Div, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, StatefulInteractiveElement, Styled, StyledImage,
};
use gpui_component::menu::{ContextMenuExt, PopupMenuItem};

use crate::{
    aplicacao::{conteudo_instalado::ConteudoInstaladoDetalhado, mods_conteudo},
    comandos::progresso_operacao::ProgressoOperacao,
    favoritos::ProjetoFavorito,
    interface::{
        componentes::{acao, icone, Dica},
        Launcher, Pagina,
    },
};

mod catalogo;
pub(super) use catalogo::{buscar_sugestoes, Sugestao};

fn item_menu_acao(imagem: &'static str, rotulo: &'static str) -> PopupMenuItem {
    PopupMenuItem::element(move |_, _| {
        div()
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(13.))
            .child(icone(imagem, 13.))
            .child(rotulo)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Coluna {
    Nome,
    Ativo,
    Versao,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Sentido {
    #[default]
    Crescente,
    Decrescente,
    Atualizacoes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Ordenacao {
    coluna: Coluna,
    sentido: Sentido,
}

impl Default for Ordenacao {
    fn default() -> Self {
        Self {
            coluna: Coluna::Nome,
            sentido: Sentido::default(),
        }
    }
}

impl Ordenacao {
    fn alternar(&mut self, coluna: Coluna) {
        self.sentido = match (self.coluna == coluna, self.sentido, coluna) {
            (true, Sentido::Crescente, _) => Sentido::Decrescente,
            (true, Sentido::Decrescente, Coluna::Versao) => Sentido::Atualizacoes,
            _ => Sentido::Crescente,
        };
        self.coluna = coluna;
    }

    fn comparar(&self, a: &Linha<'_>, b: &Linha<'_>) -> Ordering {
        if self.sentido == Sentido::Atualizacoes {
            let disponibilidade = b.sugestao.is_some().cmp(&a.sugestao.is_some());
            if !disponibilidade.is_eq() {
                return disponibilidade;
            }
        }
        let ordem = match self.coluna {
            Coluna::Nome => natural(&a.nome, &b.nome),
            Coluna::Ativo => b.item.enabled.cmp(&a.item.enabled),
            Coluna::Versao => natural(&a.versao_ordenacao, &b.versao_ordenacao),
        };
        let ordem = if self.sentido == Sentido::Decrescente {
            ordem.reverse()
        } else {
            ordem
        };
        ordem
            .then_with(|| natural(&a.nome, &b.nome))
            .then_with(|| natural(&a.arquivo_ordenacao, &b.arquivo_ordenacao))
    }
}

fn natural(mut a: &str, mut b: &str) -> Ordering {
    while let (Some(cha), Some(chb)) = (a.chars().next(), b.chars().next()) {
        if cha.is_ascii_digit() && chb.is_ascii_digit() {
            let na = a.bytes().take_while(u8::is_ascii_digit).count();
            let nb = b.bytes().take_while(u8::is_ascii_digit).count();
            let digitos_a = a[..na].trim_start_matches('0');
            let digitos_b = b[..nb].trim_start_matches('0');
            let ordem = digitos_a
                .len()
                .cmp(&digitos_b.len())
                .then_with(|| digitos_a.cmp(digitos_b));
            if !ordem.is_eq() {
                return ordem;
            }
            a = &a[na..];
            b = &b[nb..];
        } else {
            let ordem = cha.cmp(&chb);
            if !ordem.is_eq() {
                return ordem;
            }
            a = &a[cha.len_utf8()..];
            b = &b[chb.len_utf8()..];
        }
    }
    a.is_empty().cmp(&b.is_empty()).reverse()
}

struct Linha<'a> {
    item: &'a ConteudoInstaladoDetalhado,
    sugestao: Option<&'a Sugestao>,
    nome: String,
    versao: &'a str,
    versao_ordenacao: String,
    arquivo_ordenacao: String,
}

impl<'a> Linha<'a> {
    fn nova(item: &'a ConteudoInstaladoDetalhado, sugestao: Option<&'a Sugestao>) -> Self {
        let versao = item
            .identificacao
            .as_ref()
            .and_then(|i| i.version.as_deref())
            .unwrap_or(&item.version);
        Self {
            item,
            sugestao,
            nome: item.name.to_lowercase(),
            versao,
            versao_ordenacao: versao.to_lowercase(),
            arquivo_ordenacao: item.file_name.to_lowercase(),
        }
    }

    fn atualizacao(&self, tipo: &str) -> Option<Plano> {
        let sugestao = self.sugestao?;
        Some(Plano {
            arquivo: self.item.file_name.clone(),
            projeto: super::versoes::projeto_item(tipo, self.item)?,
            versao_id: sugestao.versao_id.clone(),
            versao_anterior: self.item.identificacao.as_ref()?.version_id.clone(),
        })
    }
}

#[derive(Clone)]
struct Plano {
    arquivo: String,
    projeto: ProjetoFavorito,
    versao_id: String,
    versao_anterior: Option<String>,
}

pub(super) struct AtualizacaoEmCurso {
    tipo: &'static str,
    arquivo: String,
    porcentagem: u8,
    lote: bool,
}

pub(super) struct Lista {
    busca: String,
    ordem: Ordenacao,
    pub(super) indices: Vec<usize>,
    limites: Vec<gpui::Pixels>,
    arquivos: Rc<[String]>,
    pendentes: Rc<[Plano]>,
}

impl super::Carga {
    // A carga invalida a lista ao receber novos itens ou sugestões.
    pub(super) fn lista_filtrada(
        &self,
        tipo: &str,
        itens: &[ConteudoInstaladoDetalhado],
        detalhe: &super::Detalhe,
        cx: &gpui::App,
    ) -> std::cell::Ref<'_, Lista> {
        let busca = detalhe
            .filtro
            .as_ref()
            .map(|f| f.read(cx).value().to_lowercase())
            .unwrap_or_default();
        let mut cache = self.lista.borrow_mut();
        if cache
            .as_ref()
            .is_none_or(|l| l.busca != busca || l.ordem != detalhe.ordem)
        {
            let mut linhas: Vec<_> = itens
                .iter()
                .enumerate()
                .map(|(i, item)| (i, Linha::nova(item, self.sugestoes.get(&item.file_name))))
                .filter(|(_, l)| l.nome.contains(&busca))
                .collect();
            linhas.sort_by(|(_, a), (_, b)| detalhe.ordem.comparar(a, b));
            let mut limites = Vec::with_capacity(linhas.len() + 1);
            limites.push(px(0.));
            for (_, linha) in &linhas {
                limites.push(limites[limites.len() - 1] + altura_linha(linha.sugestao.is_some()));
            }
            *cache = Some(Lista {
                busca,
                ordem: detalhe.ordem,
                limites,
                indices: linhas.iter().map(|(i, _)| *i).collect(),
                arquivos: linhas
                    .iter()
                    .map(|(_, l)| l.item.file_name.clone())
                    .collect(),
                pendentes: linhas
                    .iter()
                    .filter_map(|(_, l)| l.atualizacao(tipo))
                    .collect(),
            });
        }
        drop(cache);
        std::cell::Ref::map(self.lista.borrow(), |l| l.as_ref().unwrap())
    }
}

impl Launcher {
    pub(super) fn render_conteudo_instalado(
        &self,
        tipo: &'static str,
        itens: &[ConteudoInstaladoDetalhado],
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(detalhe) = &self.detalhe else {
            return div();
        };
        let Some(carga) = detalhe.cargas.get(&super::Aba::Conteudo(tipo)) else {
            return div();
        };
        let lista = carga.lista_filtrada(tipo, itens, detalhe, cx);
        let pendentes = lista.pendentes.clone();
        let lote = detalhe
            .progresso_atualizacao
            .as_ref()
            .is_some_and(|p| p.tipo == tipo && p.lote);
        let habilitado = self.operacao.is_none();
        let selecionados = super::selecao::expandir(tipo, itens, detalhe.selecao.as_ref());
        let visiveis = lista.arquivos.clone();
        let todos = visiveis.iter().all(|n| selecionados.contains(n));
        let selecionando = detalhe.selecao.is_some();
        let acento = self.acento();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .px_6()
                    .pb_4()
                    .border_b_1()
                    .border_color(rgba(0xffffff0d))
                    .children(detalhe.filtro.as_ref().map(|f| {
                        div()
                            .flex()
                            .flex_1()
                            .min_w(px(220.))
                            .rounded(px(8.))
                            .bg(rgba(0xffffff0d))
                            .border_1()
                            .border_color(rgba(0xffffff1a))
                            .child(
                                gpui_component::input::Input::new(f)
                                    .appearance(false)
                                    .cleanable(true)
                                    .prefix(
                                        div()
                                            .text_color(rgba(0xffffff4d))
                                            .child(icone("pesquisar", 16.)),
                                    ),
                            )
                    }))
                    .when(
                        tipo == "mods" && !itens.is_empty() && carga.identificacao.is_none(),
                        |barra| {
                            barra.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_xs()
                                    .text_color(rgba(0xffffff99))
                                    .child(icone("carregando", 14.))
                                    .child("Identificando mods…"),
                            )
                        },
                    )
                    .child(
                        crate::interface::componentes::base_acao(
                            "selecionar-conteudo",
                            if selecionando {
                                "Cancelar seleção"
                            } else {
                                "Selecionar"
                            },
                            None,
                        )
                        .rounded(px(8.))
                        .border_color(rgba(if selecionando { 0xffffff40 } else { 0xffffff1a }))
                        .text_color(rgba(if selecionando { 0xffffffff } else { 0xffffff99 }))
                        .bg(rgba(if selecionando { 0xffffff26 } else { 0xffffff0d }))
                        .hover(|d| d.text_color(rgb(0xffffff)))
                        .on_click(cx.listener(move |t, _, _, cx| {
                            if let Some(d) = &mut t.detalhe {
                                d.selecao = (!selecionando).then(Default::default);
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        crate::interface::componentes::base_acao(
                            "adicionar-conteudo",
                            "Adicionar conteúdo",
                            "mais",
                        )
                        .rounded(px(8.))
                        .px_4()
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .bg(acento.normal())
                        .text_color(rgb(0x000000))
                        .hover(move |d| d.bg(acento.claro()))
                        .on_click(cx.listener(move |t, _, janela, cx| {
                            t.abrir_busca_instancia(tipo, janela, cx)
                        }))
                        .context_menu({
                            let tela = cx.entity().downgrade();
                            move |menu, _, _| {
                                let tela = tela.clone();
                                menu.item(PopupMenuItem::new("Importar arquivos").on_click(
                                    move |_, _, cx| {
                                        let _ = tela
                                            .update(cx, |t, cx| t.selecionar_conteudo(tipo, cx));
                                    },
                                ))
                            }
                        }),
                    ),
            )
            .when(tipo == "mods", |area| {
                let Some(Err(erro)) = &carga.identificacao else {
                    return area;
                };
                area.child(
                    div()
                        .flex()
                        .items_center()
                        .px_6()
                        .py_2()
                        .gap_3()
                        .text_xs()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_color(rgb(0xfcd34d))
                                .child(erro.clone()),
                        )
                        .child(
                            acao("repetir-identificacao", "Tentar novamente", "recarregar")
                                .on_click(cx.listener(move |tela, _, _, cx| {
                                    if let Pagina::Instancia(id) = tela.pagina.clone() {
                                        tela.invalidar_categoria_conteudo(&id, tipo, cx);
                                    }
                                })),
                        ),
                )
            })
            .child(
                self.filtros_instalados(tipo, itens, &selecionados, cx)
                    .when(lote || !pendentes.is_empty(), |barra| {
                        barra.child(
                            acao(
                                "atualizar-todos",
                                "Atualizar todos",
                                if lote { "carregando" } else { "download" },
                            )
                            .border_color(rgba(0xfbbf2440))
                            .bg(rgba(0xf59e0b19))
                            .text_color(rgb(0xfcd34d))
                            .when(habilitado, |botao| {
                                botao.on_click(cx.listener(move |tela, _, _, cx| {
                                    tela.atualizar_conteudos(tipo, pendentes.to_vec(), true, cx);
                                }))
                            })
                            .when(!habilitado, |botao| {
                                botao.opacity(0.45).cursor_not_allowed()
                            }),
                        )
                    }),
            )
            .child(if lista.indices.is_empty() {
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .py_12()
                    .items_center()
                    .gap_3()
                    .text_color(rgba(0xffffff66))
                    .child(div().opacity(0.3).child(icone("pacote", 40.)))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child("Nenhum conteúdo instalado"),
                    )
                    .child(
                        div()
                            .id("adicionar-vazio")
                            .text_sm()
                            .cursor_pointer()
                            .text_color(acento.claro())
                            .hover(|d| d.text_color(acento.texto()))
                            .child("+ Adicionar conteúdo")
                            .on_click(cx.listener(move |t, _, janela, cx| {
                                t.abrir_busca_instancia(tipo, janela, cx)
                            })),
                    )
            } else {
                let posicao = &carga.posicao;
                let (faixa, antes, depois) = faixa_visivel(
                    &lista.limites,
                    -posicao.offset().y,
                    posicao.bounds().size.height,
                );
                let inicio = faixa.start;
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .bg(rgb(0x0d0d0e))
                    .child(
                        self.cabecalho_conteudo_instalado(&detalhe.ordem, visiveis, todos, cx)
                            .flex_shrink_0(),
                    )
                    .child(
                        crate::interface::rolagem::suave(
                            gpui::SharedString::from(format!(
                                "lista-conteudo-{tipo}-{}",
                                carga.consulta
                            )),
                            div()
                                .flex_1()
                                .min_h_0()
                                .child(div().h(antes))
                                .children(lista.indices[faixa].iter().enumerate().map(
                                    |(i, &indice)| {
                                        let item = &itens[indice];
                                        let linha =
                                            Linha::nova(item, carga.sugestoes.get(&item.file_name));
                                        div().h(altura_linha(linha.sugestao.is_some())).child(
                                            self.linha_conteudo_instalado(
                                                tipo,
                                                inicio + i,
                                                &linha,
                                                selecionados.contains(&linha.item.file_name),
                                                detalhe.progresso_atualizacao.as_ref(),
                                                cx,
                                            ),
                                        )
                                    },
                                ))
                                .child(div().h(depois)),
                        )
                        .preservar_posicao(posicao.clone())
                        .com_indicador(self.acento().fundo(153)),
                    )
            })
    }

    fn cabecalho_conteudo_instalado(
        &self,
        ordem: &Ordenacao,
        visiveis: Rc<[String]>,
        todos: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap_4()
            .px_6()
            .py_2()
            .border_b_1()
            .border_color(rgba(0xffffff0d))
            .child(
                div()
                    .w(px(32.))
                    .flex()
                    .justify_center()
                    .child(self.caixa_arquivo(usize::MAX, visiveis, todos, false, cx)),
            )
            .child(div().w(px(48.)).flex_shrink_0())
            .children(
                [
                    (Coluna::Nome, "Nome"),
                    (Coluna::Ativo, "Ativo"),
                    (Coluna::Versao, "Versão"),
                ]
                .into_iter()
                .map(|(coluna, rotulo)| {
                    let ativa = ordem.coluna == coluna;
                    div()
                        .id(rotulo)
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_xs()
                        .when(coluna == Coluna::Nome, |c| c.flex_1())
                        .when(coluna != Coluna::Nome, |c| c.w(px(56.)).flex_shrink_0())
                        .py_1()
                        .when(coluna == Coluna::Ativo, |c| c.justify_end())
                        .when(coluna == Coluna::Versao, |c| c.justify_center())
                        .text_color(if ativa {
                            self.acento().claro()
                        } else {
                            rgba(0xffffff80)
                        })
                        .cursor_pointer()
                        .focusable()
                        .tab_stop(true)
                        .child(rotulo)
                        .when(ativa, |c| match ordem.sentido {
                            Sentido::Crescente => c.child("↑"),
                            Sentido::Decrescente => c.child("↓"),
                            Sentido::Atualizacoes => c.child(icone("recarregar", 11.)),
                        })
                        .on_click(cx.listener(move |tela, _, _, cx| {
                            if let Some(detalhe) = &mut tela.detalhe {
                                detalhe.ordem.alternar(coluna);
                                cx.notify();
                            }
                        }))
                }),
            )
            .child(div().w(px(32.)).flex_shrink_0())
    }

    fn linha_conteudo_instalado(
        &self,
        tipo: &'static str,
        indice: usize,
        linha: &Linha<'_>,
        marcado: bool,
        progresso: Option<&AtualizacaoEmCurso>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let item = linha.item;
        let arquivo = item.file_name.clone();
        let automatico = marcado
            && !self
                .detalhe
                .as_ref()
                .and_then(|d| d.selecao.as_ref())
                .is_some_and(|m| m.contains(&arquivo));
        let excluir = arquivo.clone();
        let nome = item.name.clone();
        let item_menu = item.clone();
        let imagem = self
            .detalhe
            .as_ref()
            .and_then(|d| d.cargas.get(&super::Aba::Conteudo(tipo)))
            .and_then(|c| c.dados.as_ref())
            .and_then(|dados| match dados {
                Ok(super::Dados::Conteudo(_, _, icones)) => icones.get(&arquivo).cloned(),
                _ => None,
            });
        let versao = if linha.versao.is_empty() {
            "-"
        } else {
            linha.versao
        };
        let versao_id = item
            .identificacao
            .as_ref()
            .and_then(|i| i.version_id.clone());
        let subtitulo = format!(
            "{} · {}",
            if linha.versao.is_empty() {
                "Versão desconhecida"
            } else {
                linha.versao
            },
            arquivo
        );
        let projeto = super::versoes::projeto_item(tipo, item);
        let atualizar = linha.atualizacao(tipo);
        let habilitado = self.operacao.is_none();
        let ativo = item.enabled;
        let tela = cx.entity().downgrade();
        let pagina = self.pagina.clone();
        let progresso = progresso.filter(|p| p.tipo == tipo && p.arquivo == item.file_name);
        div()
            .id(("linha-conteudo", indice))
            .h_full()
            .group("conteudo-instalado")
            .flex()
            .items_center()
            .gap_4()
            .px_6()
            .py_3()
            .border_b_1()
            .border_color(rgba(0xffffff0d))
            .hover(|linha| linha.bg(rgba(0xffffff05)))
            .child(
                div()
                    .w(px(32.))
                    .flex()
                    .justify_center()
                    .child(self.caixa_arquivo(
                        indice,
                        Rc::from([arquivo.clone()]),
                        marcado,
                        automatico,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .id(("icone-instalado", indice))
                            .size(px(48.))
                            .rounded(px(8.))
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgba(0xffffff1a))
                            .flex_shrink_0()
                            .bg(rgba(0xffffff0d))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgba(0xffffff4d))
                            .child(match imagem {
                                Some(imagem) => img(imagem)
                                    .size_full()
                                    .object_fit(ObjectFit::Cover)
                                    .into_any_element(),
                                None => icone("pacote", 18.).into_any_element(),
                            })
                            .when(projeto.is_none(), |d| {
                                d.tooltip(|_, app| {
                                    app.new(|_| Dica("Conteúdo externo sem página identificada"))
                                        .into()
                                })
                            })
                            .when_some(projeto.clone(), |d, projeto| {
                                let cor = self.acento().fundo(128);
                                let versao_id = versao_id.clone();
                                d.cursor_pointer()
                                    .focusable()
                                    .tab_stop(true)
                                    .hover(move |d| d.border_color(cor))
                                    .on_click(cx.listener(move |t, _, _, cx| {
                                        t.abrir_projeto_com_versao(
                                            projeto.clone(),
                                            versao_id.clone(),
                                            cx,
                                        )
                                    }))
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.nome_conteudo_com_projeto(tipo, indice, item, cx))
                            .child(
                                div()
                                    .truncate()
                                    .text_xs()
                                    .text_color(rgba(0xffffff66))
                                    .child(format!("por {}", item.author)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .mt_0p5()
                                    .text_size(px(10.))
                                    .line_height(px(15.))
                                    .text_color(rgba(0xffffff4d))
                                    .children(self.atalho_changelog(tipo, indice, item, versao, cx))
                                    .when(projeto.is_none(), |legenda| {
                                        legenda.child(
                                            div()
                                                .text_color(rgba(0xffffff8c))
                                                .child(versao.to_owned()),
                                        )
                                    })
                                    .child("•")
                                    .child(div().truncate().child(item.file_name.clone())),
                            )
                            .children(linha.sugestao.map(|sugestao| {
                                div()
                                    .mt_0p5()
                                    .text_size(px(10.))
                                    .line_height(px(15.))
                                    .truncate()
                                    .text_color(self.acento().claro())
                                    .child(format!("Atualização disponível ({})", sugestao.rotulo))
                            })),
                    ),
            )
            .child(
                div().w(px(56.)).flex_shrink_0().flex().justify_end().child(
                    div()
                        .id(("alternar-conteudo", indice))
                        .w(px(40.))
                        .h(px(20.))
                        .rounded_full()
                        .bg(if ativo {
                            self.acento().normal()
                        } else {
                            rgba(0xffffff33)
                        })
                        .flex()
                        .items_center()
                        .p_0p5()
                        .when(ativo, |trilho| trilho.justify_end())
                        .child(div().size(px(16.)).rounded_full().bg(rgb(0xffffff)))
                        .tooltip(move |_, app| {
                            app.new(|_| Dica(if ativo { "Desativar" } else { "Ativar" }))
                                .into()
                        })
                        .when(habilitado, |chave| {
                            chave
                                .cursor_pointer()
                                .focusable()
                                .tab_stop(true)
                                .on_click(cx.listener(move |tela, _, _, cx| {
                                    tela.editar_conteudo(tipo, arquivo.clone(), Some(!ativo), cx);
                                }))
                        })
                        .when(!habilitado, |chave| chave.opacity(0.5)),
                ),
            )
            .child(
                div()
                    .w(px(56.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .children(progresso.map(|p| {
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_xs()
                            .text_color(self.acento().claro())
                            .child(icone("carregando", 11.))
                            .child(format!("{}%", p.porcentagem))
                    }))
                    .when(progresso.is_none(), |c| {
                        c.children(self.acao_versao_conteudo(
                            tipo,
                            indice,
                            item,
                            linha.sugestao.is_some(),
                            cx,
                        ))
                    }),
            )
            .child(
                div()
                    .id(("excluir-conteudo", indice))
                    .w(px(32.))
                    .h(px(28.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .opacity(0.)
                    .group_hover("conteudo-instalado", |c| c.opacity(1.))
                    .text_color(rgba(0xffffff66))
                    .child(icone("lixeira", 13.))
                    .tooltip(|_, app| app.new(|_| Dica("Excluir")).into())
                    .when(habilitado, |c| {
                        c.cursor_pointer()
                            .focusable()
                            .tab_stop(true)
                            .hover(|c| c.text_color(rgb(0xf87171)))
                            .on_click(cx.listener(move |tela, _, janela, cx| {
                                tela.confirmar_exclusao_conteudo(
                                    tipo,
                                    excluir.clone(),
                                    nome.clone(),
                                    janela,
                                    cx,
                                );
                            }))
                    }),
            )
            .context_menu(move |menu, _, _| {
                let selecionar = tela.clone();
                let arquivo = item_menu.file_name.clone();
                let abrir = tela.clone();
                let detalhes = projeto.clone();
                let trocar = tela.clone();
                let para_troca = item_menu.clone();
                let projeto = projeto.clone();
                let alternar = tela.clone();
                let remover = tela.clone();
                let nome_remover = item_menu.name.clone();
                let arquivo_remover = arquivo.clone();
                let arquivo_alternar = arquivo.clone();
                let pagina_alternar = pagina.clone();
                let pagina_remover = pagina.clone();
                let versao_id = versao_id.clone();
                let menu = menu
                    .item(PopupMenuItem::label(item_menu.name.clone()))
                    .item(PopupMenuItem::label(subtitulo.clone()))
                    .item(
                        item_menu_acao("pacote", "Ver detalhes do projeto")
                            .disabled(detalhes.is_none())
                            .on_click(move |_, _, cx| {
                                if let Some(projeto) = detalhes.clone() {
                                    let _ = abrir.update(cx, |tela, cx| {
                                        tela.abrir_projeto_com_versao(
                                            projeto,
                                            versao_id.clone(),
                                            cx,
                                        )
                                    });
                                }
                            }),
                    )
                    .item(
                        item_menu_acao("recarregar", "Trocar versão")
                            .disabled(!habilitado || projeto.is_none())
                            .on_click(move |_, janela, cx| {
                                if let Some(projeto) = projeto.clone() {
                                    let _ = trocar.update(cx, |tela, cx| {
                                        tela.abrir_troca_conteudo(
                                            projeto,
                                            para_troca.clone(),
                                            false,
                                            janela,
                                            cx,
                                        );
                                    });
                                }
                            }),
                    );
                let menu = if let Some(atualizar) = atualizar.clone() {
                    let tela = tela.clone();
                    let pagina = pagina.clone();
                    menu.item(
                        item_menu_acao("download", "Atualizar para a mais recente")
                            .disabled(!habilitado)
                            .on_click(move |_, _, cx| {
                                let _ = tela.update(cx, |tela, cx| {
                                    if tela.pagina == pagina {
                                        tela.atualizar_conteudos(
                                            tipo,
                                            vec![atualizar.clone()],
                                            false,
                                            cx,
                                        );
                                    }
                                });
                            }),
                    )
                } else {
                    menu
                };
                menu.item(
                    item_menu_acao("maisVertical", if ativo { "Desativar" } else { "Ativar" })
                        .disabled(!habilitado)
                        .on_click(move |_, _, cx| {
                            let _ = alternar.update(cx, |t, cx| {
                                if t.pagina == pagina_alternar {
                                    t.editar_conteudo(
                                        tipo,
                                        arquivo_alternar.clone(),
                                        Some(!ativo),
                                        cx,
                                    )
                                }
                            });
                        }),
                )
                .item(
                    item_menu_acao(
                        "mais",
                        if automatico {
                            "Selecionado por dependência"
                        } else if marcado {
                            "Remover da seleção"
                        } else {
                            "Selecionar"
                        },
                    )
                    .disabled(automatico)
                    .on_click(move |_, _, cx| {
                        let _ = selecionar.update(cx, |t, cx| {
                            t.marcar_arquivos(std::slice::from_ref(&arquivo), !marcado, cx)
                        });
                    }),
                )
                .separator()
                .item(
                    item_menu_acao("lixeira", "Remover conteúdo")
                        .disabled(!habilitado)
                        .on_click(move |_, janela, cx| {
                            let _ = remover.update(cx, |t, cx| {
                                if t.pagina == pagina_remover {
                                    t.confirmar_exclusao_conteudo(
                                        tipo,
                                        arquivo_remover.clone(),
                                        nome_remover.clone(),
                                        janela,
                                        cx,
                                    )
                                }
                            });
                        }),
                )
            })
    }

    fn atualizar_conteudos(
        &mut self,
        tipo: &'static str,
        planos: Vec<Plano>,
        lote: bool,
        cx: &mut Context<Self>,
    ) {
        let (Some(estado), Pagina::Instancia(id)) = (self.estado.clone(), self.pagina.clone())
        else {
            return;
        };
        let Some(primeiro) = planos.first() else {
            return;
        };
        let Some(detalhe) = &mut self.detalhe else {
            return;
        };
        if self.operacao.is_some() || detalhe.aba != super::Aba::Conteudo(tipo) {
            return;
        }
        detalhe.progresso_atualizacao = Some(AtualizacaoEmCurso {
            tipo,
            arquivo: primeiro.arquivo.clone(),
            porcentagem: 0,
            lote,
        });
        self.operacao = Some("atualizar-conteudo".into());
        let (enviar, mut avancos) = tokio::sync::mpsc::unbounded_channel();
        let alvo = id.clone();
        let tarefa = self.runtime.spawn(async move {
            let mut erros = Vec::new();
            for plano in planos {
                let arquivo = plano.arquivo.clone();
                let _ = enviar.send((arquivo.clone(), 0));
                let (canal, mut progresso) =
                    tokio::sync::mpsc::unbounded_channel::<ProgressoOperacao>();
                let atualizar = mods_conteudo::trocar_versao_conteudo(
                    &estado,
                    alvo.clone(),
                    plano.arquivo,
                    plano.projeto,
                    plano.versao_id,
                    plano.versao_anterior,
                    Some(canal),
                );
                let relatar = async {
                    while let Some(atual) = progresso.recv().await {
                        let _ = enviar.send((arquivo.clone(), atual.porcentagem));
                    }
                };
                let (resultado, ()) = tokio::join!(atualizar, relatar);
                if let Err(erro) = resultado {
                    erros.push(format!("{arquivo}: {erro}"));
                }
            }
            erros
        });
        cx.spawn(async move |tela, cx| {
            while let Some((arquivo, porcentagem)) = avancos.recv().await {
                let _ = tela.update(cx, |tela, cx| {
                    if let Some(detalhe) = tela
                        .detalhe
                        .as_mut()
                        .filter(|_| tela.pagina == Pagina::Instancia(id.clone()))
                    {
                        detalhe.progresso_atualizacao = Some(AtualizacaoEmCurso {
                            tipo,
                            arquivo,
                            porcentagem,
                            lote,
                        });
                        cx.notify();
                    }
                });
            }
            let resultado = tarefa.await.unwrap_or_else(|erro| vec![erro.to_string()]);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                if !resultado.is_empty() {
                    tela.mostrar_erro(resultado.join("\n"), cx);
                }
                if let Some(detalhe) = tela
                    .detalhe
                    .as_mut()
                    .filter(|_| tela.pagina == Pagina::Instancia(id.clone()))
                {
                    detalhe.progresso_atualizacao = None;
                    tela.invalidar_categoria_conteudo(&id, tipo, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

// As três linhas de texto, borda e espaçamento ocupam 84 px. A sugestão
// de atualização acrescenta uma linha de 15 px e 2 px de margem.
fn altura_linha(atualizacao: bool) -> gpui::Pixels {
    px(if atualizacao { 101. } else { 84. })
}

fn faixa_visivel(
    limites: &[gpui::Pixels],
    topo: gpui::Pixels,
    altura: gpui::Pixels,
) -> (std::ops::Range<usize>, gpui::Pixels, gpui::Pixels) {
    // Antes da primeira medição, reserve uma tela e atualize com o indicador.
    let altura = if altura > px(0.) { altura } else { px(1080.) };
    let margem = px(252.);
    let Some(&total) = limites.last() else {
        return (0..0, px(0.), px(0.));
    };
    let topo = topo.clamp(px(0.), (total - altura).max(px(0.)));
    let inicio = limites
        .partition_point(|&y| y < topo - margem)
        .saturating_sub(1);
    let fim = limites
        .partition_point(|&y| y <= topo + altura + margem)
        .min(limites.len().saturating_sub(1));
    (inicio..fim, limites[inicio], total - limites[fim])
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn janela_preserva_altura_e_recupera_filtro_no_fim_da_lista() {
        let alturas: Vec<_> = (0..201).map(|i| altura_linha(i % 3 == 0)).collect();
        let mut limites = vec![px(0.)];
        for h in &alturas {
            limites.push(*limites.last().unwrap() + *h);
        }
        let (faixa, antes, depois) = faixa_visivel(&limites, px(9000.), px(385.));
        assert!(faixa.len() < 15);
        assert_eq!(
            antes,
            alturas[..faixa.start].iter().fold(px(0.), |s, h| s + *h)
        );
        assert_eq!(
            depois,
            alturas[faixa.end..].iter().fold(px(0.), |s, h| s + *h)
        );
        assert_eq!(
            faixa_visivel(&limites[..4], px(9000.), px(385.)),
            (0..3, px(0.), px(0.))
        );
    }

    #[test]
    fn filtro_com_rolagem_antiga_mantem_janela_limitada() {
        let limites: Vec<_> = (0..=10000).map(|i| px(i as f32 * 84.)).collect();
        let (faixa, antes, depois) = faixa_visivel(&limites, px(2_000_000.), px(420.));
        assert_eq!(faixa.end, 10000);
        assert!(faixa.len() <= 10);
        assert_eq!(antes, limites[faixa.start]);
        assert_eq!(depois, px(0.));
        assert_eq!(
            faixa_visivel(&[px(0.)], px(80.), px(0.)),
            (0..0, px(0.), px(0.))
        );
    }

    #[test]
    fn ordena_numeros_sem_conversao_e_alterna_a_prioridade_de_atualizacao() {
        assert_eq!(natural("1.2", "1.10"), Ordering::Less);
        assert_eq!(
            natural("v9999999999999999999999", "v10000000000000000000000"),
            Ordering::Less
        );
        let mut ordem = Ordenacao::default();
        ordem.alternar(Coluna::Versao);
        assert!(ordem.sentido == Sentido::Crescente);
        ordem.alternar(Coluna::Versao);
        assert!(ordem.sentido == Sentido::Decrescente);
        ordem.alternar(Coluna::Versao);
        assert!(ordem.sentido == Sentido::Atualizacoes);
        ordem.alternar(Coluna::Versao);
        assert!(ordem.sentido == Sentido::Crescente);
    }
}
