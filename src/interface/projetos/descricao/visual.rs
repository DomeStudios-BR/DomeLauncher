mod anexo;
use super::{byte_em, documento::Documento, linhas::Linhas, para_utf16, Formato};
use gpui::{prelude::*, *};
use std::{collections::VecDeque, ops::Range};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Default)]
struct Estado {
    fonte: String,
    ancora: usize,
    cursor: usize,
}
pub struct Visual {
    foco: FocusHandle,
    estado: Estado,
    doc: Documento,
    composicao: Option<Range<usize>>,
    antes: VecDeque<Estado>,
    depois: Vec<Estado>,
    layout: Linhas,
    pub habilitado: bool,
    pendente: u8,
    edicao: Option<anexo::Edicao>,
    arrasto: Option<anexo::Arrasto>,
    player: Option<(url::Url, Entity<alhazen_gpui::VideoPlayer>)>,
}
impl Visual {
    pub fn novo(fonte: String, cx: &mut Context<Self>) -> Self {
        let doc = Documento::novo(&fonte);
        let cursor = doc.ajustar_cursor(0, false);
        Self {
            foco: cx.focus_handle().tab_stop(true),
            doc,
            estado: Estado {
                fonte,
                cursor,
                ancora: cursor,
            },
            composicao: None,
            antes: VecDeque::new(),
            depois: vec![],
            layout: Linhas::default(),
            habilitado: true,
            pendente: 0,
            edicao: None,
            arrasto: None,
            player: None,
        }
    }
    pub fn interromper_video(&mut self) {
        self.player = None;
    }
    pub fn focus(&self, janela: &mut Window, _: &mut Context<Self>) {
        self.foco.focus(janela);
    }
    pub fn value(&self) -> &str {
        &self.estado.fonte
    }
    fn faixa(&self) -> Range<usize> {
        let s = &self.estado;
        s.ancora.min(s.cursor)..s.ancora.max(s.cursor)
    }
    pub fn selecao(&self) -> Range<usize> {
        self.doc.fonte(self.faixa(), false)
    }
    fn mover(&mut self, pos: usize, estender: bool) {
        self.edicao = None;
        let pos = self.doc.ajustar_cursor(pos, pos < self.estado.cursor);
        self.estado.cursor = pos;
        if !estender {
            self.estado.ancora = pos;
        }
        self.pendente = 0;
    }
    fn atualizar(&mut self) {
        self.edicao = None;
        self.doc = Documento::novo(&self.estado.fonte);
        if self
            .player
            .as_ref()
            .is_some_and(|(url, _)| !self.doc.midias.iter().any(|m| &m.url == url))
        {
            self.player = None;
        }
        self.composicao = None;
        self.layout = Linhas::default();
    }
    pub fn historico(&mut self, refazer: bool, janela: &mut Window, cx: &mut Context<Self>) {
        if refazer {
            if let Some(novo) = self.depois.pop() {
                self.antes
                    .push_back(std::mem::replace(&mut self.estado, novo));
            }
        } else if let Some(antigo) = self.antes.pop_back() {
            self.depois
                .push(std::mem::replace(&mut self.estado, antigo));
        }
        self.atualizar();
        self.pendente = 0;
        self.foco.focus(janela);
        cx.notify();
    }
    pub fn aplicar(
        &mut self,
        faixa: Range<usize>,
        novo: &str,
        cursor: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        if self.estado.fonte[faixa.clone()] == *novo {
            return;
        }
        if self.composicao.is_none() {
            if self.antes.len() >= 100 {
                self.antes.pop_front();
            }
            self.antes.push_back(self.estado.clone());
            self.depois.clear();
        }
        let fim = cursor.unwrap_or(faixa.start + novo.len());
        self.estado.fonte.replace_range(faixa, novo);
        self.atualizar();
        self.mover(self.doc.visivel(fim), false);
        cx.notify();
    }
    pub fn inserir(
        &mut self,
        r: Range<usize>,
        novo: &str,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.aplicar(r, novo, None, cx);
        self.foco.focus(janela);
    }
    pub fn formatar(&mut self, formato: Formato, janela: &mut Window, cx: &mut Context<Self>) {
        self.foco.focus(janela);
        let selecao = self.faixa();
        if self.doc.tabela(selecao.start).is_some()
            && (!matches!(formato, Formato::Negrito | Formato::Italico)
                || self.doc.limitar_celula(selecao.clone()) != selecao)
        {
            return;
        }
        if selecao.is_empty() && matches!(formato, Formato::Negrito | Formato::Italico) {
            self.pendente ^= if matches!(formato, Formato::Negrito) {
                1
            } else {
                2
            };
            cx.notify();
            return;
        }
        let origem = self.selecao();
        let (r, novo, cursor) = if self.doc.em_html(origem.start)
            && matches!(formato, Formato::Negrito | Formato::Italico)
        {
            let tag = if matches!(formato, Formato::Negrito) {
                "strong"
            } else {
                "em"
            };
            let abre = format!("<{tag}>");
            let fecha = format!("</{tag}>");
            let meio = &self.value()[origem.clone()];
            if self.value()[..origem.start].ends_with(&abre)
                && self.value()[origem.end..].starts_with(&fecha)
            {
                (
                    origem.start - abre.len()..origem.end + fecha.len(),
                    meio.to_owned(),
                    None,
                )
            } else {
                (origem, format!("{abre}{meio}{fecha}"), None)
            }
        } else {
            formato.editar(self.value(), origem)
        };
        self.aplicar(r, &novo, cursor, cx);
        if !selecao.is_empty()
            && selecao.end <= self.doc.texto.len()
            && self.doc.texto.is_char_boundary(selecao.start)
            && self.doc.texto.is_char_boundary(selecao.end)
            && matches!(formato, Formato::Negrito | Formato::Italico)
        {
            self.estado.ancora = selecao.start;
            self.estado.cursor = selecao.end;
        }
    }
    fn substituir(&mut self, r: Range<usize>, novo: &str, cx: &mut Context<Self>) {
        if !self.habilitado {
            return;
        }

        let r = self.doc.limitar_celula(r);
        let texto_celula;
        let novo = if self.doc.tabela(r.start).is_some() && r.end - r.start < self.doc.texto.len() {
            texto_celula = novo
                .replace('|', "\\|")
                .replace("\r\n", "<br>")
                .replace(['\r', '\n'], "<br>");
            &texto_celula
        } else {
            novo
        };
        let marca = match self.pendente {
            1 => "**",
            2 => "*",
            3 => "***",
            _ => "",
        };
        let insercao = if novo.is_empty() {
            String::new()
        } else if self.doc.em_html(self.doc.fonte(r.clone(), false).start) {
            let texto = novo
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            match self.pendente {
                1 => format!("<strong>{texto}</strong>"),
                2 => format!("<em>{texto}</em>"),
                3 => format!("<strong><em>{texto}</em></strong>"),
                _ => texto,
            }
        } else {
            format!("{marca}{novo}{marca}")
        };
        let (faixa, valor) = self.doc.substituir(self.value(), r, &insercao);
        let cursor = faixa.start + insercao.len();
        self.aplicar(faixa, &valor, Some(cursor), cx);
    }
    fn indice(&self, p: Point<Pixels>) -> usize {
        self.layout.indice(p)
    }
    fn navegar_celulas(&mut self, voltar: bool, janela: &mut Window, cx: &mut Context<Self>) {
        let i = self.estado.cursor;
        let Some(tabela) = self.doc.tabela(i) else {
            return;
        };
        if let Some(proxima) = tabela.vizinha(i, voltar) {
            self.mover(proxima.start, false);
            self.estado.cursor = proxima.end;
        } else if voltar {
            janela.focus_prev();
        } else {
            let (fim, linha) = self.doc.proxima_linha(tabela);
            self.aplicar(fim..fim, &linha, Some(fim + 3), cx);
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn tecla(&mut self, e: &KeyDownEvent, janela: &mut Window, cx: &mut Context<Self>) {
        if !self.habilitado || !self.foco.is_focused(janela) {
            return;
        }
        let k = &e.keystroke;
        let ctrl = k.modifiers.control || k.modifiers.platform;
        let shift = k.modifiers.shift;
        let i = self.estado.cursor;
        let r = self.faixa();
        if !ctrl {
            if let Some(tabela) = self.doc.tabela(i) {
                if let Some(celula) = tabela.celula(i) {
                    let mut consumido = true;
                    match k.key.as_str() {
                        "home" => self.mover(celula.start, shift),
                        "end" => self.mover(celula.end, shift),
                        "backspace" if r.is_empty() && i == celula.start => {}
                        "delete" if r.is_empty() && i == celula.end => {}
                        "left" | "right"
                            if r.is_empty()
                                && ((k.key == "left" && i == celula.start)
                                    || (k.key == "right" && i == celula.end)) =>
                        {
                            let voltar = k.key == "left";
                            if let Some(destino) = tabela.vizinha(i, voltar) {
                                self.mover(if voltar { destino.end } else { destino.start }, shift);
                            } else if voltar && tabela.intervalo.start > 0 {
                                self.mover(tabela.intervalo.start - 1, shift);
                            } else if !voltar && tabela.intervalo.end < self.doc.texto.len() {
                                self.mover(tabela.intervalo.end + 1, shift);
                            }
                        }
                        "up" | "down" => {
                            if let Some(destino) = tabela.vertical(i, k.key == "up") {
                                self.mover(destino, shift);
                            } else {
                                consumido = false;
                            }
                        }
                        _ => consumido = false,
                    }
                    if consumido {
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                }
            }
        }
        let s = &self.doc.texto;
        let anterior = || {
            s[..i]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(p, _)| p)
        };
        let seguinte = || i + s[i..].graphemes(true).next().map_or(0, str::len);
        match (ctrl, k.key.as_str()) {
            (true, "a") => {
                self.estado.ancora = 0;
                self.estado.cursor = s.len();
            }
            (true, "b") => self.formatar(Formato::Negrito, janela, cx),
            (true, "i") => self.formatar(Formato::Italico, janela, cx),
            (true, "z" | "y") => self.historico(shift || k.key == "y", janela, cx),
            (true, "c" | "x") => {
                if !r.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.doc.copiar(self.value(), r.clone()),
                    ));
                    if k.key == "x" {
                        self.substituir(r, "", cx);
                    }
                }
            }
            (true, "v") => {
                if let Some(texto) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.substituir(r, &texto, cx);
                }
            }
            (false, "enter" | "backspace")
                if r.is_empty()
                    && self
                        .doc
                        .blocos
                        .get(s[..i].matches('\n').count())
                        .is_some_and(|b| {
                            !b.prefixo.is_empty()
                                && (i == 0 || s[..i].ends_with('\n'))
                                && (k.key == "backspace"
                                    || i == s.len()
                                    || s[i..].starts_with('\n'))
                        }) =>
            {
                let bloco = &self.doc.blocos[s[..i].matches('\n').count()];
                self.aplicar(bloco.prefixo.clone(), "", None, cx);
            }
            (false, "enter") => {
                let prefixo = self
                    .doc
                    .blocos
                    .get(s[..i].matches('\n').count())
                    .map_or("", |b| b.continuacao());
                self.substituir(r, &format!("\n{prefixo}"), cx);
            }
            (false, "backspace") => {
                self.substituir(if r.is_empty() { anterior()..i } else { r }, "", cx)
            }
            (false, "delete") => {
                self.substituir(if r.is_empty() { i..seguinte() } else { r }, "", cx)
            }
            (false, "left") => self.mover(
                if !shift && !r.is_empty() {
                    r.start
                } else {
                    anterior()
                },
                shift,
            ),
            (false, "right") => self.mover(
                if !shift && !r.is_empty() {
                    r.end
                } else {
                    seguinte()
                },
                shift,
            ),
            (_, "home") => self.mover(
                if ctrl {
                    0
                } else {
                    s[..i].rfind('\n').map_or(0, |j| j + 1)
                },
                shift,
            ),
            (_, "end") => self.mover(
                if ctrl {
                    s.len()
                } else {
                    s[i..].find('\n').map_or(s.len(), |j| i + j)
                },
                shift,
            ),
            (false, "up" | "down") => {
                if let Some(cursor) = self.layout.cursor(i) {
                    let y = if k.key == "up" {
                        cursor.top() - px(2.)
                    } else {
                        cursor.bottom() + px(2.)
                    };
                    self.mover(self.indice(point(cursor.left(), y)), shift);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn bytes(&self, r: Range<usize>) -> Range<usize> {
        byte_em(&self.doc.texto, r.start)..byte_em(&self.doc.texto, r.end)
    }
}
impl EntityInputHandler for Visual {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let r = self.bytes(r);
        *actual = Some(para_utf16(&self.doc.texto, r.clone()));
        Some(self.doc.texto[r].to_owned())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: para_utf16(&self.doc.texto, self.faixa()),
            reversed: self.estado.cursor < self.estado.ancora,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.composicao
            .clone()
            .map(|r| para_utf16(&self.doc.texto, r))
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.composicao = None;
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        novo: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let r = r
            .map(|r| self.bytes(r))
            .or_else(|| self.composicao.clone())
            .unwrap_or_else(|| self.faixa());
        self.substituir(r, novo, cx);
        self.composicao = None;
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        novo: &str,
        sel: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let r = r
            .map(|r| self.bytes(r))
            .or_else(|| self.composicao.clone())
            .unwrap_or_else(|| self.faixa());
        let inicio = r.start;
        self.substituir(r, novo, cx);
        if !novo.is_empty() && self.doc.texto.get(inicio..inicio + novo.len()) == Some(novo) {
            self.composicao = Some(inicio..inicio + novo.len());
            if let Some(sel) = sel {
                self.estado.ancora = inicio + byte_em(novo, sel.start);
                self.estado.cursor = inicio + byte_em(novo, sel.end);
            }
        }
    }
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.layout.cursor(self.bytes(r).start)
    }
    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.doc.texto[..self.indice(p)].encode_utf16().count())
    }
}
impl Render for Visual {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let r = self.faixa();
        let foco = self.foco.clone();
        let ativo = self.habilitado && foco.is_focused(janela);
        let (layout, elementos) = Linhas::montar(&self.doc, r, |m| self.render_anexo(m, cx));
        self.layout = layout.clone();
        let entidade = cx.entity();
        let cursor = self.estado.cursor;
        div()
            .id("descricao-visual")
            .relative()
            .w_full()
            .min_h(px(300.))
            .p(px(19.))
            .border_1()
            .border_color(if ativo { rgb(0x57cbb0) } else { rgb(0x181818) })
            .flex()
            .flex_col()
            .track_focus(&self.foco)
            .when(ativo && self.doc.tabela(cursor).is_some(), |d| {
                d.key_context("TabelaDescricao")
                    .on_action(cx.listener(
                        |campo, _: &crate::interface::ProximaCelula, janela, cx| {
                            campo.navegar_celulas(false, janela, cx)
                        },
                    ))
                    .on_action(cx.listener(
                        |campo, _: &crate::interface::CelulaAnterior, janela, cx| {
                            campo.navegar_celulas(true, janela, cx)
                        },
                    ))
            })
            .when(self.habilitado, |d| {
                d.cursor_text()
                    .on_key_down(cx.listener(Self::tecla))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|campo, e: &MouseDownEvent, janela, cx| {
                            campo.foco.focus(janela);
                            let i = campo.indice(e.position);
                            campo.mover(i, e.modifiers.shift);
                            if e.click_count >= 2 {
                                let s = &campo.doc.texto;
                                campo.estado.ancora = s[..i]
                                    .rfind(char::is_whitespace)
                                    .map_or(0, |p| p + s[p..].chars().next().unwrap().len_utf8());
                                campo.estado.cursor =
                                    s[i..].find(char::is_whitespace).map_or(s.len(), |p| i + p);
                            }
                            cx.notify();
                        }),
                    )
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::soltar_anexo))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::soltar_anexo))
                    .on_mouse_move(cx.listener(|campo, e: &MouseMoveEvent, janela, cx| {
                        if let Some(arrasto) = campo.arrasto.as_mut() {
                            arrasto.mover(e.position.x);
                            cx.notify();
                            return;
                        }
                        if e.dragging() && campo.foco.is_focused(janela) {
                            campo.mover(campo.indice(e.position), true);
                            cx.notify();
                        }
                    }))
            })
            .children(elementos)
            .when(ativo, |d| {
                d.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, janela, cx| {
                            janela.handle_input(
                                &foco,
                                ElementInputHandler::new(bounds, entidade),
                                cx,
                            );
                            if let Some(retangulo) = layout.cursor(cursor) {
                                janela.paint_quad(fill(retangulo, rgb(0x57cbb0)));
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
            })
    }
}
