use gpui::{App, FontWeight, Rgba, StyledText};

// Os apelidos podem misturar letras matemáticas com latim e letras fonéticas.
// A busca genérica do cosmic-text chega a abrir centenas de fontes por uma
// letra matemática. Separe só esses trechos, sem modificar o nome original.
pub(super) fn nome_social(nome: &str, cx: &App, peso: FontWeight, cor: Rgba) -> StyledText {
    let texto = crate::interface::componentes::texto_externo(nome);
    let mut nome = StyledText::new(texto.to_string());
    if cfg!(target_os = "linux") && texto.chars().any(matematica) {
        let runs = trechos(&texto, |c| {
            let mut fonte = gpui::font("Sora");
            fonte.weight = peso;
            if matematica(c) {
                let fontes = cx.text_system();
                for familia in ["Noto Sans Math", "DejaVu Math TeX Gyre"] {
                    let candidata = gpui::font(familia);
                    let id = fontes.resolve_font(&candidata);
                    if fontes.advance(id, gpui::px(12.), c).is_ok() {
                        return candidata;
                    }
                }
            }
            fonte
        });
        nome = nome.with_runs(
            runs.into_iter()
                .map(|(font, len)| gpui::TextRun {
                    len,
                    font,
                    color: cor.into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                })
                .collect(),
        );
    }
    nome
}

fn matematica(c: char) -> bool {
    ('\u{1d400}'..='\u{1d7ff}').contains(&c)
}

fn trechos<T: PartialEq>(nome: &str, fonte: impl Fn(char) -> T) -> Vec<(T, usize)> {
    let mut partes: Vec<(T, usize)> = Vec::new();
    for c in nome.chars() {
        let atual = fonte(c);
        if let Some((_, n)) = partes.last_mut().filter(|(f, _)| *f == atual) {
            *n += c.len_utf8();
        } else {
            partes.push((atual, c.len_utf8()));
        }
    }
    partes
}

#[test]
fn preserva_os_limites_utf8_do_apelido_misto() {
    let nome = "Á𝓐𝔹ᴄ";
    assert_eq!(
        trechos(nome, matematica),
        [(false, 2), (true, 8), (false, 3)]
    );
}
