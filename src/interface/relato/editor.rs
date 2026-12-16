use std::{ops::Range, path::PathBuf, sync::Arc};

use gpui::{AppContext, Context, Entity, EntityInputHandler, Focusable, Image, Window};
use gpui_component::input::{InputEvent, InputState};

use crate::comandos::social_launcher::anexos_relatos::AnexoRelato;

use super::Launcher;

pub(super) struct Midia {
    pub(super) nome: String,
    pub(super) anexo: AnexoRelato,
    pub(super) imagem: Option<Arc<Image>>,
    pub(super) arquivo: PathBuf,
    pub(super) visivel: bool,
    pub(super) video: Option<Entity<alhazen_gpui::VideoPlayer>>,
}

pub(super) struct Trecho {
    pub(super) texto: Entity<InputState>,
    pub(super) midia: Option<Midia>,
}

pub(super) struct Editor {
    pub(super) trechos: Vec<Trecho>,
}

pub(super) struct Selecao {
    indice: usize,
    intervalo: Range<usize>,
}

impl Editor {
    pub(super) fn novo(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        Self {
            trechos: vec![Trecho {
                texto: campo("", janela, cx),
                midia: None,
            }],
        }
    }

    pub(super) fn midias(&self) -> impl Iterator<Item = &Midia> {
        self.trechos
            .iter()
            .filter_map(|trecho| trecho.midia.as_ref())
    }

    pub(super) fn interromper_videos(&mut self) {
        for midia in self
            .trechos
            .iter_mut()
            .filter_map(|trecho| trecho.midia.as_mut())
        {
            midia.video = None;
        }
    }

    pub(super) fn alternar_midia(&mut self, id: &str) {
        if let Some(midia) = self
            .trechos
            .iter_mut()
            .filter_map(|trecho| trecho.midia.as_mut())
            .find(|midia| midia.anexo.id == id)
        {
            midia.visivel = !midia.visivel;
            if !midia.visivel {
                midia.video = None;
            }
        }
    }

    pub(super) fn selecionado(&self, janela: &mut Window, cx: &mut Context<Launcher>) -> Selecao {
        if let Some(indice) = self
            .trechos
            .iter()
            .position(|trecho| trecho.texto.read(cx).focus_handle(cx).is_focused(janela))
        {
            let intervalo = self.trechos[indice].texto.update(cx, |campo, cx| {
                campo
                    .selected_text_range(true, janela, cx)
                    .map_or(0..0, |selecao| selecao.range)
            });
            return Selecao { indice, intervalo };
        }
        let indice = self.trechos.len() - 1;
        let fim = self.trechos[indice]
            .texto
            .read(cx)
            .value()
            .encode_utf16()
            .count();
        Selecao {
            indice,
            intervalo: fim..fim,
        }
    }

    pub(super) fn inserir(
        &mut self,
        selecao: Selecao,
        midias: Vec<Midia>,
        janela: &mut Window,
        cx: &mut Context<Launcher>,
    ) {
        if midias.is_empty() {
            return;
        }
        let trecho = &mut self.trechos[selecao.indice];
        let texto = trecho.texto.read(cx).value().to_string();
        let (antes, depois) = dividir(&texto, selecao.intervalo);
        let restante = campo(depois, janela, cx);
        trecho.texto.update(cx, |campo, cx| {
            campo.set_value(antes.to_owned(), janela, cx)
        });
        let midia_existente = trecho.midia.take();
        let mut midias = midias.into_iter();
        trecho.midia = midias.next();
        let inseridos = midias
            .map(|midia| Trecho {
                texto: campo("", janela, cx),
                midia: Some(midia),
            })
            .chain(std::iter::once(Trecho {
                texto: restante.clone(),
                midia: midia_existente,
            }));
        self.trechos
            .splice(selecao.indice + 1..selecao.indice + 1, inseridos);
        restante.update(cx, |campo, cx| campo.focus(janela, cx));
    }

    pub(super) fn serializar(&self, com_midias: bool, cx: &Context<Launcher>) -> String {
        let mut texto = String::new();
        for trecho in &self.trechos {
            texto.push_str(&trecho.texto.read(cx).value());
            if let Some(midia) = trecho.midia.as_ref().filter(|m| com_midias && m.visivel) {
                texto.push_str("{{anexo:");
                texto.push_str(&midia.anexo.id);
                texto.push_str("}}");
            }
        }
        texto
    }
}

fn campo(valor: &str, janela: &mut Window, cx: &mut Context<Launcher>) -> Entity<InputState> {
    let campo = cx.new(|cx| {
        let mut campo = InputState::new(janela, cx)
            .multi_line(true)
            .auto_grow(1, 10)
            .placeholder("Como aconteceu e o que você esperava?");
        campo.set_value(valor.to_owned(), janela, cx);
        campo
    });
    cx.subscribe(&campo, |_, _, evento, cx| {
        if matches!(evento, InputEvent::Change) {
            cx.notify();
        }
    })
    .detach();
    campo
}

fn dividir(texto: &str, intervalo: Range<usize>) -> (&str, &str) {
    let em_bytes = |posicao| {
        let mut unidades = 0;
        texto
            .char_indices()
            .find_map(|(indice, letra)| {
                if unidades >= posicao {
                    Some(indice)
                } else {
                    unidades += letra.len_utf16();
                    None
                }
            })
            .unwrap_or(texto.len())
    };
    (
        &texto[..em_bytes(intervalo.start)],
        &texto[em_bytes(intervalo.end)..],
    )
}

#[cfg(test)]
mod testes {
    #[test]
    fn posiciona_midia_na_selecao_utf16_sem_recortar_acentos_ou_emoji() {
        assert_eq!(super::dividir("Ação 🪸 antes", 5..7), ("Ação ", " antes"));
        assert_eq!(
            super::dividir("antes e depois", 7..7),
            ("antes e", " depois")
        );
    }
}
