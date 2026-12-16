use super::documento::Documento;
use markdown::mdast::{AlignKind, Node};
use std::ops::Range;

#[derive(Debug)]
pub(super) struct Tabela {
    pub intervalo: Range<usize>,
    pub linhas: Vec<Vec<Range<usize>>>,
    pub alinhamento: Vec<AlignKind>,
}

impl Tabela {
    pub fn mapear(doc: &Documento, fonte: &str, raiz: &Node) -> Vec<Self> {
        raiz.children()
            .into_iter()
            .flatten()
            .filter_map(|no| {
                let Node::Table(tabela) = no else { return None };
                let pos = no.position()?;
                let intervalo = doc.visivel(pos.start.offset)..doc.visivel(pos.end.offset);
                let mut linhas = Vec::new();
                for linha in &tabela.children {
                    let mut celulas = Vec::new();
                    for celula in linha.children()? {
                        let p = celula.position()?;
                        let bruto = &fonte[p.start.offset..p.end.offset];
                        // O analisador remove todos os espaços das pontas do texto.
                        // Reserve só o espaço de cada lado usado pela tabela Markdown.
                        let mut inicio = p.start.offset + usize::from(bruto.starts_with('|'));
                        let mut fim = p.end.offset;
                        if fim > inicio && bruto.ends_with('|') && !bruto.ends_with("\\|") {
                            fim -= 1;
                        }
                        if inicio < fim && fonte[inicio..fim].starts_with(' ') {
                            inicio += 1;
                        }
                        if inicio < fim && fonte[inicio..fim].ends_with(' ') {
                            fim -= 1;
                        }
                        let faixa = doc.visivel(inicio)..doc.visivel(fim);
                        celulas.push(faixa);
                    }
                    if celulas.is_empty() {
                        return None;
                    }
                    linhas.push(celulas);
                }
                Some(Self {
                    intervalo,
                    linhas,
                    alinhamento: tabela.align.clone(),
                })
            })
            .collect()
    }

    pub fn celulas(&self) -> impl DoubleEndedIterator<Item = &Range<usize>> {
        self.linhas.iter().flatten()
    }

    pub fn celula(&self, i: usize) -> Option<&Range<usize>> {
        self.celulas().find(|r| r.start <= i && i <= r.end)
    }

    pub fn vizinha(&self, i: usize, voltar: bool) -> Option<Range<usize>> {
        if voltar {
            self.celulas().rev().find(|r| r.end < i)
        } else {
            self.celulas().find(|r| r.start > i)
        }
        .cloned()
    }

    pub fn nova_linha(&self) -> String {
        format!("\n|{}", "  |".repeat(self.alinhamento.len()))
    }
}

impl Documento {
    pub fn tabela(&self, i: usize) -> Option<&Tabela> {
        self.tabelas
            .iter()
            .find(|t| t.intervalo.start <= i && i <= t.intervalo.end)
    }

    // Mantém o cursor fora dos separadores, inclusive da linha de alinhamento.
    pub fn ajustar_cursor(&self, i: usize, voltar: bool) -> usize {
        let Some(t) = self.tabela(i) else { return i };
        if t.celula(i).is_some() {
            return i;
        }
        if let Some(v) = t.vizinha(i, voltar) {
            return if voltar { v.end } else { v.start };
        }
        if voltar {
            t.celulas().next().map_or(i, |c| c.start)
        } else {
            t.celulas().next_back().map_or(i, |c| c.end)
        }
    }
}

impl Tabela {
    pub fn vertical(&self, i: usize, subir: bool) -> Option<usize> {
        for (indice, linha) in self.linhas.iter().enumerate() {
            if let Some(coluna) = linha.iter().position(|c| c.start <= i && i <= c.end) {
                let proxima =
                    self.linhas
                        .get(indice.checked_add_signed(if subir { -1 } else { 1 })?)?;
                return proxima
                    .get(coluna)
                    .or_else(|| proxima.last())
                    .map(|r| r.start);
            }
        }
        None
    }
}

