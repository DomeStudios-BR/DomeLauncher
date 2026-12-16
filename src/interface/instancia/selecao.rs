use super::*;
use crate::interface::componentes::{icone, Dica};
use std::collections::HashSet;

pub(super) fn expandir(
    tipo: &str,
    itens: &[ConteudoInstaladoDetalhado],
    marcados: Option<&HashSet<String>>,
) -> HashSet<String> {
    let mut selecionados = marcados.cloned().unwrap_or_default();
    if tipo != "mods" || selecionados.is_empty() {
        return selecionados;
    }
    let mut dependentes: HashMap<String, Vec<&ConteudoInstaladoDetalhado>> = HashMap::new();
    let mut fila = Vec::new();
    for item in itens {
        if selecionados.contains(&item.file_name) {
            fila.push(item);
        }
        for dep in &item.dependencias {
            dependentes
                .entry(dep.to_lowercase())
                .or_default()
                .push(item);
        }
    }
    while let Some(item) = fila.pop() {
        for id in &item.identificadores {
            if let Some(lista) = dependentes.remove(&id.to_lowercase()) {
                for dependente in lista {
                    if selecionados.insert(dependente.file_name.clone()) {
                        fila.push(dependente);
                    }
                }
            }
        }
    }
    selecionados
}

impl Launcher {
    pub(super) fn marcar_arquivos(
        &mut self,
        nomes: &[String],
        marcar: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(d) = &mut self.detalhe {
            let selecao = d.selecao.get_or_insert_with(HashSet::new);
            for nome in nomes {
                if marcar {
                    selecao.insert(nome.clone());
                } else {
                    selecao.remove(nome);
                }
            }
            cx.notify();
        }
    }

    pub(super) fn caixa_arquivo(
        &self,
        indice: usize,
        nomes: std::rc::Rc<[String]>,
        marcado: bool,
        automatico: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let visivel = self.detalhe.as_ref().is_some_and(|d| d.selecao.is_some());
        div()
            .size(px(16.))
            .flex_shrink_0()
            .when(!visivel && indice != usize::MAX, |d| {
                d.opacity(0.)
                    .group_hover("conteudo-instalado", |d| d.opacity(1.))
            })
            .when(visivel || indice != usize::MAX, |d| {
                d.child(
                    div()
                        .id(("marcar-arquivo", indice))
                        .size_full()
                        .rounded(px(3.))
                        .border_1()
                        .border_color(rgba(0xffffff33))
                        .bg(rgba(0xffffff0d))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(marcado, |d| {
                            d.bg(self.acento().normal())
                                .text_color(rgb(0x000000))
                                .child(icone("checagem", 12.))
                        })
                        .when(automatico, |d| {
                            d.opacity(0.6).cursor_not_allowed().tooltip(|_, app| {
                                app.new(|_| Dica("Selecionado porque depende de outro mod marcado"))
                                    .into()
                            })
                        })
                        .when(!automatico, |d| {
                            d.cursor_pointer().on_click(cx.listener(move |t, _, _, cx| {
                                t.marcar_arquivos(&nomes, !marcado, cx)
                            }))
                        }),
                )
            })
    }

