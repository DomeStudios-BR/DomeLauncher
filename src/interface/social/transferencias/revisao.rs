use std::collections::{BTreeMap, HashSet};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgb, rgba, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
};

use crate::comandos::social_launcher::pacotes_sociais::{
    ArquivoSocial, PreviaSocial, LIMITE_PACOTE,
};

use super::super::super::{
    componentes::{acao, icone, painel},
    rolagem,
    social::compartilhamentos::Preparacao,
};
use super::Launcher;

pub(super) struct Revisao {
    pub(super) id: String,
    previa: PreviaSocial,
    arvore: BTreeMap<String, Item>,
    marcados: Vec<bool>,
    abertos: HashSet<String>,
    publicacao: Option<Preparacao>,
    anteriores: Option<Vec<ArquivoSocial>>,
    detalhes: bool,
}

#[derive(Default)]
struct Item {
    arquivos: Vec<usize>,
    filhos: BTreeMap<String, Item>,
}

impl Revisao {
    pub(super) fn nova(id: String, previa: PreviaSocial) -> Self {
        let mut arvore: BTreeMap<String, Item> = BTreeMap::new();
        let mut marcados = Vec::with_capacity(previa.arquivos.len());
        for (indice, arquivo) in previa.arquivos.iter().enumerate() {
            let mut itens = &mut arvore;
            for parte in arquivo.caminho.split('/') {
                let item = itens.entry(parte.into()).or_default();
                item.arquivos.push(indice);
                itens = &mut item.filhos;
            }
            let raiz = arquivo.caminho.split_once('/').map(|(raiz, _)| raiz);
            marcados.push(matches!(raiz, Some("config" | "mods" | "resourcepacks")));
        }
        Self {
            id,
            previa,
            arvore,
            marcados,
            abertos: HashSet::new(),
            publicacao: None,
            anteriores: None,
            detalhes: false,
        }
    }

    fn total(&self) -> (usize, u64) {
        self.previa
            .arquivos
            .iter()
            .zip(&self.marcados)
            .filter(|(_, marcado)| **marcado)
            .fold((0, 0u64), |(total, tamanho), (arquivo, _)| {
                (
                    total + 1,
                    tamanho.saturating_add(if arquivo.referencia.is_some() {
                        0
                    } else {
                        arquivo.tamanho_bytes
                    }),
                )
            })
    }

    fn diferencas(&self) -> Vec<(String, &'static str)> {
        let selecionados = self
            .previa
            .arquivos
            .iter()
            .zip(&self.marcados)
            .filter_map(|(arquivo, marcado)| marcado.then_some(arquivo));
        let Some(anteriores) = &self.anteriores else {
            return selecionados.map(|a| (a.caminho.clone(), "")).collect();
        };
        let anteriores: BTreeMap<_, _> = anteriores.iter().map(|a| (&a.caminho, a)).collect();
        let atuais: BTreeMap<_, _> = selecionados.map(|a| (&a.caminho, a)).collect();
        atuais
            .iter()
            .map(|(caminho, arquivo)| {
                let estado = match anteriores.get(caminho) {
                    None => "Adicionar",
                    Some(anterior)
                        if arquivo.tamanho_bytes != anterior.tamanho_bytes
                            || (!arquivo.sha256.is_empty()
                                && arquivo.sha256 != anterior.sha256) =>
                    {
                        "Alterar"
                    }
                    Some(_) => "Manter",
                };
                ((*caminho).clone(), estado)
            })
            .chain(
                anteriores
                    .keys()
                    .filter(|caminho| !atuais.contains_key(*caminho))
                    .map(|caminho| ((*caminho).clone(), "Remover")),
            )
            .collect()
    }

    fn alternar(&mut self, caminho: &str) {
        let mut partes = caminho.split('/');
        let Some(raiz) = partes.next().and_then(|nome| self.arvore.get(nome)) else {
            return;
        };
        let Some(item) = partes.try_fold(raiz, |pai, nome| pai.filhos.get(nome)) else {
            return;
        };
        let marcar = item.arquivos.iter().any(|i| !self.marcados[*i]);
        for indice in &item.arquivos {
            self.marcados[*indice] = marcar;
        }
    }

