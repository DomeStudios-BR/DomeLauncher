use super::*;
use crate::interface::rolagem;
use instancias_basicas::ProgressoExclusaoInstancia;
use std::{collections::HashSet, time::Duration};

#[derive(Default)]
pub(in crate::interface) struct Exclusoes {
    pedidos: Vec<Pedido>,
    chave: usize,
}

enum Situacao {
    Aguardando,
    Excluindo(String),
    Concluida,
    Erro(String),
}

struct Pedido {
    chave: usize,
    itens: Vec<(String, String)>,
    indice: usize,
    porcentagem: usize,
    situacao: Situacao,
}

impl Pedido {
    fn pendente(&self) -> bool {
        matches!(self.situacao, Situacao::Aguardando | Situacao::Excluindo(_))
    }
    fn porcentagem(&self, item: u8) -> usize {
        (100 * self.indice + usize::from(item.min(100)) + self.itens.len() / 2) / self.itens.len()
    }
    fn subtitulo(&self) -> String {
        match &self.situacao {
            Situacao::Aguardando => "Aguardando a vez".into(),
            Situacao::Concluida => "Exclusão concluída".into(),
            Situacao::Erro(_) => "Exclusão interrompida".into(),
            Situacao::Excluindo(d) if self.itens.len() > 1 => {
                format!("{} de {} · {d}", self.indice + 1, self.itens.len())
            }
            Situacao::Excluindo(d) => d.clone(),
        }
    }
}

impl Exclusoes {
    pub(in crate::interface) fn em_curso(&self) -> bool {
        self.pedidos.iter().any(Pedido::pendente)
    }

    pub(in crate::interface) fn reservada(&self, id: &str) -> bool {
        self.pedidos
            .iter()
            .any(|p| p.pendente() && p.itens.iter().any(|(i, _)| i == id))
    }
    fn inserir(&mut self, mut itens: Vec<(String, String)>) {
        let mut vistos = HashSet::new();
        itens.retain(|(id, _)| !self.reservada(id) && vistos.insert(id.clone()));
        if itens.is_empty() {
            return;
        }
        self.chave += 1;
        self.pedidos.push(Pedido {
            chave: self.chave,
            itens,
            indice: 0,
            porcentagem: 0,
            situacao: Situacao::Aguardando,
        });
    }
    fn proxima(&mut self) -> Option<(usize, String)> {
        let p = self.pedidos.iter_mut().find(|p| p.pendente())?;
        if !matches!(p.situacao, Situacao::Aguardando) {
            return None;
        }
        p.situacao = Situacao::Excluindo("Preparando exclusão...".into());
        Some((p.chave, p.itens[p.indice].0.clone()))
    }
    pub(in crate::interface) fn atualizar(&mut self, d: ProgressoExclusaoInstancia) -> bool {
        let Some(p) = self
            .pedidos
            .iter_mut()
            .find(|p| matches!(p.situacao, Situacao::Excluindo(_)) && p.itens[p.indice].0 == d.id)
        else {
            return false;
        };
        p.porcentagem = p.porcentagem(d.porcentagem);
        p.situacao = Situacao::Excluindo(match d.etapa.as_str() {
            "preparando" => "Mapeando arquivos...".into(),
            "concluida" => "Finalizando exclusão...".into(),
            _ => format!("{} de {} itens removidos", d.itens_excluidos, d.total_itens),
        });
        true
    }
    fn finalizar_item(&mut self, chave: usize, resultado: Result<(), String>) -> bool {
        let Some(p) = self.pedidos.iter_mut().find(|p| p.chave == chave) else {
            return false;
        };
        if let Err(erro) = resultado {
            p.situacao = Situacao::Erro(erro);
            return false;
        }
        p.porcentagem = p.porcentagem(100);
        p.indice += 1;
        let fim = p.indice == p.itens.len();
        p.situacao = if fim {
            Situacao::Concluida
        } else {
            Situacao::Aguardando
        };
        fim
    }
    fn dispensar(&mut self, chave: usize) {
        self.pedidos.retain(|p| p.chave != chave || p.pendente());
    }
}