impl Documento {
    pub fn proxima_linha(&self, tabela: &Tabela) -> (usize, String) {
        let fim = self.fonte(tabela.intervalo.clone(), false).end;
        (fim, tabela.nova_linha())
    }
    pub fn limitar_celula(&self, r: Range<usize>) -> Range<usize> {
        if r.start == 0 && r.end == self.texto.len() {
            return r;
        }
        if let Some(c) = self.tabela(r.start).and_then(|t| t.celula(r.start)) {
            return r.start..r.end.min(c.end);
        }
        r
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn espaco_digitado_no_final_nao_avanca_para_a_coluna_seguinte() {
        let mut fonte = "| Nome | Versão |\n| --- | --- |\n| Ação | 2.0 |".to_owned();
        let mut cursor = fonte.find("Ação").unwrap() + "Ação".len();
        for letra in " verde".chars() {
            fonte.insert(cursor, letra);
            cursor += letra.len_utf8();
            let doc = Documento::novo(&fonte);
            assert_eq!(doc.ajustar_cursor(cursor, false), cursor);
        }
        assert!(fonte.ends_with("| Ação verde | 2.0 |"));
    }

    #[test]
    fn preserva_formatacao_e_navega_nas_duas_direcoes() {
        let fonte = "Antes\n\n| **Nome** | Versão |\n| :--- | ---: |\n| 🌿 Ação | 1.0 |\n\nFim";
        let doc = Documento::novo(fonte);
        let tabela = &doc.tabelas[0];
        let celulas = tabela
            .celulas()
            .map(|c| &doc.texto[c.clone()])
            .collect::<Vec<_>>();
        assert_eq!(celulas, ["Nome", "Versão", "🌿 Ação", "1.0"]);
        let a = &tabela.linhas[0][0];
        let b = &tabela.linhas[0][1];
        let c = &tabela.linhas[1][0];
        assert_eq!(tabela.vizinha(a.start, false).as_ref(), Some(b));
        assert_eq!(tabela.vizinha(c.start, true).as_ref(), Some(b));
        assert_eq!(tabela.vertical(a.end, false), Some(c.start));
        assert_eq!(doc.ajustar_cursor(tabela.intervalo.start, false), a.start);
        let (alvo, novo) = doc.substituir(fonte, a.clone(), "Pacote");
        let mut atualizado = fonte.to_owned();
        atualizado.replace_range(alvo, &novo);
        assert_eq!(atualizado, fonte.replace("Nome", "Pacote"));
    }
    #[test]
    fn preenche_celula_vazia_e_acrescenta_linha_antes_do_paragrafo() {
        let fonte = "| A | B |\n| --- | --- |\n| x |  |\n\nFim";
        let doc = Documento::novo(fonte);
        let tabela = &doc.tabelas[0];
        let vazia = tabela.linhas[1][1].clone();
        assert!(vazia.is_empty());
        let (r, valor) = doc.substituir(fonte, vazia, "🌿");
        let mut editado = fonte.to_owned();
        editado.replace_range(r, &valor);
        assert_eq!(editado, fonte.replace("| x |  |", "| x | 🌿 |"));
        let (fim, linha) = doc.proxima_linha(tabela);
        let mut atualizado = fonte.to_owned();
        atualizado.insert_str(fim, &linha);
        let novo = Documento::novo(&atualizado);
        assert_eq!(novo.tabelas[0].linhas.len(), 3);
        assert_eq!(novo.tabelas[0].linhas[2][0].start, novo.visivel(fim + 3));
        assert!(atualizado.ends_with("\n\nFim"));
    }
    #[test]
    fn conserva_anexo_e_colunas_com_barra_escapada() {
        let fonte = "Nome | Ícone\n--- | ---\nA\\|B | ![flor](https://example.org/a.png)";
        let doc = Documento::novo(fonte);
        let tabela = &doc.tabelas[0];
        let celula = &tabela.linhas[1][1];
        assert_eq!(tabela.linhas[1].len(), 2);
        let nome = tabela.linhas[1][0].clone();
        assert_eq!(&doc.texto[nome.clone()], "A|B");
        let barra = nome.start + 1;
        let (r, _) = doc.substituir(fonte, barra..barra + 1, "");
        assert_eq!(&fonte[r], "\\|");
        assert_eq!(doc.midias[0].posicao, celula.start);
        assert_eq!(
            doc.copiar(fonte, celula.clone()),
            "![flor](https://example.org/a.png)"
        );
        assert_eq!(doc.proxima_linha(tabela).0, fonte.len());
    }
}
