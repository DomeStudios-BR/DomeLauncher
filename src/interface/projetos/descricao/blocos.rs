use markdown::mdast::Node;
use std::ops::Range;

#[derive(Clone, Default, Debug)]
pub(super) struct Bloco {
    pub titulo: u8,
    pub citacao: bool,
    pub marcador: Option<String>,
    pub codigo: bool,
    pub alinhamento: gpui::TextAlign,
    pub prefixo: Range<usize>,
}

impl Bloco {
    pub fn tamanho(&self) -> f32 {
        match self.titulo {
            1 => 26.,
            2 => 22.,
            3 => 18.,
            _ => 14.,
        }
    }

    pub fn continuacao(&self) -> &'static str {
        match self.marcador.as_deref() {
            Some("•") => "- ",
            Some(_) => "1. ",
            None if self.citacao => "> ",
            _ => "",
        }
    }
}

pub(super) fn mapear(fonte: &str, raiz: &Node) -> Vec<Bloco> {
    let mut inicio = 0;
    let mut linhas = fonte
        .split('\n')
        .map(|linha| {
            let bloco = Bloco {
                prefixo: inicio..inicio,
                ..Default::default()
            };
            inicio += linha.len() + 1;
            bloco
        })
        .collect::<Vec<_>>();
    visitar(raiz, fonte, &mut linhas);
    linhas
}

fn visitar(no: &Node, fonte: &str, linhas: &mut [Bloco]) {
    let Some(pos) = no.position() else { return };
    let linha = pos.start.line - 1;
    let fim = pos.end.line.min(linhas.len());
    let Some(bloco) = linhas.get_mut(linha) else {
        return;
    };
    let trecho = &fonte[pos.start.offset..pos.end.offset];
    match no {
        Node::Heading(h) => bloco.titulo = h.depth,
        Node::Html(_) if trecho.starts_with("<h") || trecho.starts_with("<p") => {
            let abertura = trecho.split('>').next().unwrap_or_default();
            if let Some(n) = abertura
                .strip_prefix("<h")
                .and_then(|h| h.chars().next())
                .and_then(|c| c.to_digit(10))
            {
                bloco.titulo = n as u8;
            }
            bloco.alinhamento = if abertura.contains("align=\"center\"") {
                gpui::TextAlign::Center
            } else if abertura.contains("align=\"right\"") {
                gpui::TextAlign::Right
            } else {
                gpui::TextAlign::Left
            };
        }
        Node::Code(_) => {
            for b in &mut linhas[linha..fim] {
                b.codigo = true;
            }
        }
        Node::Blockquote(_) => {
            for b in &mut linhas[linha..fim] {
                b.citacao = true;
                let inicio = b.prefixo.end;
                if let Some(resto) = fonte[inicio..].strip_prefix('>') {
                    b.prefixo.end += 1 + usize::from(resto.starts_with(' '));
                }
            }
        }
        Node::List(lista) => {
            for (indice, item) in lista.children.iter().enumerate() {
                let Some(p) = item.position() else { continue };
                let Some(b) = linhas.get_mut(p.start.line - 1) else {
                    continue;
                };
                let trecho = &fonte[p.start.offset..p.end.offset];
                let marca = trecho.split_whitespace().next().unwrap_or_default();
                let resto = &trecho[marca.len()..];
                b.prefixo.end = p.start.offset + marca.len() + resto.len()
                    - resto.trim_start_matches([' ', '\t']).len();
                b.marcador = Some(if lista.ordered {
                    format!("{}.", lista.start.unwrap_or(1) as usize + indice)
                } else {
                    "•".into()
                });
            }
        }
        _ => {}
    }
    if let Some(filhos) = no.children() {
        for filho in filhos {
            visitar(filho, fonte, linhas);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::super::documento::Documento;
    #[test]
    fn apresenta_titulos_e_citacoes_sem_mostrar_a_sintaxe() {
        let fonte = "# Um\n## Dois\n### Três\n\n> 🌿 **Ação**\n> Fim";
        let doc = Documento::novo(fonte);
        assert_eq!(doc.texto, "Um\nDois\nTrês\n\n🌿 Ação\nFim");
        assert_eq!(
            doc.blocos
                .iter()
                .take(3)
                .map(|b| b.tamanho())
                .collect::<Vec<_>>(),
            [26., 22., 18.]
        );
        assert!(doc.blocos[4].citacao && doc.blocos[5].citacao);
        let inicio = doc.texto.find("Ação").unwrap();
        assert_eq!(&fonte[doc.fonte(inicio..inicio + 6, false)], "Ação");
    }

    #[test]
    fn lista_numerada_continua_a_partir_da_origem() {
        let doc = Documento::novo("3. Um\n1. Dois\n1. Três");
        assert_eq!(doc.texto, "Um\nDois\nTrês");
        assert_eq!(doc.blocos[2].marcador.as_deref(), Some("5."));
        assert_eq!(doc.blocos[2].continuacao(), "1. ");
    }

    #[test]
    fn item_vazio_recebe_texto_depois_do_marcador() {
        for fonte in ["- Um\n- ", "1. Um\n1. ", "> Um\n> "] {
            let doc = Documento::novo(fonte);
            assert_eq!(doc.texto, "Um\n");
            let (r, novo) = doc.substituir(fonte, 3..3, "🌿");
            let mut editado = fonte.to_owned();
            editado.replace_range(r, &novo);
            assert_eq!(editado, format!("{fonte}🌿"));
        }
    }

    #[test]
    fn preserva_codigo_e_recupera_alinhamento_do_tauri() {
        let doc = Documento::novo("<h2 align=\"right\">Dome</h2>\n\n```\n- literal\n```");
        assert_eq!(doc.blocos[0].alinhamento, gpui::TextAlign::Right);
        assert_eq!(doc.blocos[0].tamanho(), 22.);
        assert!(doc.blocos[3].codigo);
        assert!(doc.texto.contains("- literal"));
    }
}

#[cfg(test)]
mod edicao {
    use super::super::documento::Documento;
    #[test]
    fn recorte_de_varios_itens_remove_prefixos_internos() {
        let fonte = "- abc\n- def\n- ghi";
        let doc = Documento::novo(fonte);
        for (selecao, esperado) in [
            (0..doc.texto.len(), ""),
            (2..9, "- abhi"),
            (3..4, "- abcdef\n- ghi"),
        ] {
            let (r, valor) = doc.substituir(fonte, selecao, "");
            let mut resultado = fonte.to_owned();
            resultado.replace_range(r, &valor);
            assert_eq!(resultado, esperado);
        }
    }
}
