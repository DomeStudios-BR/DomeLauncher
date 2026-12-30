use markdown::mdast::Node;
use std::{ops::Range, sync::LazyLock};

pub(super) const OBJETO: char = '\u{fffc}';

#[derive(Clone, Debug)]
pub(super) struct Midia {
    pub fonte: Range<usize>,
    pub posicao: usize,
    pub url: url::Url,
    pub alt: String,
    pub largura: Option<u16>,
    pub lado: Option<&'static str>,
    pub site: Option<url::Url>,
}

pub(super) fn site(valor: &str) -> Option<url::Url> {
    url::Url::parse(valor.trim()).ok().filter(|u| {
        u.scheme() == "https" && u.has_host() && u.username().is_empty() && u.password().is_none()
    })
}

pub(super) fn largura(valor: &str) -> Option<u16> {
    valor
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 32.)
        .map(|v| v.round().min(1600.) as u16)
}

fn escapar(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&#39;")
}

impl Midia {
    pub fn html(&self) -> String {
        let mut imagem = format!(
            r#"<img src="{}" alt="{}""#,
            escapar(self.url.as_str()),
            escapar(&self.alt)
        );
        if let Some(px) = self.largura {
            imagem.push_str(&format!(r#" width="{px}""#));
        }
        if let Some(lado) = self.lado {
            imagem.push_str(&format!(r#" align="{lado}""#));
        }
        imagem.push('>');
        if let Some(site) = &self.site {
            format!(r#"<a href="{}">{imagem}</a>"#, escapar(site.as_str()))
        } else {
            imagem
        }
    }
    pub fn video(&self) -> bool {
        let path = self.url.path().to_ascii_lowercase();
        path.ends_with(".webm") || path.ends_with(".mp4")
    }
    fn html_em(fonte: &str, faixa: Range<usize>) -> Option<Self> {
        let doc = scraper::Html::parse_fragment(&fonte[faixa.clone()]);
        let raiz = doc.root_element().child_elements().next()?;
        let (imagem, link) = if raiz.value().name() == "a" {
            (
                raiz.child_elements().next()?,
                raiz.attr("href").and_then(site),
            )
        } else {
            (raiz, None)
        };
        Some(Self {
            fonte: faixa,
            posicao: 0,
            url: site(imagem.attr("src")?)?,
            alt: imagem.attr("alt").unwrap_or_default().into(),
            largura: imagem.attr("width").and_then(largura),
            lado: match imagem.attr("align") {
                Some("left") => Some("left"),
                Some("right") => Some("right"),
                Some("center") => Some("center"),
                _ => None,
            },
            site: link,
        })
    }
}

pub(super) fn localizar(fonte: &str, raiz: &Node) -> Vec<Midia> {
    static IMAGEM: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?i)(?:<a\s+href="[^"]*">\s*<img\s+[^>]+>\s*</a>|<img\s+[^>]+>)"#)
            .unwrap()
    });
    fn visitar(no: &Node, fonte: &str, saida: &mut Vec<Midia>) {
        let Some(pos) = no.position() else { return };
        if saida.last().is_some_and(|m| m.fonte.end > pos.start.offset) {
            return;
        }
        let faixa = pos.start.offset..pos.end.offset;
        let imagem = match no {
            Node::Image(i) => Some((i, None)),
            Node::Link(l) => match l.children.as_slice() {
                [Node::Image(i)] => Some((i, site(&l.url))),
                _ => None,
            },
            _ => None,
        };
        if let Some((i, link)) = imagem {
            if let Some(url) = site(&i.url) {
                saida.push(Midia {
                    fonte: faixa,
                    posicao: 0,
                    url,
                    alt: i.alt.clone(),
                    largura: None,
                    lado: None,
                    site: link,
                });
            }
            return;
        }
        if matches!(no, Node::Html(_)) {
            for tag in IMAGEM.find_iter(&fonte[faixa.start..]) {
                if tag.start() >= faixa.len() {
                    break;
                }
                let r = faixa.start + tag.start()..faixa.start + tag.end();
                if let Some(m) = Midia::html_em(fonte, r) {
                    saida.push(m);
                }
            }
            return;
        }
        if let Some(filhos) = no.children() {
            for filho in filhos {
                visitar(filho, fonte, saida);
            }
        }
    }
    let mut itens = vec![];
    visitar(raiz, fonte, &mut itens);
    itens
}

#[cfg(test)]
mod testes {
    use super::super::documento::Documento;
    use super::*;

    #[test]
    fn troca_atributos_do_anexo_sem_mudar_texto_vizinho() {
        let mut fonte = "🌿 **Antes** ![Dome](<https://example.org/img.webp>) fim".to_owned();
        let doc = Documento::novo(&fonte);
        assert_eq!(doc.texto, format!("🌿 Antes {OBJETO} fim"));
        let mut m = doc.midias[0].clone();
        m.largura = Some(320);
        m.lado = Some("center");
        m.site = site("https://example.org/?a=1&b=2");
        m.alt = "Dome & \"Levi\"".into();
        fonte.replace_range(m.fonte.clone(), &m.html());
        let novo = Documento::novo(&fonte);
        assert_eq!(novo.texto, doc.texto);
        assert_eq!(novo.midias.len(), 1);
        assert_eq!(novo.midias[0].html(), m.html());
        assert_eq!(
            novo.fonte(m.posicao..m.posicao + 3, false),
            novo.midias[0].fonte
        );
        let (r, valor) = novo.substituir(&fonte, m.posicao..m.posicao + 3, "");
        fonte.replace_range(r, &valor);
        assert_eq!(fonte, "🌿 **Antes**  fim");
    }

    #[test]
    fn preserva_anexo_html_do_tauri_e_dois_anexos_na_mesma_linha() {
        let fonte = r#"<p align="center">Oi <img src="https://example.org/img.png" alt="A" width="512"> e <a href="https://example.org/"><img src="https://example.org/movie.webm?a=b" alt="B"></a></p>"#;
        let doc = Documento::novo(fonte);
        assert_eq!(doc.texto, format!("Oi {OBJETO} e {OBJETO}"));
        assert_eq!(doc.midias.len(), 2);
        assert_eq!(doc.midias[0].largura, Some(512));
        assert!(doc.midias[1].video());
        for m in &doc.midias {
            assert_eq!(&fonte[m.fonte.clone()], m.html());
            assert_eq!(doc.visivel(m.fonte.start), m.posicao);
            assert_eq!(doc.visivel(m.fonte.end), m.posicao + 3);
        }
    }

    #[test]
    fn recorte_inclui_arquivos_inteiros_e_preserva_o_restante() {
        let fonte = "A![a](https://a.test/a.png)![b](https://b.test/b.mp4)B";
        let doc = Documento::novo(fonte);
        assert_eq!(doc.texto, format!("A{OBJETO}{OBJETO}B"));
        assert_eq!(doc.copiar(fonte, 0..doc.texto.len()), fonte);
        let (r, novo) = doc.substituir(fonte, 1..7, "Z");
        let mut resultado = fonte.to_owned();
        resultado.replace_range(r, &novo);
        assert_eq!(resultado, "AZB");
    }

    #[test]
    fn filtra_protocolos_e_respeita_codigo_e_limites() {
        assert!(site("file:///tmp/arquivo").is_none());
        assert!(site("https://user:password@example.org").is_none());
        assert_eq!(largura("31"), None);
        assert_eq!(largura("32"), Some(32));
        assert_eq!(largura("4000"), Some(1600));
        assert_eq!(largura("100.7"), Some(101));
        assert_eq!(largura("NaN"), None);
        let doc = Documento::novo("`![a](https://example.org/a.png)` ![b](file:///tmp/b.png)");
        assert!(doc.midias.is_empty());
    }
}
