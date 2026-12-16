use super::midia::{self, Midia, OBJETO};
use gpui::{rgb, FontStyle, FontWeight, HighlightStyle};
use markdown::mdast::Node;
use std::ops::Range;

#[derive(Default)]
pub(super) struct Documento {
    pub texto: String,
    pub tabelas: Vec<super::tabela::Tabela>,
    pub midias: Vec<Midia>,
    pub blocos: Vec<super::blocos::Bloco>,
    pub estilos: Vec<(Range<usize>, HighlightStyle)>,
    // Cada byte visível aponta para o byte correspondente no documento original.
    origem: Vec<usize>,
    html: Vec<Range<usize>>,
    marcas: Vec<(Range<usize>, Range<usize>)>,
}

impl Documento {
    pub fn novo(fonte: &str) -> Self {
        let mut doc = Self::default();
        if let Ok(raiz) = markdown::to_mdast(fonte, &markdown::ParseOptions::gfm()) {
            let midias = midia::localizar(fonte, &raiz);
            if !midias.is_empty() {
                return Self::com_midias(fonte, midias);
            }
            doc.blocos = super::blocos::mapear(fonte, &raiz);
            doc.visitar(&raiz, fonte, 0);
            doc.tabelas = super::tabela::Tabela::mapear(&doc, fonte, &raiz);
        } else {
            doc.adicionar(fonte, 0..fonte.len(), 0);
        }
        doc
    }

    fn com_midias(fonte: &str, mut midias: Vec<Midia>) -> Self {
        // A árvore de edição enxerga um objeto por anexo. A origem continua em bytes da fonte íntegra.
        let mut compacto = String::new();
        let mut mapa = Vec::new();
        let mut inicio = 0;
        for m in &mut midias {
            compacto.push_str(&fonte[inicio..m.fonte.start]);
            mapa.extend(inicio..m.fonte.start);
            m.posicao = compacto.len();
            compacto.push(OBJETO);
            mapa.extend([m.fonte.start, m.fonte.start + 1, m.fonte.end - 1]);
            inicio = m.fonte.end;
        }
        compacto.push_str(&fonte[inicio..]);
        mapa.extend(inicio..=fonte.len());
        let mut doc = Self::default();
        if let Ok(raiz) = markdown::to_mdast(&compacto, &markdown::ParseOptions::gfm()) {
            doc.blocos = super::blocos::mapear(&compacto, &raiz);
            doc.visitar(&raiz, &compacto, 0);
            doc.tabelas = super::tabela::Tabela::mapear(&doc, &compacto, &raiz);
        } else {
            doc.adicionar(&compacto, 0..compacto.len(), 0);
        }
        let converter = |r: &mut Range<usize>| {
            *r = mapa[r.start]..mapa[r.end];
        };
        for b in &mut doc.blocos {
            converter(&mut b.prefixo);
        }
        for r in &mut doc.html {
            converter(r);
        }
        for (_, r) in &mut doc.marcas {
            converter(r);
        }
        for m in &mut midias {
            m.posicao = doc.visivel(m.posicao);
        }
        for b in &mut doc.origem {
            *b = mapa[*b];
        }
        doc.midias = midias;
        doc
    }

    fn adicionar(&mut self, fonte: &str, faixa: Range<usize>, estilo: u8) {
        let mut inicio_fonte = faixa.start;
        let primeiro = self
            .blocos
            .partition_point(|b| b.prefixo.end <= faixa.start);
        for i in primeiro..self.blocos.len() {
            let marca = self.blocos[i].prefixo.clone();
            if marca.start >= faixa.end {
                break;
            }
            if marca.is_empty() {
                continue;
            }
            if inicio_fonte < marca.start {
                self.trecho(fonte, inicio_fonte..marca.start, estilo);
            }
            inicio_fonte = marca.end.min(faixa.end);
        }
        if inicio_fonte < faixa.end {
            self.trecho(fonte, inicio_fonte..faixa.end, estilo);
        }
    }

