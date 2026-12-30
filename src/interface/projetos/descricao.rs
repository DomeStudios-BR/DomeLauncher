use std::ops::Range;

use gpui::{AppContext, Context, Entity, Window};
use gpui_component::input::InputState;

use super::Launcher;
mod blocos;
mod documento;
mod linhas;
mod midia;
mod tabela;
mod visual;
pub(super) use visual::Visual;

#[derive(Clone, Copy)]
pub(super) enum Formato {
    Negrito,
    Italico,
    Titulo,
    Lista,
    Numerada,
    Citacao,
    Alinhar(&'static str),
}

impl Formato {
    fn editar(self, texto: &str, intervalo: Range<usize>) -> (Range<usize>, String, Option<usize>) {
        match self {
            Self::Negrito => envolver(texto, intervalo, "**"),
            Self::Italico => envolver(texto, intervalo, "*"),
            Self::Titulo => prefixar(texto, intervalo, "## "),
            Self::Lista => prefixar(texto, intervalo, "- "),
            Self::Numerada => prefixar(texto, intervalo, "1. "),
            Self::Alinhar(lado) => alinhar(texto, intervalo, lado),
            Self::Citacao => prefixar(texto, intervalo, "> "),
        }
    }
}

fn byte_em(texto: &str, alvo: usize) -> usize {
    let mut unidades = 0;
    for (indice, letra) in texto.char_indices() {
        if unidades >= alvo {
            return indice;
        }
        unidades += letra.len_utf16();
    }
    texto.len()
}

fn para_utf16(texto: &str, intervalo: Range<usize>) -> Range<usize> {
    texto[..intervalo.start].encode_utf16().count()..texto[..intervalo.end].encode_utf16().count()
}

fn envolver(
    texto: &str,
    intervalo: Range<usize>,
    marca: &str,
) -> (Range<usize>, String, Option<usize>) {
    let meio = &texto[intervalo.clone()];
    if let Some(conteudo) = meio.strip_prefix(marca).and_then(|s| s.strip_suffix(marca)) {
        return (intervalo, conteudo.into(), None);
    }
    let antes = &texto[..intervalo.start];
    let depois = &texto[intervalo.end..];
    if antes.ends_with(marca) && depois.starts_with(marca) {
        return (
            intervalo.start - marca.len()..intervalo.end + marca.len(),
            meio.into(),
            None,
        );
    }
    let cursor = meio.is_empty().then_some(intervalo.start + marca.len());
    (intervalo, format!("{marca}{meio}{marca}"), cursor)
}

fn alinhar(
    texto: &str,
    selecao: Range<usize>,
    lado: &str,
) -> (Range<usize>, String, Option<usize>) {
    use markdown::mdast::Node;
    use std::sync::LazyLock;

    static ABERTURA: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?i)^<(p|h[1-6])(?: align="(?:left|center|right)")?>"#).unwrap()
    });
    let sem_mudanca = || (selecao.clone(), texto[selecao.clone()].to_owned(), None);
    let Ok(Node::Root(raiz)) = markdown::to_mdast(texto, &markdown::ParseOptions::gfm()) else {
        return sem_mudanca();
    };
    let mut mudancas = Vec::new();
    for bloco in raiz.children {
        let Some(pos) = bloco.position() else {
            continue;
        };
        let faixa = pos.start.offset..pos.end.offset;
        if faixa.end < selecao.start || faixa.start >= selecao.end && faixa.start != selecao.start {
            continue;
        }
        let original = &texto[faixa.clone()];
        let html = match bloco {
            Node::Heading(_) | Node::Paragraph(_) => {
                let mut opcoes = markdown::Options::gfm();
                opcoes.compile.allow_dangerous_html = true;
                markdown::to_html_with_options(original, &opcoes).unwrap_or_default()
            }
            Node::Html(_) => original.to_owned(),
            _ => continue,
        };
        let Some(capturas) = ABERTURA.captures(&html) else {
            continue;
        };
        let tag = &capturas[1];
        let fechamento = format!("</{tag}>");
        if !html.ends_with(&fechamento) || html.matches(&fechamento).count() != 1 {
            continue;
        }
        let abertura = format!(r#"<{tag} align="{lado}">"#);
        let conteudo = &html[capturas[0].len()..];
        // Um bloco HTML no Markdown termina apenas na próxima linha em branco.
        let resto = &texto[faixa.end..];
        let quebra = if resto.starts_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let separar = resto
            .strip_prefix(quebra)
            .is_some_and(|proximo| !proximo.is_empty() && !proximo.starts_with(quebra));
        let mut novo = format!("{abertura}{conteudo}");
        if separar {
            novo.push_str(quebra);
        }
        mudancas.push((faixa, novo));
    }
    let (Some((primeira, _)), Some((ultima, _))) = (mudancas.first(), mudancas.last()) else {
        if selecao.is_empty() && texto.trim().is_empty() {
            let inicio = format!(r#"<p align="{lado}">"#);
            let cursor = selecao.start + inicio.len();
            return (selecao, format!("{inicio}</p>"), Some(cursor));
        }
        return sem_mudanca();
    };
    let faixa = primeira.start..ultima.end;
    let mut novo = texto[faixa.clone()].to_owned();
    for (parte, html) in mudancas.into_iter().rev() {
        novo.replace_range(parte.start - faixa.start..parte.end - faixa.start, &html);
    }
    (faixa, novo, None)
}

fn marcador_lista(linha: &str) -> Option<(&str, bool)> {
    let (marca, conteudo) = linha.split_once(' ')?;
    if matches!(marca, "-" | "+" | "*") {
        return Some((conteudo, false));
    }
    let numero = marca.strip_suffix(['.', ')'])?;
    (!numero.is_empty() && numero.len() <= 9 && numero.bytes().all(|c| c.is_ascii_digit()))
        .then_some((conteudo, true))
}

fn prefixar(
    texto: &str,
    intervalo: Range<usize>,
    prefixo: &str,
) -> (Range<usize>, String, Option<usize>) {
    let inicio = texto[..intervalo.start]
        .rfind('\n')
        .map_or(0, |indice| indice + 1);
    let fim = if intervalo.end > intervalo.start && texto[..intervalo.end].ends_with('\n') {
        intervalo.end - 1
    } else {
        texto[intervalo.end..]
            .find('\n')
            .map_or(texto.len(), |indice| intervalo.end + indice)
    };
    let trecho = &texto[inicio..fim];
    let lista = matches!(prefixo, "- " | "1. ");
    let corresponde = |linha: &str| {
        if lista {
            marcador_lista(linha).is_some_and(|(_, numerada)| numerada == (prefixo == "1. "))
        } else {
            linha.starts_with(prefixo)
        }
    };
    let remover = trecho
        .lines()
        .filter(|linha| !linha.is_empty())
        .all(corresponde);
    let substituto = if trecho.is_empty() {
        prefixo.to_owned()
    } else {
        trecho
            .split('\n')
            .map(|linha| {
                if lista && !linha.is_empty() {
                    let conteudo = marcador_lista(linha).map_or(linha, |(texto, _)| texto);
                    return if remover {
                        conteudo.to_owned()
                    } else {
                        format!("{prefixo}{conteudo}")
                    };
                }
                if remover {
                    return linha.strip_prefix(prefixo).unwrap_or(linha).to_owned();
                }
                if linha.starts_with(prefixo) || linha.is_empty() {
                    linha.to_owned()
                } else {
                    format!("{prefixo}{linha}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    (inicio..fim, substituto, None)
}

impl Launcher {
    pub(super) fn formatar_descricao(
        &mut self,
        formato: Formato,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = &self.projetos.editor else {
            return;
        };
        if editor.anexando || editor.previa_descricao || self.projetos.ocupado {
            return;
        }
        editor
            .corpo
            .update(cx, |campo, cx| campo.formatar(formato, janela, cx));
    }

    pub(super) fn abrir_link_descricao(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.projetos.editor.as_mut() else {
            return;
        };
        let intervalo = editor.corpo.read(cx).selecao();
        let endereco = cx.new(|cx| InputState::new(janela, cx).placeholder("https://"));
        endereco.update(cx, |campo, cx| campo.focus(janela, cx));
        editor.link_descricao = Some((endereco, intervalo));
        self.projetos.erro = None;
        cx.notify();
    }

    pub(super) fn inserir_link_descricao(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.projetos.editor.as_mut() else {
            return;
        };
        let Some((endereco, intervalo)) = &editor.link_descricao else {
            return;
        };
        let url = url::Url::parse(endereco.read(cx).value().trim());
        let Some(url) = url.ok().filter(|url| {
            url.scheme() == "https"
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
        }) else {
            self.projetos.erro = Some("Informe um link HTTPS válido.".into());
            cx.notify();
            return;
        };
        let intervalo = intervalo.clone();
        editor.corpo.update(cx, |campo, cx| {
            let texto = campo.value();
            let selecionado = &texto[intervalo.clone()];
            let rotulo = if selecionado.is_empty() {
                url.as_str()
            } else {
                selecionado
            };
            let rotulo = rotulo
                .replace('\\', "\\\\")
                .replace('[', "\\[")
                .replace(']', "\\]");
            let novo = format!("[{rotulo}](<{url}>)");
            campo.inserir(intervalo, &novo, janela, cx);
        });
        editor.link_descricao = None;
        self.projetos.erro = None;
        cx.notify();
    }
}

pub(super) fn inserir_midia(
    campo: &Entity<Visual>,
    intervalo: Range<usize>,
    referencia: &str,
    janela: &mut Window,
    cx: &mut Context<Launcher>,
) {
    campo.update(cx, |campo, cx| {
        campo.inserir(intervalo, referencia, janela, cx);
    });
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn troca_o_tipo_de_lista_sem_empilhar_marcadores() {
        let texto = "1. Ação\n2. 🌿";
        assert_eq!(
            Formato::Lista.editar(texto, 0..texto.len()).1,
            "- Ação\n- 🌿"
        );
        assert_eq!(
            Formato::Numerada.editar(texto, 0..texto.len()).1,
            "Ação\n🌿"
        );
    }

    #[test]
    fn alinha_titulo_e_paragrafo_preservando_formatacao_e_unicode() {
        let texto = "🌿 Antes\n\n## Ação\n\n**Dome**\n\nDepois";
        let inicio = texto.find("Ação").unwrap();
        let fim = texto.find("Depois").unwrap();
        let (faixa, novo, _) = alinhar(texto, inicio..fim, "center");
        assert_eq!(&texto[faixa], "## Ação\n\n**Dome**");
        assert_eq!(
            novo,
            "<h2 align=\"center\">Ação</h2>\n\n<p align=\"center\"><strong>Dome</strong></p>"
        );
        let (_, direita, _) = alinhar(&novo, 2..2, "right");
        assert_eq!(direita, r#"<h2 align="right">Ação</h2>"#);
    }

    #[test]
    fn titulo_alinhado_nao_absorve_o_markdown_do_paragrafo_seguinte() {
        let mut texto = String::from("## Dome\n**Depois**");
        let (faixa, novo, _) = alinhar(&texto, 0..0, "right");
        texto.replace_range(faixa, &novo);
        let html = crate::interface::projeto::formatar_descricao_projeto(&texto);
        assert!(html.contains("<strong>Depois</strong>"));
        assert!(html.contains(r#"<h2 align="right">Dome</h2>"#));
    }

    #[test]
    fn mantem_a_selecao_unicode_e_formata_apenas_as_linhas_selecionadas() {
        let texto = "Antes\n🌿 Ação\nDome\nDepois";
        let intervalo = byte_em(texto, 6)..byte_em(texto, 17);
        let (_, novo, _) = Formato::Citacao.editar(texto, intervalo);
        assert_eq!(novo, "> 🌿 Ação\n> Dome");
        let (_, novo, _) = Formato::Negrito.editar("🌿 **Ação**", 7..13);
        assert_eq!(novo, "Ação");
    }
}