impl Launcher {
    pub(super) fn enfileirar_exclusao(
        &mut self,
        itens: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        if self.estado.is_none() {
            return;
        }
        if itens
            .iter()
            .any(|(id, _)| self.preferencias_biblioteca.exportando.contains(id))
        {
            self.mostrar_erro("Aguarde o fim da exportação antes de excluir.", cx);
            return;
        }
        if itens.iter().any(|(id, _)| {
            self.execucoes.get(id) == Some(&true) || self.operacao.as_ref() == Some(id)
        }) {
            self.mostrar_erro("Feche as instâncias em execução antes de excluir.", cx);
            return;
        }
        self.preferencias_biblioteca.selecao = None;
        self.exclusoes.inserir(itens);
        self.processar_exclusoes(cx);
        cx.notify();
    }
    fn processar_exclusoes(&mut self, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let Some((chave, id)) = self.exclusoes.proxima() else {
            return;
        };
        let eventos = self.eventos.clone();
        let ocupada = self.execucoes.get(&id) == Some(&true) || self.operacao.as_ref() == Some(&id);
        let alvo = id.clone();
        let tarefa = self.runtime.spawn(async move {
            if ocupada {
                return Err("Feche a instância em execução antes de excluir.".into());
            }
            instancias_basicas::delete_instance(&estado, eventos, alvo).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa.await.unwrap_or_else(|e| Err(e.to_string()));
            let Ok(concluida) = tela.update(cx, |t, cx| {
                if resultado.is_ok() {
                    let pagina = Pagina::Instancia(id.clone());
                    if t.selecionada.as_ref() == Some(&id) {
                        t.selecionada = None;
                    }
                    if t.pagina == pagina {
                        t.navegar(Pagina::Inicio, cx);
                    }
                    t.anteriores.retain(|p| p != &pagina);
                    t.proximas.retain(|p| p != &pagina);
                    t.instancias.retain(|i| i.id != id);
                }
                let concluida = t.exclusoes.finalizar_item(chave, resultado);
                t.processar_exclusoes(cx);
                if !t.exclusoes.pedidos.iter().any(Pedido::pendente) {
                    t.recarregar_instancias(cx)
                }
                cx.notify();
                concluida
            }) else {
                return;
            };
            if concluida {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                let _ = tela.update(cx, |t, cx| {
                    t.exclusoes.dispensar(chave);
                    cx.notify()
                });
            }
        })
        .detach();
    }

    pub(in crate::interface) fn andamento_exclusoes(
        &self,
        altura: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        if self.exclusoes.pedidos.is_empty() {
            return None;
        }
        let lista = div()
            .max_h(altura * 0.5)
            .flex()
            .flex_col()
            .gap_2()
            .children(self.exclusoes.pedidos.iter().map(|p| cartao(p, cx)));
        Some(
            div()
                .absolute()
                .right_4()
                .top(px(80.))
                .w(px(320.))
                .child(rolagem::suave("fila-exclusoes", lista)),
        )
    }
}