    pub(super) fn barra_categorias(&self, tipo: &'static str, cx: &mut Context<Self>) -> Div {
        let apenas_texturas = matches!(&self.pagina,Pagina::Instancia(id)|Pagina::BuscaInstancia(id) if self.instancias.iter().find(|i|&i.id==id).is_some_and(vanilla));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_6()
            .py_3()
            .border_b_1()
            .border_color(rgba(0xffffff0d))
            .children(
                [
                    ("mods", "Mods", "pacote"),
                    ("resourcepacks", "Resource Packs", "imagem"),
                    ("shaders", "Shaders", "brilho"),
                ]
                .into_iter()
                .filter(|(f, _, _)| !apenas_texturas || *f == "resourcepacks")
                .map(|(f, nome, img)| {
                    div()
                        .id(f)
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .rounded(px(8.))
                        .px_3()
                        .py_1p5()
                        .text_xs()
                        .cursor_pointer()
                        .when(f == tipo, |d| {
                            d.bg(rgba(0xffffff1a)).text_color(rgb(0xffffff))
                        })
                        .when(f != tipo, |d| {
                            d.text_color(rgba(0xffffff66))
                                .hover(|d| d.text_color(rgba(0xffffff99)))
                        })
                        .child(icone(img, 12.))
                        .child(nome)
                        .on_click(cx.listener(move |t, e: &gpui::ClickEvent, _, cx| {
                            if f != tipo {
                                if let Pagina::BuscaInstancia(id) = t.pagina.clone() {
                                    t.mudar_tipo_busca(&id, busca::tipo_projeto(f), cx);
                                } else {
                                    t.abrir_aba_instancia(Aba::Conteudo(f), cx);
                                }
                            }
                            if e.click_count() > 1 {
                                t.abrir_pasta_da_categoria(f, cx);
                            }
                        }))
                }),
            )
            .when(apenas_texturas, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(rgba(0xffffff4d))
                        .child("(Instância Vanilla - apenas resource packs)"),
                )
            })
            .child(div().flex_1())
    }

    pub(super) fn filtros_instalados(
        &self,
        tipo: &'static str,
        itens: &[ConteudoInstaladoDetalhado],
        selecionados: &HashSet<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut barra = self.barra_categorias(tipo, cx);
        if selecionados.is_empty() {
            return barra;
        }
        let alvos: Vec<_> = itens
            .iter()
            .filter(|i| selecionados.contains(&i.file_name))
            .collect();
        if !alvos.is_empty() {
            for (ativo, nome, fundo, cor) in [
                (
                    Some(true),
                    format!("Ativar ({})", alvos.len()),
                    0x10b98126,
                    0x6ee7b7,
                ),
                (Some(false), "Desativar".into(), 0xf59e0b26, 0xfcd34d),
                (None, "Excluir".into(), 0xef444426, 0xfca5a5),
            ] {
                let arquivos: Vec<_> = alvos
                    .iter()
                    .filter(|i| Some(i.enabled) != ativo)
                    .map(|i| i.file_name.clone())
                    .collect();
                barra = barra.child(
                    div()
                        .id(SharedString::from(format!("lote-{nome}")))
                        .px_2p5()
                        .py_1p5()
                        .rounded(px(8.))
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .bg(rgba(fundo))
                        .text_color(rgb(cor))
                        .child(nome)
                        .when(self.operacao.is_some(), |d| d.opacity(0.4))
                        .when(self.operacao.is_none(), |d| {
                            d.cursor_pointer()
                                .hover(|d| d.bg(rgba(fundo + 0x1a)))
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    if let Some(d) = &mut t.detalhe {
                                        d.selecao = Some(HashSet::new());
                                    }
                                    if !arquivos.is_empty() {
                                        t.editar_arquivos(tipo, arquivos.clone(), ativo, cx);
                                    }
                                    cx.notify();
                                }))
                        }),
                );
            }
        }
        barra
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn item(nome: &str, dep: &str) -> ConteudoInstaladoDetalhado {
        ConteudoInstaladoDetalhado {
            name: nome.into(),
            file_name: format!("{nome}.jar"),
            identificadores: vec![nome.into()],
            dependencias: vec![dep.into()],
            enabled: true,
            version: String::new(),
            author: String::new(),
            icon: None,
            identificacao: None,
        }
    }

    #[test]
    fn inclui_dependentes_transitivos_mesmo_em_ciclo_sem_incluir_outras_bibliotecas() {
        let mut final_mod = item("final", "meio");
        final_mod.dependencias.push("outra".into());
        let itens = [
            final_mod,
            item("meio", "BASE"),
            item("base", "final"),
            item("outra", "externa"),
        ];
        let marcados = HashSet::from(["base.jar".into()]);
        assert_eq!(
            expandir("mods", &itens, Some(&marcados)),
            HashSet::from(["base.jar".into(), "meio.jar".into(), "final.jar".into()])
        );
        assert_eq!(expandir("resourcepacks", &itens, Some(&marcados)), marcados);
        assert!(expandir("mods", &itens, None).is_empty());
    }

    #[test]
    fn remover_marcacao_manual_preserva_dependentes_de_outra_selecao() {
        let itens = [item("a", "b"), item("b", "c"), item("c", "externa")];
        let marcados = HashSet::from(["b.jar".into()]);
        assert_eq!(
            expandir("mods", &itens, Some(&marcados)),
            HashSet::from(["a.jar".into(), "b.jar".into()])
        );
    }
}
