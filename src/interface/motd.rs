use gpui::{
    px, rgb, FontStyle, FontWeight, HighlightStyle, StrikethroughStyle, StyledText, UnderlineStyle,
};
use regex::Regex;
use serde_json::Value;
use std::{ops::Range, sync::LazyLock};

// A posição na paleta é o código hexadecimal do formato legado.
const CORES: [(&str, u32); 16] = [
    ("black", 0),
    ("dark_blue", 0x0000aa),
    ("dark_green", 0x00aa00),
    ("dark_aqua", 0x00aaaa),
    ("dark_red", 0xaa0000),
    ("dark_purple", 0xaa00aa),
    ("gold", 0xffaa00),
    ("gray", 0xaaaaaa),
    ("dark_gray", 0x555555),
    ("blue", 0x5555ff),
    ("green", 0x55ff55),
    ("aqua", 0x55ffff),
    ("red", 0xff5555),
    ("light_purple", 0xff55ff),
    ("yellow", 0xffff55),
    ("white", 0xffffff),
];
static CODIGOS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)§x(?:§[0-9a-f]){6}|§#[0-9a-f]{6}|§[0-9a-fk-or]").unwrap());

#[derive(Default, Clone, Copy)]
struct Estilo {
    cor: Option<u32>,
    negrito: bool,
    italico: bool,
    sublinhado: bool,
    riscado: bool,
}

impl Estilo {
    fn componente(mut self, v: &Value) -> Self {
        if let Some(nome) = v["color"].as_str() {
            if nome == "reset" {
                self = Self::default();
            } else if let Some((_, cor)) = CORES.iter().find(|(n, _)| *n == nome) {
                self.cor = Some(*cor);
            } else if let Some(hex) = nome
                .strip_prefix('#')
                .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                self.cor = u32::from_str_radix(hex, 16).ok();
            }
        }
        self.negrito = v["bold"].as_bool().unwrap_or(self.negrito);
        self.italico = v["italic"].as_bool().unwrap_or(self.italico);
        self.sublinhado = v["underlined"].as_bool().unwrap_or(self.sublinhado);
        self.riscado = v["strikethrough"].as_bool().unwrap_or(self.riscado);
        self
    }
    fn codigo(&mut self, codigo: &str) {
        let formato = codigo.trim_start_matches('§').to_ascii_lowercase();
        let cor = match formato.as_str() {
            "r" => {
                *self = Self::default();
                return;
            }
            "l" => {
                self.negrito = true;
                return;
            }
            "o" => {
                self.italico = true;
                return;
            }
            "n" => {
                self.sublinhado = true;
                return;
            }
            "m" => {
                self.riscado = true;
                return;
            }
            "k" => return,
            s if s.starts_with(['x', '#']) => {
                u32::from_str_radix(&s[1..].replace('§', ""), 16).ok()
            }
            s => usize::from_str_radix(s, 16).ok().map(|i| CORES[i].1),
        };
        *self = Self {
            cor,
            ..Default::default()
        };
    }
    fn destaque(self) -> HighlightStyle {
        HighlightStyle {
            color: self.cor.map(|c| rgb(c).into()),
            font_weight: self.negrito.then_some(FontWeight::BOLD),
            font_style: self.italico.then_some(FontStyle::Italic),
            underline: self.sublinhado.then_some(UnderlineStyle {
                thickness: px(1.),
                color: None,
                wavy: false,
            }),
            strikethrough: self.riscado.then_some(StrikethroughStyle {
                thickness: px(1.),
                color: None,
            }),
            ..Default::default()
        }
    }
}