    fn trecho(&mut self, fonte: &str, faixa: Range<usize>, estilo: u8) {
        let inicio = self.texto.len();
        self.texto.push_str(&fonte[faixa.clone()]);
        self.origem.extend(faixa);
        if estilo != 0 && inicio < self.texto.len() {
            self.estilos.push((
                inicio..self.texto.len(),
                HighlightStyle {
                    font_weight: (estilo & 1 != 0).then_some(FontWeight::BOLD),
                    font_style: (estilo & 2 != 0).then_some(FontStyle::Italic),
                    underline: (estilo & 4 != 0).then_some(gpui::UnderlineStyle {
                        thickness: gpui::px(1.),
                        color: None,
                        wavy: false,
                    }),
                    color: (estilo & 4 != 0).then(|| rgb(0x57cbb0).into()),
                    ..Default::default()
                },
            ));
        }
    }

    fn bloco_html(&mut self, fonte: &str, faixa: Range<usize>) -> bool {
        static TAG: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(
                r#"<(/?)(p|h[1-6]|strong|em|a|s|u|code)(?: (?:align|href)="[^"]*")?>"#,
            )
            .unwrap()
        });
        let trecho = &fonte[faixa.clone()];
        let mut pilha = Vec::new();
        let mut cursor = 0;
        let mut estilo = 0;
        let mut bloco = Self::default();
        for capturas in TAG.captures_iter(trecho) {
            let tag = capturas.get(0).unwrap();
            let nome = capturas.get(2).unwrap().as_str();
            if pilha.is_empty() && (tag.start() != 0 || !(nome == "p" || nome.starts_with('h'))) {
                return false;
            }
            bloco.adicionar(trecho, cursor..tag.start(), estilo);
            if capturas[1].is_empty() {
                pilha.push((nome, estilo, bloco.texto.len(), tag.start()));
                estilo |= match nome {
                    "strong" => 1,
                    "em" => 2,
                    "a" => 4,
                    n if n.starts_with('h') => 1,
                    _ => 0,
                };
            } else {
                let Some((abertura, anterior, inicio, byte)) = pilha.pop() else {
                    return false;
                };
                if abertura != nome {
                    return false;
                }
                estilo = anterior;
                bloco
                    .marcas
                    .push((inicio..bloco.texto.len(), byte..tag.end()));
            }
            cursor = tag.end();
        }
        if !pilha.is_empty() || cursor != trecho.len() || bloco.texto.is_empty() {
            return false;
        }
        let base = self.texto.len();
        let deslocar = |r: Range<usize>| r.start + base..r.end + base;
        self.texto.push_str(&bloco.texto);
        self.origem
            .extend(bloco.origem.into_iter().map(|b| b + faixa.start));
        self.estilos
            .extend(bloco.estilos.into_iter().map(|(r, e)| (deslocar(r), e)));
        self.marcas.extend(
            bloco
                .marcas
                .into_iter()
                .map(|(r, s)| (deslocar(r), s.start + faixa.start..s.end + faixa.start)),
        );
        self.html.push(faixa);
        true
    }

    pub fn em_html(&self, byte: usize) -> bool {
        self.html.iter().any(|r| r.contains(&byte))
    }

    fn visitar(&mut self, no: &Node, fonte: &str, mut estilo: u8) {
        let Some(pos) = no.position() else { return };
        let faixa = pos.start.offset..pos.end.offset;
        if matches!(no, Node::Text(_)) && fonte[faixa.clone()].contains("\\|") {
            let mut anterior = faixa.start;
            for (i, _) in fonte[faixa.clone()].match_indices("\\|") {
                let barra = faixa.start + i;
                self.adicionar(fonte, anterior..barra, estilo);
                let inicio = self.texto.len();
                self.adicionar(fonte, barra + 1..barra + 2, estilo);
                self.marcas.push((inicio..inicio + 1, barra..barra + 2));
                anterior = barra + 2;
            }
            self.adicionar(fonte, anterior..faixa.end, estilo);
            return;
        }
        if matches!(no, Node::Html(_)) && self.bloco_html(fonte, faixa.clone()) {
            return;
        }
        let Some(filhos) = no.children().filter(|f| !f.is_empty()) else {
            self.adicionar(fonte, faixa, estilo);
            return;
        };
        let envolver = match no {
            Node::Strong(_) | Node::Heading(_) => {
                estilo |= 1;
                true
            }
            Node::Emphasis(_) => {
                estilo |= 2;
                true
            }
            Node::Link(_) => {
                estilo |= 4;
                true
            }
            _ => false,
        };
        let inicio = self.texto.len();
        let mut cursor = faixa.start;
        for (i, filho) in filhos.iter().enumerate() {
            let Some(p) = filho.position() else { continue };
            if !envolver || i != 0 {
                self.adicionar(fonte, cursor..p.start.offset, estilo);
            }
            self.visitar(filho, fonte, estilo);
            cursor = p.end.offset;
        }
        if envolver {
            self.marcas.push((inicio..self.texto.len(), faixa));
        } else {
            self.adicionar(fonte, cursor..faixa.end, estilo);
        }
    }

    pub fn copiar(&self, fonte: &str, r: Range<usize>) -> String {
        let mut copia = self.texto[r.clone()].to_owned();
        for m in self.midias.iter().rev().filter(|m| r.contains(&m.posicao)) {
            let inicio = m.posicao - r.start;
            copia.replace_range(inicio..inicio + OBJETO.len_utf8(), &fonte[m.fonte.clone()]);
        }
        copia
    }

    pub fn visivel(&self, byte: usize) -> usize {
        self.origem.partition_point(|p| *p < byte)
    }

    // Delimitadores de estilos que continuam fora da seleção precisam sobreviver
    // mesmo quando ficaram entre o primeiro e o último byte selecionados.
    pub fn substituir(
        &self,
        fonte: &str,
        selecao: Range<usize>,
        novo: &str,
    ) -> (Range<usize>, String) {
        let alvo = self.fonte(selecao.clone(), novo.is_empty());
        let mut resultado = novo.to_owned();
        if selecao.is_empty() {
            if novo.starts_with(char::is_whitespace) && !self.em_html(alvo.start) {
                let mut ponto = alvo.start;
                for (visivel, original) in &self.marcas {
                    if visivel.end == selecao.start {
                        ponto = ponto.max(original.end);
                    }
                    if visivel.start == selecao.start {
                        ponto = ponto.min(original.start);
                    }
                }
                return (ponto..ponto, resultado);
            }
            return (alvo, resultado);
        }
        let mut manter = vec![true; alvo.len()];
        for m in &self.midias {
            if m.fonte.start >= alvo.start && m.fonte.end <= alvo.end {
                manter[m.fonte.start - alvo.start..m.fonte.end - alvo.start].fill(false);
            }
        }
        for bloco in &self.blocos {
            let prefixo = &bloco.prefixo;
            if !prefixo.is_empty() && prefixo.start >= alvo.start && prefixo.end <= alvo.end {
                manter[prefixo.start - alvo.start..prefixo.end - alvo.start].fill(false);
            }
        }
        for &byte in &self.origem[selecao.clone()] {
            manter[byte - alvo.start] = false;
        }
        for (visivel, original) in &self.marcas {
            if selecao.start <= visivel.start
                && selecao.end >= visivel.end
                && original.start >= alvo.start
                && original.end <= alvo.end
            {
                manter[original.start - alvo.start..original.end - alvo.start].fill(false);
            }
        }
        for (i, c) in fonte[alvo.clone()].char_indices() {
            if manter[i] {
                resultado.push(c);
            }
        }
        (alvo, resultado)
    }

    pub fn fonte(&self, faixa: Range<usize>, remover: bool) -> Range<usize> {
        let inicio = self
            .origem
            .get(faixa.start)
            .copied()
            .unwrap_or_else(|| self.origem.last().map_or(0, |p| p + 1));
        if faixa.is_empty() {
            let inicio = if faixa.start == self.texto.len() {
                self.blocos
                    .last()
                    .map_or(inicio, |b| inicio.max(b.prefixo.end))
            } else {
                inicio
            };
            return inicio..inicio;
        }
        let mut alvo = inicio..self.origem[faixa.end - 1] + 1;
        if remover && faixa.start == 0 && faixa.end == self.texto.len() {
            alvo.start = 0;
            if let Some(bloco) = self.blocos.last() {
                alvo.end = alvo.end.max(bloco.prefixo.end);
            }
        } else if remover && self.texto[..faixa.end].ends_with('\n') {
            let linha = self.texto[..faixa.end].matches('\n').count();
            if let Some(bloco) = self.blocos.get(linha) {
                alvo.end = alvo.end.max(bloco.prefixo.end);
            }
        }
        for (visivel, original) in &self.marcas {
            if faixa.start <= visivel.start
                && faixa.end >= visivel.end
                && (remover || faixa != *visivel || original.len() == 2 && visivel.len() == 1)
            {
                alvo.start = alvo.start.min(original.start);
                alvo.end = alvo.end.max(original.end);
            }
        }
        alvo
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn espaco_apos_negrito_nao_invalida_a_marcacao() {
        let fonte = "**Dome**";
        let doc = Documento::novo(fonte);
        let (alvo, novo) = doc.substituir(fonte, 4..4, " ");
        let mut resultado = fonte.to_owned();
        resultado.replace_range(alvo, &novo);
        assert_eq!(resultado, "**Dome** ");
        assert_eq!(Documento::novo(&resultado).texto, "Dome ");
    }

    #[test]
    fn preserva_linhas_vazias_e_limites_de_grafemas() {
        for fonte in ["", "   ", "\n\n", "🌿\n\n", "e\u{301} ação", "👩‍💻\n"] {
            let doc = Documento::novo(fonte);
            assert_eq!(doc.texto, fonte);
            for (i, _) in fonte.char_indices() {
                assert_eq!(doc.fonte(i..i, false), i..i);
            }
        }
    }

    #[test]
    fn edita_html_alinhado_preservando_os_atributos() {
        let fonte = r#"<h2 align="center">Dome <em>🌿</em></h2>"#;
        let doc = Documento::novo(fonte);
        assert_eq!(doc.texto, "Dome 🌿");
        let (faixa, valor) = doc.substituir(fonte, 5..9, "novo");
        let mut finalizado = fonte.to_owned();
        finalizado.replace_range(faixa, &valor);
        assert_eq!(finalizado, r#"<h2 align="center">Dome <em>novo</em></h2>"#);
    }

    #[test]
    fn preserva_marcas_parciais_nas_duas_pontas_da_selecao() {
        for (fonte, r, esperado) in [
            ("**abc** e *xyz*", 2..7, "**ab***yz*"),
            ("abc **dome**", 2..6, "ab**me**"),
            (
                "[Dome](https://dome.test) e mais",
                2..7,
                "[Do](https://dome.test)mais",
            ),
            ("🌿 **Dome**", 5..9, "🌿 "),
        ] {
            let doc = Documento::novo(fonte);
            let (intervalo, novo) = doc.substituir(fonte, r, "");
            let mut resultado = fonte.to_owned();
            resultado.replace_range(intervalo, &novo);
            assert_eq!(resultado, esperado);
        }
    }

    #[test]
    fn estilo_aninhado_com_unicode_e_link() {
        let fonte = "## 🌿 **Ação *já***\n\n[Site](https://dome.test)";
        let doc = Documento::novo(fonte);
        assert_eq!(doc.texto, "🌿 Ação já\n\nSite");
        let i = doc.texto.find("já").unwrap();
        assert_eq!(&fonte[doc.fonte(i..i + 3, false)], "já");
        assert!(doc
            .estilos
            .iter()
            .any(|(r, e)| r.contains(&i) && e.font_style.is_some() && e.font_weight.is_some()));
        let fim = doc.texto.len();
        assert_eq!(
            &fonte[doc.fonte(fim - 4..fim, true)],
            "[Site](https://dome.test)"
        );
    }
}
