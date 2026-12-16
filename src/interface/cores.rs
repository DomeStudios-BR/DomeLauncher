use gpui::{rgb, rgba, Rgba};

pub(super) const VERDE_PADRAO: u32 = 0x10b981;

#[derive(Clone, Copy)]
pub(super) struct Acento(u32);

impl Acento {
    pub fn de_hex(codigo: &str) -> Self {
        Self(
            codigo
                .strip_prefix('#')
                .and_then(|valor| u32::from_str_radix(valor, 16).ok())
                .unwrap_or(VERDE_PADRAO),
        )
    }

    pub fn normal(self) -> Rgba {
        rgb(self.0)
    }

    pub fn claro(self) -> Rgba {
        self.variacao(0x34d399, 0.25)
    }

    pub fn texto(self) -> Rgba {
        self.variacao(0x6ee7b7, 0.5)
    }

    pub fn selecionado(self) -> Rgba {
        if self.0 == VERDE_PADRAO {
            return rgb(0x10241d);
        }
        let mut cor = self.normal();
        let fundo = rgb(0x171717);
        cor.r = fundo.r + (cor.r - fundo.r) * 0.12;
        cor.g = fundo.g + (cor.g - fundo.g) * 0.12;
        cor.b = fundo.b + (cor.b - fundo.b) * 0.12;
        cor
    }

    pub fn fundo(self, opacidade: u8) -> Rgba {
        rgba((self.0 << 8) | u32::from(opacidade))
    }

    fn variacao(self, verde: u32, brilho: f32) -> Rgba {
        if self.0 == VERDE_PADRAO {
            return rgb(verde);
        }
        let mut cor = rgb(self.0);
        cor.r += (1. - cor.r) * brilho;
        cor.g += (1. - cor.g) * brilho;
        cor.b += (1. - cor.b) * brilho;
        cor
    }
}

impl super::Launcher {
    pub(super) fn acento(&self) -> Acento {
        self.configuracoes
            .as_ref()
            .map_or(Acento(VERDE_PADRAO), |configuracao| {
                Acento::de_hex(&configuracao.cor_destaque)
            })
    }
}