#[derive(Default)]
struct Mensagem {
    texto: String,
    estilos: Vec<(Range<usize>, HighlightStyle)>,
    visitados: usize,
    unidades: usize,
}
impl Mensagem {
    fn trecho(&mut self, s: &str, estilo: Estilo) {
        if s.is_empty() {
            return;
        }
        let inicio = self.texto.len();
        self.texto.push_str(&super::componentes::texto_externo(s));
        self.estilos
            .push((inicio..self.texto.len(), estilo.destaque()));
    }
    fn legado(&mut self, s: &str, mut estilo: Estilo) {
        // O limite original conta unidades UTF-16. Os intervalos do GPUI usam bytes UTF-8.
        let mut fim = 0;
        for c in s.chars() {
            if self.unidades + c.len_utf16() > 16384 {
                break;
            }
            self.unidades += c.len_utf16();
            fim += c.len_utf8();
        }
        let s = &s[..fim];
        let mut inicio = 0;
        for codigo in CODIGOS.find_iter(s) {
            self.trecho(&s[inicio..codigo.start()], estilo);
            estilo.codigo(codigo.as_str());
            inicio = codigo.end();
        }
        self.trecho(&s[inicio..], estilo);
    }
    fn visitar(&mut self, v: &Value, herdado: Estilo, n: usize) -> Estilo {
        if self.visitados >= 1024 || n > 32 || self.unidades >= 16384 {
            return herdado;
        }
        self.visitados += 1;
        let (base, filhos) = match v {
            Value::String(s) => {
                self.legado(s, herdado);
                return herdado;
            }
            Value::Array(lista) => {
                let Some((primeiro, resto)) = lista.split_first() else {
                    return herdado;
                };
                (self.visitar(primeiro, herdado, n + 1), resto)
            }
            Value::Object(_) => {
                let estilo = herdado.componente(v);
                let texto = ["text", "fallback", "translate"]
                    .iter()
                    .map(|k| &v[*k])
                    .find(|t| !t.is_null())
                    .unwrap_or(&Value::Null);
                self.visitar(texto, estilo, n + 1);
                (
                    estilo,
                    v["extra"].as_array().map(Vec::as_slice).unwrap_or_default(),
                )
            }
            _ => return herdado,
        };
        for filho in filhos.iter().take(1024) {
            if self.visitados >= 1024 || self.unidades >= 16384 || n >= 32 {
                break;
            }
            self.visitar(filho, base, n + 1);
        }
        base
    }
}

pub(super) fn renderizar(componentes: Option<&Value>, simples: &str) -> StyledText {
    let mut m = Mensagem::default();
    if let Some(v) = componentes.filter(|v| !v.is_null()) {
        m.visitar(v, Estilo::default(), 0);
    } else {
        m.legado(simples, Estilo::default());
    }
    StyledText::new(m.texto).with_highlights(m.estilos)
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn herda_estilo_da_lista_e_respeita_sobrescritas() {
        let mut m = Mensagem::default();
        m.visitar(
            &json!([
                {"text":"🌎","color":"gold","bold":true},
                {"fallback":"Olá","bold":false,"extra":[{"text":"!","color":"reset"}]},
                {"translate":"mundo","color":"#12ab34"}
            ]),
            Estilo::default(),
            0,
        );
        assert_eq!(m.texto, "🌎Olá!mundo");
        assert_eq!(m.estilos[1].0, 4..8);
        assert_eq!(m.estilos[1].1.color, Some(rgb(0xffaa00).into()));
        assert!(m.estilos[1].1.font_weight.is_none());
        assert!(m.estilos[2].1.color.is_none());
        assert_eq!(m.estilos[3].1.color, Some(rgb(0x12ab34).into()));
        assert_eq!(m.estilos[3].1.font_weight, Some(FontWeight::BOLD));
    }

    #[test]
    fn codigos_legados_preservam_quebras_e_reiniciam_formatos() {
        let mut m = Mensagem::default();
        m.legado(
            "§a§L§o§n§mA§x§1§2§3§a§b§cB§#abcdefC§r\n§z",
            Estilo::default(),
        );
        assert_eq!(m.texto, "ABC\n§z");
        let estilo = m.estilos[0].1;
        assert_eq!(estilo.color, Some(rgb(0x55ff55).into()));
        assert!(estilo.underline.is_some() && estilo.strikethrough.is_some());
        assert_eq!(estilo.font_style, Some(FontStyle::Italic));
        assert_eq!(m.estilos[1].1.color, Some(rgb(0x123abc).into()));
        assert!(m.estilos[1].1.font_weight.is_none());
        assert_eq!(m.estilos[2].1.color, Some(rgb(0xabcdef).into()));
        assert!(m.estilos[3].1.color.is_none());
    }

    #[test]
    fn limita_componentes_e_texto_sem_dividir_unicode() {
        let mut m = Mensagem::default();
        m.visitar(&json!(vec!["a"; 2000]), Estilo::default(), 0);
        assert_eq!(m.texto.len(), 1023);
        let mut m = Mensagem::default();
        m.legado(&format!("{}🌎", "ç".repeat(16383)), Estilo::default());
        assert_eq!(m.texto.chars().count(), 16383);
        let mut v = json!("fundo");
        for _ in 0..33 {
            v = Value::Array(vec![v]);
        }
        let mut m = Mensagem::default();
        m.visitar(&v, Estilo::default(), 0);
        assert!(m.texto.is_empty());
    }
}