    fn listar(
        &self,
        itens: &BTreeMap<String, Item>,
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
            let marcar = caminho.clone();
            let alternar_pasta = caminho.clone();
            let pasta = !item.filhos.is_empty();
            let aberto = self.abertos.contains(&caminho);
            let selecionados = item
                .arquivos
                .iter()
                .filter(|indice| self.marcados[**indice])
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
                    .when(selecionados != 0, |linha| linha.bg(rgba(0x34d39917)))
                    .child(
                        div()
                            .id(super::super::id("abrir-pasta", &caminho))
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
                                        if let Some(revisao) =
                                            &mut tela.social_dome.transferencias.revisao
                                        {
                                            if !revisao.abertos.remove(&alternar_pasta) {
                                                revisao.abertos.insert(alternar_pasta.clone());
                                            }
                                            cx.notify();
                                        }
                                    }))
                            }),
                    )
                    .child(
                        div()
                            .id(super::super::id("incluir-conteudo", &caminho))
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
                                if let Some(revisao) = &mut tela.social_dome.transferencias.revisao
                                {
                                    revisao.alternar(&marcar);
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

impl Launcher {
    pub(in crate::interface::social) fn revisar_publicacao_social(
        &mut self,
        publicacao: Preparacao,
        previa: PreviaSocial,
        anteriores: Option<Vec<ArquivoSocial>>,
    ) {
        let mut revisao = Revisao::nova(String::new(), previa);
        if let Some(anteriores) = &anteriores {
            let caminhos: HashSet<_> = anteriores.iter().map(|a| a.caminho.as_str()).collect();
            for (arquivo, marcado) in revisao.previa.arquivos.iter().zip(&mut revisao.marcados) {
                *marcado = caminhos.contains(arquivo.caminho.as_str());
            }
        }
        revisao.publicacao = Some(publicacao);
        revisao.anteriores = anteriores;
        self.social_dome.transferencias.revisao = Some(revisao);
    }

    pub(in crate::interface) fn fechar_revisao_transferencia(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.social_dome.transferencias.revisao.take().is_some() {
            cx.notify();
            return true;
        }
        false
    }

    pub(in crate::interface) fn revisao_transferencia(
        &self,
        altura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let revisao = self.social_dome.transferencias.revisao.as_ref()?;
        let (total, bytes) = revisao.total();
        let publicando = revisao.publicacao.is_some();
        let habilitado = total > 0 && bytes <= LIMITE_PACOTE;
        Some(
            div()
                .id("modal-revisao-transferencia")
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x000000a8))
                .flex()
                .justify_center()
                .items_center()
                .child(
                    painel()
                        .w(px(576.))
                        .h((altura - px(40.)).min(px(736.)))
                        .rounded(px(12.))
                        .bg(rgb(0x17191c))
                        .p_5()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_lg().child(format!(
                            "{} {}",
                            if publicando { "Publicar" } else { "Enviar" },
                            revisao.previa.nome
                        )))
                        .child(div().text_sm().text_color(rgba(0xffffff80)).child(format!(
                            "Minecraft {} · {} · {:.1} MiB para empacotar",
                            revisao.previa.versao_minecraft,
                            revisao.previa.loader.as_deref().unwrap_or("Vanilla"),
                            bytes as f64 / (1024. * 1024.),
                        )))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgba(0xffffff90))
                                .py_2()
                                .child(
                                    div()
                                        .id("detalhes-revisao-pacote")
                                        .cursor_pointer()
                                        .focusable()
                                        .tab_stop(true)
                                        .child(format!(
                                            "{total} arquivos · {} disponíveis no Modrinth",
                                            revisao
                                                .previa
                                                .arquivos
                                                .iter()
                                                .zip(&revisao.marcados)
                                                .filter(|(arquivo, marcado)| **marcado
                                                    && arquivo.referencia.is_some())
                                                .count()
                                        ))
                                        .on_click(cx.listener(|tela, _, _, cx| {
                                            if let Some(revisao) =
                                                &mut tela.social_dome.transferencias.revisao
                                            {
                                                revisao.detalhes = !revisao.detalhes;
                                            }
                                            cx.notify();
                                        })),
                                )
                                .when(revisao.detalhes, |detalhes| {
                                    detalhes.child(rolagem::suave(
                                        "diferencas-revisao-pacote",
                                        div().max_h(px(128.)).pt_2().children(
                                            revisao.diferencas().into_iter().map(
                                                |(caminho, estado)| {
                                                    div().child(if estado.is_empty() {
                                                        caminho
                                                    } else {
                                                        format!("{estado} · {caminho}")
                                                    })
                                                },
                                            ),
                                        ),
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgba(0xffffffb3))
                                .child("Selecione arquivos e pastas para incluir no pacote:"),
                        )
                        .child(rolagem::suave(
                            "conteudo-revisao-transferencia",
                            div()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .border_1()
                                .border_color(rgba(0xffffff1a))
                                .rounded(px(8.))
                                .p_1()
                                .when(revisao.arvore.is_empty(), |lista| {
                                    lista.child(
                                        div()
                                            .p_2()
                                            .text_sm()
                                            .text_color(rgba(0xffffff66))
                                            .child("Nenhum conteúdo disponível."),
                                    )
                                })
                                .children(revisao.listar(&revisao.arvore, "", 0, cx)),
                        ))
                        .child(
                            div()
                                .mt_2()
                                .pt_4()
                                .flex()
                                .items_center()
                                .gap_3()
                                .border_t_1()
                                .border_color(rgba(0xffffff1a))
                                .child(
                                    div()
                                        .flex_1()
                                        .text_xs()
                                        .text_color(rgba(0xffffff80))
                                        .child(format!("{total} arquivos selecionados")),
                                )
                                .child(
                                    acao("voltar-revisao-transferencia", "Voltar", "setaEsquerda")
                                        .on_click(cx.listener(|tela, _, _, cx| {
                                            tela.fechar_revisao_transferencia(cx);
                                        })),
                                )
                                .child(
                                    acao(
                                        "aceitar-revisao-transferencia",
                                        if publicando {
                                            "Publicar versão"
                                        } else {
                                            "Aceitar e enviar"
                                        },
                                        "checagem",
                                    )
                                    .when(habilitado, |botao| {
                                        botao.bg(rgb(0x10b981)).text_color(rgb(0x061b11)).on_click(
                                            cx.listener(|tela, _, _, cx| {
                                                if let Some(revisao) =
                                                    tela.social_dome.transferencias.revisao.take()
                                                {
                                                    let arquivos = revisao
                                                        .previa
                                                        .arquivos
                                                        .iter()
                                                        .zip(revisao.marcados)
                                                        .filter(|(_, marcado)| *marcado)
                                                        .map(|(arquivo, _)| arquivo.caminho.clone())
                                                        .collect();
                                                    if let Some(publicacao) = revisao.publicacao {
                                                        tela.publicar_compartilhamento(
                                                            publicacao,
                                                            revisao.previa,
                                                            arquivos,
                                                            cx,
                                                        );
                                                    } else {
                                                        tela.responder_transferencia(
                                                            revisao.id,
                                                            Some(arquivos),
                                                            cx,
                                                        );
                                                    }
                                                    cx.notify();
                                                }
                                            }),
                                        )
                                    })
                                    .when(!habilitado, |botao| {
                                        botao.opacity(0.4).cursor_not_allowed()
                                    }),
                                ),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::comandos::social_launcher::pacotes_sociais::ArquivoSocial;

    #[test]
    fn seleciona_as_pastas_padrao_e_respeita_a_revisao_por_arquivo() {
        let arquivos = [
            ("config/preferido.toml", 10),
            ("config/privado.toml", 20),
            ("mods/mod.jar", 30),
            ("resourcepacks/texturas.zip", 40),
            ("saves/mundo/level.dat", 50),
            ("options.txt", 60),
        ];
        let previa = PreviaSocial {
            nome: "Instância".into(),
            versao_minecraft: "1.21.1".into(),
            loader: None,
            tamanho_bytes: 210,
            arquivos: arquivos
                .into_iter()
                .map(|(caminho, tamanho_bytes)| ArquivoSocial {
                    caminho: caminho.into(),
                    tamanho_bytes,
                    configuracao: caminho.starts_with("config/"),
                    sha256: String::new(),
                    sha512: String::new(),
                    referencia: None,
                })
                .collect(),
        };
        let mut revisao = Revisao::nova("teste".into(), previa);
        assert_eq!(revisao.marcados, [true, true, true, true, false, false]);
        assert_eq!(revisao.total(), (4, 100));

        revisao.alternar("config/privado.toml");
        assert_eq!(revisao.total(), (3, 80));
        revisao.alternar("saves/mundo");
        assert_eq!(revisao.total(), (4, 130));
        revisao.alternar("config");
        assert_eq!(revisao.total(), (5, 150));
        revisao.alternar("config");
        assert_eq!(revisao.total(), (3, 120));
    }
}
