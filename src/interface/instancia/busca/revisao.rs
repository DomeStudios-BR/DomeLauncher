use super::*;
use crate::aplicacao::mods_conteudo::ItemPlanoInstalacaoConteudo as Item;
use crate::interface::{
    componentes::{base_acao, icone, painel},
    rolagem::suave,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, relative, rgb, rgba, Div, FontWeight, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage,
};

#[derive(Default)]
pub(super) struct Revisao {
    pub(super) consulta: Uuid,
    pub(super) plano: Arc<PlanoInstalacaoConteudo>,
    pub(super) erro: Option<String>,
    pub(super) falhas: Vec<(String, String)>,
    abertos: HashSet<String>,
    icones: HashMap<String, Arc<Image>>,
}

impl Revisao {
    pub(super) fn nova(consulta: Uuid) -> Self {
        Self {
            consulta,
            ..Default::default()
        }
    }
}

pub(super) struct Progresso {
    nome: String,
    atual: usize,
    total: usize,
    pub(super) percentual: usize,
}
impl Progresso {
    pub(super) fn novo(nome: &str, indice: usize, total: usize, percentual: u8) -> Self {
        let parcial = usize::from(percentual.min(100));
        Self {
            nome: nome.into(),
            atual: indice + usize::from(parcial == 100),
            total,
            percentual: (indice * 100 + parcial) * 95 / (100 * total),
        }
    }
}

struct Linha<'a> {
    item: &'a Item,
    numero: String,
    nivel: usize,
}

fn organizar<'a>(itens: &[&'a Item], mods: bool) -> Vec<Linha<'a>> {
    let mut filhos: HashMap<String, Vec<&Item>> = HashMap::new();
    if mods {
        for &item in itens {
            for nome in &item.requerido_por {
                let lista = filhos.entry(nome.trim().to_lowercase()).or_default();
                if !lista.iter().any(|i| i.chave == item.chave) {
                    lista.push(item);
                }
            }
        }
    }
    let mut linhas = Vec::new();
    let mut usados = HashSet::new();
    let mut numero = 0;
    for &raiz in itens.iter().filter(|i| !mods || i.selecionado) {
        numero += 1;
        let mut pilha = vec![(raiz, numero.to_string(), Vec::new())];
        while let Some((item, rotulo, mut caminho)) = pilha.pop() {
            usados.insert(&item.chave);
            linhas.push(Linha {
                item,
                numero: rotulo.clone(),
                nivel: caminho.len(),
            });
            caminho.push(&item.chave);
            if let Some(lista) = filhos.get(&item.nome.trim().to_lowercase()) {
                let mut indice = 0;
                let inicio = pilha.len();
                for &filho in lista {
                    if !caminho.contains(&&filho.chave) {
                        indice += 1;
                        pilha.push((filho, format!("{rotulo}.{indice}"), caminho.clone()));
                    }
                }
                pilha[inicio..].reverse();
            }
        }
    }
    for &item in itens.iter().filter(|i| !usados.contains(&i.chave)) {
        numero += 1;
        linhas.push(Linha {
            item,
            numero: numero.to_string(),
            nivel: 0,
        });
    }
    linhas
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

