use std::path::Path;

use gpui::{
    div, px, rgb, rgba, AppContext, Context, Div, DragMoveEvent, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::{super::componentes::icone, Launcher};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Secao {
    Capturas,
    Atividade,
    Instancias,
    Analises,
}

impl Secao {
    pub(super) const ORDEM_PADRAO: [Self; 4] = [
        Self::Capturas,
        Self::Atividade,
        Self::Instancias,
        Self::Analises,
    ];

    fn titulo(self) -> &'static str {
        match self {
            Self::Capturas => "Capturas favoritas",
            Self::Atividade => "Atividade recente",
            Self::Instancias => "Instâncias",
            Self::Analises => "Análises",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ordem([Secao; 4]);

impl Default for Ordem {
    fn default() -> Self {
        Self(Secao::ORDEM_PADRAO)
    }
}

impl Ordem {
    pub(super) fn secoes(self) -> [Secao; 4] {
        self.0
    }

    fn mover(&mut self, origem: Secao, destino: Secao) {
        let Some(de) = self.0.iter().position(|s| *s == origem) else {
            return;
        };
        let Some(ate) = self.0.iter().position(|s| *s == destino) else {
            return;
        };
        if de < ate {
            self.0[de..=ate].rotate_left(1);
        } else if ate < de {
            self.0[ate..=de].rotate_right(1);
        }
    }

    fn interpretar(json: &str) -> Self {
        serde_json::from_str::<[Secao; 4]>(json)
            .ok()
            .filter(|secoes| {
                Secao::ORDEM_PADRAO
                    .iter()
                    .all(|secao| secoes.contains(secao))
            })
            .map(Self)
            .unwrap_or_default()
    }
}

fn abrir_banco(pasta: &Path) -> Result<Connection, String> {
    std::fs::create_dir_all(pasta).map_err(|erro| erro.to_string())?;
    let banco =
        Connection::open(pasta.join("perfil-gpui.sqlite")).map_err(|erro| erro.to_string())?;
    banco.execute(
        "CREATE TABLE IF NOT EXISTS ordem_secoes (perfil TEXT PRIMARY KEY, ordem TEXT NOT NULL)",
        [],
    ).map_err(|erro| erro.to_string())?;
    Ok(banco)
}

pub(super) fn carregar(perfil: &str) -> Result<Ordem, String> {
    let banco = abrir_banco(&crate::launcher::pasta_dados_launcher())?;
    consultar(&banco, perfil)
}

fn consultar(banco: &Connection, perfil: &str) -> Result<Ordem, String> {
    let json = banco
        .query_row(
            "SELECT ordem FROM ordem_secoes WHERE perfil = ?1",
            [perfil],
            |linha| linha.get::<_, String>(0),
        )
        .optional()
        .map_err(|erro| erro.to_string())?;
    Ok(json.as_deref().map(Ordem::interpretar).unwrap_or_default())
}

pub(super) fn salvar(perfil: &str, ordem: Ordem) -> Result<(), String> {
    let banco = abrir_banco(&crate::launcher::pasta_dados_launcher())?;
    gravar(&banco, perfil, ordem)
}

fn gravar(banco: &Connection, perfil: &str, ordem: Ordem) -> Result<(), String> {
    let json = serde_json::to_string(&ordem.0).map_err(|erro| erro.to_string())?;
    banco
        .execute(
            "INSERT INTO ordem_secoes (perfil, ordem) VALUES (?1, ?2)
         ON CONFLICT(perfil) DO UPDATE SET ordem = excluded.ordem",
            params![perfil, json],
        )
        .map_err(|erro| erro.to_string())?;
    Ok(())
}

struct ArrastoSecao {
    secao: Secao,
    versao: u64,
}

impl Render for ArrastoSecao {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .bg(rgb(0x272727))
            .border_1()
            .border_color(rgba(0xffffff40))
            .text_xs()
            .child(self.secao.titulo())
    }
}

impl Launcher {
    fn mover_secao_perfil(
        &mut self,
        origem: Secao,
        destino: Secao,
        versao: u64,
        cx: &mut Context<Self>,
    ) {
        if self.perfil_tela.versao_edicao != versao {
            return;
        }
        if let Some(edicao) = self
            .perfil_tela
            .edicao
            .as_mut()
            .filter(|edicao| !edicao.salvando)
        {
            edicao.ordem.mover(origem, destino);
            cx.notify();
        }
    }

    pub(super) fn secao_ordenavel(
        &self,
        secao: Secao,
        conteudo: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(edicao) = self.perfil_tela.edicao.as_ref().filter(|e| !e.salvando) else {
            return conteudo;
        };
        let ordem = edicao.ordem.secoes();
        let Some(indice) = ordem.iter().position(|atual| *atual == secao) else {
            return conteudo;
        };
        let versao = self.perfil_tela.versao_edicao;
        div()
            .relative()
            .border_1()
            .border_color(rgba(0x00000000))
            .drag_over::<ArrastoSecao>(|estilo, _, _, _| estilo.border_color(rgb(0x34d399)))
            .on_drag_move(
                cx.listener(move |tela, evento: &DragMoveEvent<ArrastoSecao>, _, cx| {
                    if !evento.bounds.contains(&evento.event.position) {
                        return;
                    }
                    let arrasto = evento.drag(cx);
                    let Some(origem) = ordem.iter().position(|atual| *atual == arrasto.secao)
                    else {
                        return;
                    };
                    let centro = evento.bounds.origin.y + evento.bounds.size.height / 2.;
                    let y = evento.event.position.y;
                    // A seção só muda de posição ao cruzar o centro do destino. Isso evita
                    // repetir a troca quando o conteúdo empurra o destino para o outro lado.
                    if (origem < indice && y >= centro) || (origem > indice && y <= centro) {
                        tela.mover_secao_perfil(arrasto.secao, secao, arrasto.versao, cx);
                    }
                }),
            )
            .child(conteudo)
            .child(
                div()
                    .id(("arrastar-secao-perfil", secao as u32))
                    .absolute()
                    .top_4()
                    .right_4()
                    .rounded(px(4.))
                    .size(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(0x242424))
                    .text_color(rgba(0xffffff90))
                    .cursor_grab()
                    .focusable()
                    .tab_stop(true)
                    .hover(|alca| alca.bg(rgb(0x303030)).text_color(rgb(0xffffff)))
                    .child(icone("gripVertical", 16.))
                    .on_drag(ArrastoSecao { secao, versao }, |arrasto, _, _, cx| {
                        cx.new(|_| ArrastoSecao {
                            secao: arrasto.secao,
                            versao: arrasto.versao,
                        })
                    })
                    .on_key_down(
                        cx.listener(move |tela, evento: &gpui::KeyDownEvent, _, cx| {
                            let destino = match evento.keystroke.key.as_str() {
                                "up" => indice.checked_sub(1).and_then(|i| ordem.get(i)),
                                "down" => ordem.get(indice + 1),
                                _ => None,
                            };
                            if let Some(destino) = destino {
                                tela.mover_secao_perfil(secao, *destino, versao, cx);
                                cx.stop_propagation();
                            }
                        }),
                    ),
            )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn grava_ordem_independente_por_perfil_e_recupera_a_padrao_se_invalida() {
        let pasta = std::env::temp_dir().join(format!("dome-perfil-{}", uuid::Uuid::new_v4()));
        let banco = abrir_banco(&pasta).unwrap();
        let mut ordem = Ordem::default();
        ordem.mover(Secao::Capturas, Secao::Instancias);
        assert_eq!(
            ordem.secoes(),
            [
                Secao::Atividade,
                Secao::Instancias,
                Secao::Capturas,
                Secao::Analises
            ]
        );
        gravar(&banco, "proprio", ordem).unwrap();
        drop(banco);
        let banco = abrir_banco(&pasta).unwrap();
        assert_eq!(consultar(&banco, "proprio").unwrap(), ordem);
        assert_eq!(consultar(&banco, "outro").unwrap(), Ordem::default());
        assert_eq!(
            Ordem::interpretar(r#"["capturas","capturas","instancias","analises"]"#),
            Ordem::default()
        );
        drop(banco);
        std::fs::remove_dir_all(pasta).unwrap();
    }
}
