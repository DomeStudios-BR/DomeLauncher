use std::path::{Path, PathBuf};

use gpui::{
    div, linear_color_stop, linear_gradient, px, rgb, rgba, Context, Div, InteractiveElement,
    ParentElement, StatefulInteractiveElement, Styled, Window,
};
use gpui_component::text::TextView;

use super::{
    componentes::{icone, painel, texto_minecraft},
    rolagem, Launcher,
};

const PADRAO: &str = "Melhorias gerais e correções para deixar sua experiência mais estável.";

pub(super) struct Novidades {
    arquivo: PathBuf,
    html: gpui::SharedString,
}

fn descricao(notas: &str) -> &str {
    let texto = notas.trim();
    let (titulo, corpo) = texto.split_once('\n').unwrap_or((texto, ""));
    let commit = regex::Regex::new(r"(?i)^(release|feat|fix|perf|refactor|style|docs|build|ci|chore|test|revert)(\([^)]*\))?!?:\s+").unwrap();
    let texto = if commit.is_match(titulo.trim()) {
        corpo.trim()
    } else {
        texto
    };
    if texto.is_empty() {
        PADRAO
    } else {
        texto
    }
}

fn caminho(pasta: &Path, versao: &str) -> PathBuf {
    pasta.join(format!("novidades-gpui-{versao}.md"))
}

impl Novidades {
    // O NSIS pode encerrar o processo dentro de install(). Só a versão de destino
    // lê este arquivo, mesmo se o usuário reabrir o executável antigo.
    pub(super) fn preparar(versao: &str, notas: Option<&str>) -> std::io::Result<PathBuf> {
        let pasta = crate::launcher::pasta_dados_launcher();
        std::fs::create_dir_all(&pasta)?;
        let arquivo = caminho(&pasta, versao);
        std::fs::write(&arquivo, notas.unwrap_or_default())?;
        Ok(arquivo)
    }

    pub(super) fn carregar() -> Option<Self> {
        Self::ler(
            &crate::launcher::pasta_dados_launcher(),
            env!("CARGO_PKG_VERSION"),
        )
    }

    fn ler(pasta: &Path, versao: &str) -> Option<Self> {
        let arquivo = caminho(pasta, versao);
        let notas = std::fs::read_to_string(&arquivo).ok()?;
        let html = markdown::to_html_with_options(descricao(&notas), &markdown::Options::gfm())
            .unwrap_or_else(|_| PADRAO.into());
        // As notas são informativas. Não abra links nem carregue mídia externa.
        let html = regex::Regex::new(r#"<img [^>]*>|<a [^>]*>|</a>"#)
            .unwrap()
            .replace_all(&html, "")
            .into_owned()
            .into();
        Some(Self { arquivo, html })
    }
}

impl Launcher {
    pub(super) fn fechar_novidades(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(notas) = self.novidades.take() else {
            return false;
        };
        let _ = std::fs::remove_file(notas.arquivo);
        cx.notify();
        true
    }

    pub(super) fn modal_novidades(
        &self,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let notas = self.novidades.as_ref()?;
        let altura = (janela.viewport_size().height * 0.82).min(px(720.));
        let fechar = cx.listener(|t, _: &gpui::ClickEvent, _, cx| {
            t.fechar_novidades(cx);
        });
        let cabecalho = div()
            .relative()
            .flex_none()
            .px_7()
            .py_6()
            .pr_16()
            .border_b_1()
            .border_color(rgba(0xffffff1a))
            .bg(linear_gradient(
                120.,
                linear_color_stop(rgb(0x14251d), 0.),
                linear_color_stop(rgb(0x151515), 0.58),
            ))
            .child(
                div()
                    .mb_2()
                    .text_size(px(10.))
                    .text_color(rgb(0x6ee7b7))
                    .child(concat!(
                        "ATUALIZAÇÃO CONCLUÍDA · v",
                        env!("CARGO_PKG_VERSION")
                    )),
            )
            .child(texto_minecraft("O que há de novo!", 30.).line_height(px(36.)))
            .child(
                div()
                    .id("fechar-novidades")
                    .absolute()
                    .right_5()
                    .top_5()
                    .size(px(36.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(rgba(0xffffff26))
                    .bg(rgba(0x00000040))
                    .text_color(rgba(0xffffffb3))
                    .cursor_pointer()
                    .hover(|d| d.border_color(rgba(0xffffff4d)).text_color(rgb(0xffffff)))
                    .child(icone("fechar", 16.))
                    .on_click(fechar),
            );
        let corpo = rolagem::suave(
            "novidades-versao",
            div().flex_1().min_h_0().child(
                div()
                    .px_7()
                    .py_6()
                    .w_full()
                    .text_sm()
                    .line_height(px(28.))
                    .text_color(rgba(0xffffffbf))
                    .child(
                        TextView::html("notas-launcher", notas.html.clone(), janela, cx)
                            .selectable(true)
                            .w_full(),
                    ),
            ),
        )
        .com_indicador(rgb(0x34d399));
        let rodape = div()
            .flex_none()
            .flex()
            .justify_end()
            .px_7()
            .py_4()
            .border_t_1()
            .border_color(rgba(0xffffff1a))
            .bg(rgb(0x151515))
            .child(
                div()
                    .id("jogar-novidades")
                    .cursor_pointer()
                    .border_1()
                    .border_color(rgba(0x6ee7b799))
                    .bg(rgb(0x34d399))
                    .hover(|d| d.bg(rgb(0x6ee7b7)))
                    .px_5()
                    .py_2()
                    .text_color(rgb(0x07120a))
                    .child(texto_minecraft("COMEÇAR A JOGAR", 12.))
                    .on_click(cx.listener(|t, _, _, cx| {
                        t.fechar_novidades(cx);
                    })),
            );
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x000000cc))
                .p_5()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    painel()
                        .w_full()
                        .max_w(px(672.))
                        .h(altura)
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .bg(rgb(0x111111))
                        .border_color(rgba(0x6ee7b759))
                        .shadow_2xl()
                        .child(cabecalho)
                        .child(corpo)
                        .child(rodape),
                ),
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn remove_so_o_titulo_convencional() {
        assert_eq!(descricao("feat(ui)!: novo\r\n\r\n## Notas"), "## Notas");
        assert_eq!(descricao("Release: versão"), PADRAO);
        assert_eq!(descricao("  "), PADRAO);
        assert_eq!(descricao("Notas: versão\n* item"), "Notas: versão\n* item");
    }
    #[test]
    fn notas_pertencem_a_versao_instalada() {
        let pasta = tempfile::tempdir().unwrap();
        let p = pasta.path();
        std::fs::write(caminho(p,"2.0.0"),"## Título\n\n* **Item** [link](https://example.org) ![foto](https://example.org/a.png)").unwrap();
        assert!(Novidades::ler(p, "1.0.0").is_none());
        let n = Novidades::ler(p, "2.0.0").unwrap();
        assert!(n.html.contains("<strong>Item</strong>"));
        assert!(!n.html.contains("example.org"));
        std::fs::remove_file(n.arquivo).unwrap();
        assert!(Novidades::ler(p, "2.0.0").is_none());
    }
}