impl Launcher {
    pub(super) fn carregar_icones_revisao(&self, id: &str, consulta: Uuid, cx: &mut Context<Self>) {
        let Some(r) = self
            .buscas_instancias
            .get(id)
            .and_then(|b| b.revisao.as_ref())
        else {
            return;
        };
        let urls: HashSet<_> = r
            .plano
            .itens
            .iter()
            .filter_map(|i| i.icone_url.clone())
            .collect();
        let runtime = self.runtime.clone();
        let id = id.to_owned();
        cx.spawn(async move |tela, cx| {
            let mut fila = futures::stream::iter(urls)
                .map(|url| {
                    runtime.spawn(async move {
                        let imagem = assets::baixar_miniatura(&url, 192).await;
                        (url, imagem)
                    })
                })
                .buffer_unordered(4);
            while let Some(res) = fila.next().await {
                let Ok((url, Some(imagem))) = res else {
                    continue;
                };
                if tela
                    .update(cx, |t, cx| {
                        let r = t
                            .buscas_instancias
                            .get_mut(&id)?
                            .revisao
                            .as_mut()
                            .filter(|r| r.consulta == consulta)?;
                        r.icones.insert(url, imagem);
                        cx.notify();
                        Some(())
                    })
                    .ok()
                    .flatten()
                    .is_none()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub(in crate::interface) fn fechar_revisao_busca(&mut self, cx: &mut Context<Self>) -> bool {
        let Pagina::BuscaInstancia(id) = &self.pagina else {
            return false;
        };
        let Some(b) = self.buscas_instancias.get_mut(id) else {
            return false;
        };
        if b.revisao.is_some() {
            if !b.instalando {
                b.revisao = None;
                b.planejando = false;
                cx.notify();
            }
            return true;
        }
        if std::mem::take(&mut b.categorias_abertas) {
            cx.notify();
            return true;
        }
        false
    }

    pub(in crate::interface) fn fila_busca_instancia(&self, cx: &mut Context<Self>) -> Option<Div> {
        let Pagina::BuscaInstancia(id) = &self.pagina else {
            return None;
        };
        let busca = self.buscas_instancias.get(id)?;
        let total = busca.selecao.len();
        if total == 0 {
            return None;
        }
        let limpar = id.clone();
        let revisar = id.clone();
        let ativo = !busca.planejando && !busca.instalando;
        let cor = self.acento();
        Some(
            painel()
                .absolute()
                .bottom(px(124.))
                .left(px(40.))
                .right(px(40.))
                .occlude()
                .px_4()
                .py_3()
                .rounded_xl()
                .shadow_xl()
                .bg(rgba(0x17191af2))
                .border_color(cor.fundo(51))
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .size(px(32.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_lg()
                        .bg(cor.fundo(31))
                        .text_color(cor.claro())
                        .child(icone("checagem", 15.)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .child(format!("{total} conteúdo{} na fila", plural(total))),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(rgba(0xffffff59))
                                .child("Dependências serão incluídas durante a revisão."),
                        ),
                )
                .child(
                    div()
                        .id("limpar-selecao-busca")
                        .px_2()
                        .py_1p5()
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgba(0xffffff59))
                        .child("Limpar")
                        .when(ativo, |d| {
                            d.cursor_pointer()
                                .hover(|d| d.text_color(rgb(0xffffff)))
                                .on_click(cx.listener(move |t, _, _, cx| {
                                    if let Some(b) = t.buscas_instancias.get_mut(&limpar) {
                                        b.selecao.clear();
                                        cx.notify();
                                    }
                                }))
                        }),
                )
                .child(
                    base_acao("revisar-conteudo", "Revisar e confirmar", None)
                        .rounded_lg()
                        .bg(cor.claro())
                        .text_color(rgb(0))
                        .child(icone("chevronDireita", 12.))
                        .when(ativo, |d| {
                            d.hover(move |d| d.bg(cor.texto())).on_click(cx.listener(
                                move |t, _, _, cx| t.revisar_selecao_online(&revisar, None, cx),
                            ))
                        })
                        .when(!ativo, |d| d.opacity(0.5)),
                ),
        )
    }

    pub(in crate::interface) fn modal_revisao_busca(
        &self,
        tamanho: gpui::Size<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let Pagina::BuscaInstancia(id) = &self.pagina else {
            return None;
        };
        let b = self.buscas_instancias.get(id)?;
        let r = b.revisao.as_ref()?;
        let cor = self.acento();
        let itens = &r.plano.itens;
        let n = itens.iter().filter(|i| i.selecionado).count();
        let deps = itens.len() - n;
        let mut resumo = format!("{n} selecionado{}", plural(n));
        if deps > 0 {
            resumo.push_str(&format!(" + {deps} dependência{}", plural(deps)));
        }
        let cabecalho = div()
            .flex_shrink_0()
            .flex()
            .items_start()
            .justify_between()
            .border_b_1()
            .border_color(rgba(0xffffff14))
            .px_5()
            .py_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(cor.claro())
                            .child("FILA DE INSTALAÇÃO"),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .child("Revise e confirme"),
                    )
                    .child(div().text_xs().text_color(rgba(0xffffff73)).child(resumo)),
            )
            .child(
                div()
                    .id("fechar-revisao")
                    .rounded_lg()
                    .p_2()
                    .text_color(rgba(0xffffff66))
                    .child(icone("fechar", 16.))
                    .when(!b.instalando, |d| {
                        d.cursor_pointer()
                            .hover(|d| d.bg(rgba(0xffffff14)))
                            .on_click(cx.listener(|t, _, _, cx| {
                                t.fechar_revisao_busca(cx);
                            }))
                    })
                    .when(b.instalando, |d| d.opacity(0.3)),
            );
        let mut corpo = div().min_h_0().p_3();
        if b.planejando {
            corpo = corpo.child(
                div()
                    .min_h(px(256.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .text_color(cor.claro())
                    .child(icone("carregando", 28.))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgba(0xffffff73))
                            .child("Conferindo versões e dependências..."),
                    ),
            );
        } else if let Some(erro) = &r.erro {
            corpo = corpo.child(
                div()
                    .min_h(px(192.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .text_color(rgb(0xfecaca))
                    .bg(rgba(0xf871710d))
                    .rounded_xl()
                    .child(icone("alerta", 28.))
                    .child("Não foi possível preparar a instalação")
                    .child(div().text_xs().child(erro.clone())),
            );
        } else {
            for (nome, motivo) in r
                .plano
                .falhas
                .iter()
                .map(|f| (&f.nome, &f.motivo))
                .chain(r.falhas.iter().map(|(n, m)| (n, m)))
            {
                let motivo = motivo
                    .strip_prefix(&format!("{nome}:"))
                    .unwrap_or(motivo)
                    .trim_start();
                corpo = corpo.child(
                    div()
                        .mb_2()
                        .rounded_xl()
                        .p_3()
                        .border_1()
                        .border_color(rgba(0xfbbf2433))
                        .bg(rgba(0xfbbf240d))
                        .text_color(rgb(0xfde68a))
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .items_center()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .child(icone("alerta", 15.))
                                .child(nome.clone()),
                        )
                        .child(div().mt_1().text_xs().child(motivo.to_owned())),
                );
            }
            for (tipo, titulo) in [
                ("mod", "MODS"),
                ("resourcepack", "RESOURCE PACKS"),
                ("shader", "SHADERS"),
            ] {
                let grupo: Vec<_> = itens.iter().filter(|i| i.tipo_projeto == tipo).collect();
                let total = grupo.len();
                if total == 0 {
                    continue;
                }
                let s = plural(total);
                corpo = corpo
                    .child(
                        div()
                            .px_1()
                            .mt_2()
                            .mb_1p5()
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .flex()
                            .justify_between()
                            .text_color(rgba(0xffffff73))
                            .child(titulo)
                            .child(
                                div()
                                    .text_color(rgba(0xffffff40))
                                    .child(format!("{total} arquivo{s} único{s}")),
                            ),
                    )
                    .children(
                        organizar(&grupo, tipo == "mod")
                            .into_iter()
                            .map(|linha| self.linha_revisao(id, r, linha, cx)),
                    );
            }
        }
        let pode = !b.planejando
            && !b.instalando
            && r.erro.is_none()
            && !itens.is_empty()
            && self.operacao.is_none();
        let destino = id.clone();
        let plano = r.plano.clone();
        let rodape=div().flex_shrink_0().px_5().py_4().bg(rgb(0x0e0e10)).border_t_1().border_color(rgba(0xffffff14))
            .when_some(b.progresso.as_ref(),|d,p|d.child(div().flex().justify_between().text_size(px(11.)).text_color(rgba(0xffffff73))
                .child(div().truncate().child(format!("Baixando {}",p.nome))).child(format!("{}% · {}/{}",p.percentual,p.atual,p.total)))
                .child(div().mt_1p5().mb_3().h(px(6.)).rounded_full().bg(rgba(0xffffff14)).child(div().h_full().w(relative(p.percentual as f32/100.)).bg(cor.claro()))))
            .child(div().flex().gap_2().items_center().justify_end()
                .when(tamanho.width>=px(640.),|d|d.child(div().flex_1().text_size(px(11.)).text_color(rgba(0xffffff4d)).child("Dependências compartilhadas aparecem em cada mod, mas são baixadas uma única vez.")))
                .child(base_acao("voltar-revisao","Voltar",None).rounded_lg().px_4().bg(rgb(0x0e0e10))
                    .when(!b.instalando,|d|d.hover(|d|d.bg(rgba(0xffffff0d))).on_click(cx.listener(|t,_,_,cx|{t.fechar_revisao_busca(cx);})))
                    .when(b.instalando,|d|d.opacity(0.3)))
                .child(base_acao("confirmar-revisao",if b.instalando{"Instalando..."}else{"Baixar"},if b.instalando{"carregando"}else{"download"})
                    .rounded_lg().px_4().bg(cor.claro()).text_color(rgb(0))
                    .when(pode,|d|d.hover(move|d|d.bg(cor.texto())).on_click(cx.listener(move|t,_,_,cx|t.instalar_selecao_online(&destino,plano.clone(),cx))))
                    .when(!pode,|d|d.opacity(0.35).cursor_not_allowed())));
        Some(
            div()
                .id("revisao-busca-instancia")
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x000000bf))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    painel()
                        .w((tamanho.width - px(40.)).min(px(768.)))
                        .max_h(tamanho.height * 0.86)
                        .overflow_hidden()
                        .rounded(px(16.))
                        .shadow_xl()
                        .bg(rgb(0x121214))
                        .flex()
                        .flex_col()
                        .child(cabecalho)
                        .child(suave("lista-revisao-instancia", corpo))
                        .child(rodape),
                ),
        )
    }
    fn linha_revisao(
        &self,
        id: &str,
        r: &Revisao,
        linha: Linha<'_>,
        cx: &mut Context<Self>,
    ) -> Div {
        let item = linha.item;
        let chave = format!("{}:{}", linha.numero, item.chave);
        let aberto = r.abertos.contains(&chave);
        let dependencia = linha.nivel > 0 || !item.selecionado;
        let cor = self.acento();
        let destino = id.to_owned();
        let imagem = item.icone_url.as_ref().and_then(|url| r.icones.get(url));
        div()
            .ml(px(linha.nivel.min(3) as f32 * 20.))
            .mb_1p5()
            .rounded_xl()
            .overflow_hidden()
            .border_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgba(0xffffff09))
            .when(dependencia, |d| {
                d.border_color(cor.fundo(26))
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(2.))
                            .bg(cor.fundo(115)),
                    )
                    .bg(cor.fundo(9))
            })
            .child(
                div()
                    .id(SharedString::from(chave.clone()))
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgba(0xffffff06)))
                    .child(
                        div()
                            .w(px(45.))
                            .rounded_sm()
                            .border_1()
                            .border_color(cor.fundo(76))
                            .bg(cor.fundo(26))
                            .text_color(cor.claro())
                            .text_center()
                            .text_size(px(10.))
                            .py_1()
                            .child(linha.numero),
                    )
                    .child(
                        div()
                            .size(px(36.))
                            .rounded_lg()
                            .overflow_hidden()
                            .bg(rgba(0x00000040))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgba(0xffffff59))
                            .child(match imagem {
                                Some(i) => img(i.clone())
                                    .size_full()
                                    .object_fit(ObjectFit::Cover)
                                    .into_any_element(),
                                None => icone("pacote", 16.).into_any_element(),
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .child(item.nome.clone()),
                                    )
                                    .when(dependencia, |d| {
                                        d.child(
                                            div()
                                                .rounded_sm()
                                                .bg(cor.fundo(31))
                                                .text_color(cor.claro())
                                                .text_size(px(9.))
                                                .px_1p5()
                                                .py_0p5()
                                                .child("DEPENDÊNCIA"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .mt_0p5()
                                    .text_size(px(11.))
                                    .text_color(rgba(0xffffff59))
                                    .child(item.nome_arquivo.clone()),
                            ),
                    )
                    .child(div().text_color(rgba(0xffffff4d)).child(icone(
                        if aberto {
                            "chevronCima"
                        } else {
                            "chevronBaixo"
                        },
                        15.,
                    )))
                    .on_click(cx.listener(move |t, _, _, cx| {
                        if let Some(r) = t
                            .buscas_instancias
                            .get_mut(&destino)
                            .and_then(|b| b.revisao.as_mut())
                        {
                            if !r.abertos.remove(&chave) {
                                r.abertos.insert(chave.clone());
                            }
                            cx.notify();
                        }
                    })),
            )
            .when(aberto, |d| {
                let fonte = match item.plataforma {
                    ModPlatform::Modrinth => "Modrinth",
                    ModPlatform::CurseForge => "CurseForge",
                    ModPlatform::Ftb => "FTB",
                };
                let tipo = match item.tipo_projeto.as_str() {
                    "resourcepack" => "Resource pack",
                    "shader" => "Shader",
                    _ => "Mod",
                };
                let versao = match item.tipo_versao.as_str() {
                    "release" => "Estável",
                    "alpha" => "Alpha",
                    "beta" => "Beta",
                    v => v,
                };
                let campo = |nome: &'static str, valor: String| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(9.))
                                .text_color(rgba(0xffffff40))
                                .child(nome),
                        )
                        .child(div().text_xs().text_color(rgba(0xffffffa6)).child(valor))
                };
                d.child(
                    div()
                        .px_4()
                        .py_3()
                        .border_t_1()
                        .border_color(rgba(0xffffff0f))
                        .bg(rgba(0x0000001a))
                        .child(
                            div()
                                .flex()
                                .gap_6()
                                .child(campo("ARQUIVO", item.nome_arquivo.clone()))
                                .child(campo("PROVEDOR", fonte.into())),
                        )
                        .child(
                            div()
                                .mt_2()
                                .flex()
                                .gap_6()
                                .child(campo("VERSÃO", item.versao.clone()))
                                .child(campo("TIPO", format!("{tipo} · {versao}"))),
                        )
                        .when(!item.requerido_por.is_empty(), |d| {
                            d.child(campo("REQUERIDO POR", item.requerido_por.join(", ")).mt_2())
                        }),
                )
            })
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn item(nome: &str, pais: &[&str], selecionado: bool) -> Item {
        Item {
            nome: nome.into(),
            chave: nome.into(),
            requerido_por: pais.iter().map(|s| s.to_string()).collect(),
            selecionado,
            plataforma: ModPlatform::Modrinth,
            tipo_projeto: "mod".into(),
            project_id: nome.into(),
            icone_url: None,
            nome_arquivo: String::new(),
            download_url: String::new(),
            versao: String::new(),
            tipo_versao: String::new(),
            selecoes: vec![],
        }
    }

    #[test]
    fn repete_dependencia_compartilhada_sem_ciclos_e_preserva_orfas() {
        let plano = [
            item("base", &["A", " b ", "a", "filha"], false),
            item("filha", &["base"], false),
            item("a", &[], true),
            item("b", &[], true),
            item("outra", &[], false),
        ];
        let itens = plano.iter().collect::<Vec<_>>();
        let linhas = organizar(&itens, true);
        assert_eq!(
            linhas
                .iter()
                .map(|l| (l.numero.as_str(), l.item.nome.as_str()))
                .collect::<Vec<_>>(),
            [
                ("1", "a"),
                ("1.1", "base"),
                ("1.1.1", "filha"),
                ("2", "b"),
                ("2.1", "base"),
                ("2.1.1", "filha"),
                ("3", "outra")
            ]
        );
        assert_eq!(organizar(&itens, false).len(), 5);
    }
    #[test]
    fn progresso_agrega_arquivos_e_reserva_finalizacao() {
        assert_eq!(Progresso::novo("a", 0, 2, 50).percentual, 23);
        assert_eq!(Progresso::novo("b", 1, 2, 100).percentual, 95);
    }
}
