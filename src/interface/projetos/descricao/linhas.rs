use super::documento::Documento;
use gpui::{prelude::*, *};
use std::{cell::Cell, ops::Range, rc::Rc};
type AreaCelula = Rc<Cell<Option<Bounds<Pixels>>>>;

#[derive(Clone)]
struct Linha {
    intervalo: Range<usize>,
    layout: TextLayout,
    celula: Option<AreaCelula>,
}

#[derive(Clone, Default)]
pub(super) struct Linhas(Vec<Linha>);

impl Linhas {
    pub fn montar(
        doc: &Documento,
        selecao: Range<usize>,
        mut render_anexo: impl FnMut(&super::midia::Midia) -> Div,
    ) -> (Self, Vec<Div>) {
        let destaques = gpui::combine_highlights(
            doc.estilos.clone(),
            (!selecao.is_empty()).then_some((
                selecao,
                HighlightStyle {
                    background_color: Some(rgb(0x265448).into()),
                    ..Default::default()
                },
            )),
        )
        .collect::<Vec<_>>();
        let mut linhas = Vec::new();
        let mut inicio = 0;
        let mut elementos = vec![];
        let mut anexos = doc.midias.iter().peekable();
        let mut trecho = |intervalo: Range<usize>, celula: Option<AreaCelula>| {
            let inicio = intervalo.start;
            let fim = intervalo.end;
            let conteudo = &doc.texto[intervalo.clone()];
            let primeiro = destaques.partition_point(|(r, _)| r.end <= inicio);
            let estilos = destaques[primeiro..]
                .iter()
                .take_while(|(r, _)| r.start < fim)
                .map(|(r, estilo)| {
                    (
                        r.start.saturating_sub(inicio)..r.end.min(fim) - inicio,
                        *estilo,
                    )
                });
            let texto = StyledText::new(format!("{conteudo}\u{200b}")).with_highlights(estilos);
            linhas.push(Linha {
                intervalo,
                celula,
                layout: texto.layout().clone(),
            });
            texto
        };
        let mut tabelas = doc.tabelas.iter().peekable();
        let mut ignorar_ate = 0;
        for (indice, linha) in doc.texto.split('\n').enumerate() {
            let inicio_linha = inicio;
            let fim_linha = inicio + linha.len();
            if inicio < ignorar_ate {
                inicio = fim_linha + 1;
                continue;
            }
            if let Some(tabela) = tabelas.next_if(|t| t.intervalo.start <= fim_linha) {
                let mut grade = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .border_l_1()
                    .border_t_1()
                    .border_color(rgb(0x383838));
                for (i, linha) in tabela.linhas.iter().enumerate() {
                    let mut fileira = div()
                        .flex()
                        .w_full()
                        .when(i == 0, |d| d.font_weight(FontWeight::BOLD));
                    for (coluna, celula) in linha.iter().enumerate() {
                        let limites = Rc::new(Cell::new(None));
                        let medir = limites.clone();
                        let mut area = div()
                            .relative()
                            .child(
                                canvas(move |b, _, _| medir.set(Some(b)), |_, _, _, _| {})
                                    .absolute()
                                    .inset_0(),
                            )
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .p(px(8.))
                            .border_r_1()
                            .border_b_1()
                            .border_color(rgb(0x383838));
                        area = match tabela.alinhamento.get(coluna) {
                            Some(markdown::mdast::AlignKind::Right) => area.items_end(),
                            Some(markdown::mdast::AlignKind::Center) => area.items_center(),
                            _ => area.items_start(),
                        };
                        let mut de = celula.start;
                        while let Some(m) = anexos.next_if(|m| celula.contains(&m.posicao)) {
                            area = area
                                .child(trecho(de..m.posicao, Some(limites.clone())))
                                .child(render_anexo(m));
                            de = m.posicao + super::midia::OBJETO.len_utf8();
                        }
                        fileira = fileira.child(area.child(trecho(de..celula.end, Some(limites))));
                    }
                    grade = grade.child(fileira);
                }
                elementos.push(grade);
                ignorar_ate = tabela.intervalo.end;
                inicio = fim_linha + 1;
                continue;
            }
            loop {
                let fim = anexos
                    .peek()
                    .filter(|m| m.posicao < fim_linha)
                    .map_or(fim_linha, |m| m.posicao);
                let texto = trecho(inicio..fim, None);
                let bloco = doc.blocos.get(indice).cloned().unwrap_or_default();
                let tamanho = bloco.tamanho();
                elementos.push(
                    div()
                        .flex()
                        .w_full()
                        .flex_shrink_0()
                        .items_start()
                        .text_size(px(tamanho))
                        .line_height(px(tamanho * 1.7))
                        .when(bloco.titulo > 0, |d| d.font_weight(FontWeight::BOLD))
                        .when(bloco.citacao, |d| {
                            d.border_l(px(3.))
                                .border_color(rgb(0x57cbb0))
                                .pl(px(16.))
                                .text_color(rgb(0xaaaaaa))
                        })
                        .when(bloco.codigo, |d| d.bg(rgb(0x101010)).px_3())
                        .when(bloco.alinhamento == TextAlign::Center, |d| {
                            d.justify_center()
                        })
                        .when(bloco.alinhamento == TextAlign::Right, |d| d.justify_end())
                        .children(
                            bloco
                                .marcador
                                .filter(|_| inicio == inicio_linha)
                                .map(|m| div().w(px(24.)).flex_shrink_0().child(m)),
                        )
                        .child(div().min_w_0().max_w_full().child(texto)),
                );
                if fim == fim_linha {
                    inicio = fim + 1;
                    break;
                }
                if let Some(m) = anexos.next() {
                    elementos.push(render_anexo(m));
                }
                inicio = fim + super::midia::OBJETO.len_utf8();
            }
        }
        (Self(linhas), elementos)
    }

    pub fn indice(&self, p: Point<Pixels>) -> usize {
        // Células da mesma fileira compartilham a altura, mas têm origens horizontais distintas.
        let Some(linha) = self.0.iter().min_by_key(|l| {
            let b = l.layout.bounds();
            let dy = (b.top() - p.y).max(p.y - b.bottom()).max(px(0.));
            let dx = (b.left() - p.x).max(p.x - b.right()).max(px(0.));
            let dentro = l
                .celula
                .as_ref()
                .and_then(|c| c.get())
                .is_some_and(|b| b.contains(&p));
            (!dentro, dy, dx)
        }) else {
            return 0;
        };
        let byte = linha.layout.index_for_position(p).unwrap_or_else(|i| i);
        linha.intervalo.start + byte.min(linha.intervalo.len())
    }

    pub fn cursor(&self, byte: usize) -> Option<Bounds<Pixels>> {
        let i = self.0.partition_point(|l| l.intervalo.end < byte);
        let linha = self.0.get(i)?;
        let pos = linha
            .layout
            .position_for_index(byte.saturating_sub(linha.intervalo.start))?;
        Some(Bounds::new(pos, size(px(1.5), linha.layout.line_height())))
    }
}