fn cartao(p: &Pedido, cx: &mut Context<Launcher>) -> gpui::Div {
    let chave = p.chave;
    let titulo = if p.itens.len() == 1 {
        p.itens[0].1.clone()
    } else {
        format!("{} instâncias", p.itens.len())
    };
    let (rotulo, simbolo, cor, erro) = match &p.situacao {
        Situacao::Erro(e) => ("FALHA AO APAGAR", "alerta", 0xfca5a5ff, Some(e.clone())),
        Situacao::Concluida => ("APAGADA", "checagem", 0x6ee7b7ff, None),
        _ => ("APAGANDO", "carregando", 0xffffff99, None),
    };
    let falhou = erro.is_some();
    let cabecalho = div()
        .flex()
        .items_start()
        .gap(px(10.))
        .child(
            div()
                .mt(px(2.))
                .size(px(28.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(if falhou { 0xf871711a } else { 0xffffff0d }))
                .text_color(rgba(cor))
                .child(icone(simbolo, 15.)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_size(px(10.))
                        .font_weight(FontWeight::BLACK)
                        .text_color(rgba(0xffffffbf))
                        .child(div().text_color(rgb(0xfca5a5)).child(icone("lixeira", 11.)))
                        .child(rotulo),
                )
                .child(
                    div()
                        .mt(px(2.))
                        .text_ellipsis()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .child(titulo),
                ),
        )
        .when(p.pendente(), |d| {
            d.child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BLACK)
                    .text_color(rgb(0xfca5a5))
                    .child(format!("{}%", p.porcentagem)),
            )
        })
        .when(!p.pendente(), |d| {
            d.child(
                div()
                    .id(("dispensar-exclusao", chave))
                    .p_1()
                    .cursor_pointer()
                    .text_color(rgba(0xffffff59))
                    .hover(|s| s.text_color(rgb(0xffffff)))
                    .child(icone("fechar", 14.))
                    .on_click(cx.listener(move |t, _, _, cx| {
                        t.exclusoes.dispensar(chave);
                        cx.notify()
                    })),
            )
        });
    div()
        .occlude()
        .flex_shrink_0()
        .p_3()
        .border_1()
        .border_color(rgba(if falhou { 0xf8717159 } else { 0xffffff26 }))
        .bg(rgb(0x151516))
        .shadow_xl()
        .child(cabecalho)
        .child(
            div()
                .mt_2()
                .text_size(px(10.))
                .text_color(rgba(if falhou { 0xfecacab3 } else { 0xffffff66 }))
                .child(p.subtitulo()),
        )
        .when_some(erro, |d, e| {
            d.child(
                div()
                    .mt_1()
                    .text_size(px(10.))
                    .text_color(rgba(0xfee2e28c))
                    .child(e),
            )
        })
        .when(p.pendente(), |d| {
            d.child(div().mt(px(10.)).h(px(6.)).bg(rgba(0x00000080)).child(
                crate::interface::animacoes::Progresso {
                    id: ("progresso-exclusao", p.chave).into(),
                    fracao: p.porcentagem as f32 / 100.,
                    duracao: 0.18,
                    cor: rgb(0xf87171),
                },
            ))
        })
}

#[cfg(test)]
mod testes {
    use super::*;
    fn item(id: &str) -> (String, String) {
        (id.to_owned(), format!("Pacote {id}"))
    }

    #[test]
    fn serializa_pedidos_e_libera_reservas_apos_falha() {
        let mut fila = Exclusoes::default();
        fila.inserir(vec![item("a"), item("b"), item("a")]);
        fila.inserir(vec![item("b"), item("c")]);
        assert_eq!(fila.pedidos[0].itens.len(), 2);
        assert_eq!(fila.pedidos[1].itens, vec![item("c")]);
        assert_eq!(fila.proxima(), Some((1, "a".into())));
        fila.dispensar(1);
        assert!(fila.proxima().is_none());
        assert!(!fila.finalizar_item(1, Err("falhou".into())));
        assert!(!fila.reservada("b"));
        assert_eq!(fila.proxima(), Some((2, "c".into())));
        assert_eq!(fila.pedidos[0].subtitulo(), "Exclusão interrompida");
        fila.dispensar(1);
        assert_eq!(fila.pedidos.len(), 1);
    }

    #[test]
    fn agrega_progresso_e_ignora_eventos_atrasados() {
        let mut fila = Exclusoes::default();
        fila.inserir(vec![item("a"), item("b"), item("c")]);
        fila.proxima();
        let evento = |id: &str| {
            serde_json::from_value(serde_json::json!({
                "id":id,"etapa":"excluindo","itensExcluidos":3,"totalItens":4,"porcentagem":75
            }))
            .unwrap()
        };
        assert!(fila.atualizar(evento("a")));
        assert_eq!(fila.pedidos[0].porcentagem, 25);
        assert!(!fila.finalizar_item(1, Ok(())));
        assert_eq!(fila.proxima(), Some((1, "b".into())));
        assert!(!fila.atualizar(evento("a")));
        assert!(fila.atualizar(evento("b")));
        assert_eq!(fila.pedidos[0].porcentagem, 58);
        assert_eq!(
            fila.pedidos[0].subtitulo(),
            "2 de 3 · 3 de 4 itens removidos"
        );
        fila.finalizar_item(1, Ok(()));
        fila.proxima();
        assert!(fila.finalizar_item(1, Ok(())));
        assert!(!fila.atualizar(evento("c")));
        assert_eq!(fila.pedidos[0].porcentagem, 100);
        assert!(fila.proxima().is_none());
    }
}
