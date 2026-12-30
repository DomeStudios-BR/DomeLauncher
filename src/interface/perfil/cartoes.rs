use super::*;
use api::InstanciaPublicaPerfilLauncherApi as Instancia;

fn data(valor: &str) -> String {
    use chrono::Datelike;
    let Ok(data) = chrono::DateTime::parse_from_rfc3339(valor) else {
        return valor.to_owned();
    };
    let data = data.with_timezone(&chrono::Local);
    let mes = [
        "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
    ][data.month0() as usize];
    format!("{} de {mes}., {}", data.format("%d"), data.format("%H:%M"))
}
fn horas(h: f64) -> String {
    format!("{h:.1}").trim_end_matches(".0").replace('.', ",")
}
fn linha() -> Div {
    div().flex().items_center().justify_between()
}
fn detalhe() -> Div {
    div().text_size(px(11.)).text_color(rgb(0xa7a7a3))
}
fn nome(texto: String) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(FontWeight::BOLD)
        .truncate()
        .child(texto)
}
impl Launcher {
    pub(super) fn link_perfil(
        &self,
        id: &'static str,
        texto: impl Into<gpui::SharedString>,
    ) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(5.))
            .text_color(rgb(0xaaaaaa))
            .text_size(px(11.))
            .cursor_pointer()
            .hover(|s| s.text_color(rgb(0xffffff)))
            .child(texto.into())
            .child(div().text_color(self.acento().normal()).child("→"))
    }
    fn imagem_jogo(&self, i: &Instancia) -> gpui::Img {
        let cache = i
            .icone_url
            .as_ref()
            .and_then(|url| self.icones.get(url))
            .cloned();
        imagem_opcional(cache, i.icone_url.as_deref(), "grass-block.png")
    }
    fn cartao_jogo(
        &self,
        i: &Instancia,
        grupo: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let id = i.id.clone();
        div()
            .id(gpui::SharedString::from(format!("{grupo}-{id}")))
            .flex()
            .min_w_0()
            .border_1()
            .border_color(rgb(0x282828))
            .bg(rgb(0x141414))
            .when(
                self.pagina == Pagina::Perfil(None)
                    && self.instancias.iter().any(|local| local.id == id),
                |d| {
                    d.cursor_pointer()
                        .hover(|s| s.border_color(rgb(0x454545)))
                        .on_click(cx.listener(move |t, _, _, cx| {
                            t.navegar(Pagina::Instancia(id.clone()), cx)
                        }))
                },
            )
    }
    pub(super) fn atividade_perfil(
        &self,
        dados: &PerfilSocialLauncherApi,
        cx: &mut Context<Self>,
    ) -> Div {
        let locais;
        let lista = if self.pagina == Pagina::Perfil(None) {
            let mut jogadas = self
                .instancias
                .iter()
                .filter(|i| i.last_played.is_some())
                .collect::<Vec<_>>();
            jogadas.sort_by(|a, b| b.last_played.cmp(&a.last_played));
            locais = jogadas
                .into_iter()
                .take(3)
                .map(edicao::instancia_publica)
                .collect::<Vec<_>>();
            &locais
        } else {
            &dados.instancias_recentes
        };
        let metrica = |valor: String, rotulo: &'static str| {
            div()
                .min_w_0()
                .child(nome(valor))
                .child(detalhe().child(rotulo))
        };
        cartao()
            .child(
                linha()
                    .child(titulo("ÚLTIMAS 2 SEMANAS", "Atividade recente"))
                    .child(detalhe().mr(px(20.)).child(format!(
                        "{} horas registradas",
                        horas(lista.iter().map(|i| i.horas_jogadas).sum())
                    ))),
            )
            .when(lista.is_empty(), |d| {
                d.child(vazio(
                    "Nenhuma atividade recente",
                    "As instâncias jogadas aparecerão aqui.",
                ))
            })
            .children(lista.iter().map(|i| {
                self.cartao_jogo(i, "atividade", cx)
                    .child(
                        div()
                            .w(px(176.))
                            .min_h(px(172.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(rgb(0x1d1d1d))
                            .child(
                                self.imagem_jogo(i)
                                    .size(px(92.))
                                    .object_fit(ObjectFit::Contain),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .p(px(18.))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .font_family("Minecraft Seven")
                                    .text_color(rgb(0x61d48e))
                                    .text_size(px(9.))
                                    .child(i.carregador.to_uppercase()),
                            )
                            .child(nome(i.nome.clone()))
                            .child(detalhe().child(format!(
                                "Jogou Minecraft {} usando {}.",
                                i.versao, i.carregador
                            )))
                            .child(
                                linha()
                                    .gap(px(10.))
                                    .border_t_1()
                                    .border_color(rgb(0x282828))
                                    .pt(px(10.))
                                    .child(metrica(
                                        format!("{} h", horas(i.horas_jogadas)),
                                        "horas jogadas",
                                    ))
                                    .child(metrica(
                                        data(
                                            i.ultima_vez.as_deref().unwrap_or("Data desconhecida"),
                                        ),
                                        "última vez",
                                    ))
                                    .child(metrica(i.versao.clone(), "versão")),
                            ),
                    )
            }))
    }
    pub(super) fn favoritas_perfil(
        &self,
        dados: &PerfilSocialLauncherApi,
        compacto: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let proprio = self.pagina == Pagina::Perfil(None);
        cartao()
            .child(
                linha()
                    .child(titulo("COLEÇÃO CURADA", "Instâncias favoritas"))
                    .when(proprio, |d| {
                        d.child(
                            self.link_perfil("biblioteca-perfil", "Biblioteca")
                                .on_click(cx.listener(|t, _, _, cx| t.navegar(Pagina::Inicio, cx))),
                        )
                    }),
            )
            .when(dados.instancias_favoritas.is_empty(), |d| {
                d.child(vazio(
                    "Nenhuma instância favorita",
                    "Escolha até três instâncias ao editar o perfil.",
                ))
            })
            .child(
                div()
                    .flex()
                    .gap(px(9.))
                    .when(compacto, |d| d.flex_col())
                    .children(dados.instancias_favoritas.iter().take(3).map(|publicada| {
                        let local = self
                            .instancias
                            .iter()
                            .find(|i| proprio && i.id == publicada.id)
                            .map(edicao::instancia_publica);
                        let i = local.as_ref().unwrap_or(publicada);
                        self.cartao_jogo(i, "favorita", cx)
                            .relative()
                            .when(!compacto, |d| d.w(gpui::relative(1. / 3.)))
                            .items_center()
                            .px(px(12.))
                            .py(px(15.))
                            .gap(px(12.))
                            .child(
                                self.imagem_jogo(i)
                                    .size(px(48.))
                                    .flex_none()
                                    .object_fit(ObjectFit::Contain),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .child(nome(i.nome.clone()))
                                    .child(
                                        detalhe()
                                            .truncate()
                                            .child(format!("{} · {}", i.carregador, i.versao)),
                                    )
                                    .child(
                                        detalhe()
                                            .child(format!("{} horas", horas(i.horas_jogadas))),
                                    ),
                            )
                            .child(
                                pixel("MC", 9.)
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .text_color(rgb(0x61d48e)),
                            )
                            .child(div().text_color(self.acento().normal()).child("♥"))
                    })),
            )
    }
    pub(super) fn analises_perfil(&self, cx: &mut Context<Self>) -> Div {
        let lista = &self.perfil_tela.analises;
        let rotulo = if lista.len() == 1 {
            "análise"
        } else {
            "análises"
        };
        let link = self
            .link_perfil("ver-analises", format!("Ver {} {rotulo}", lista.len()))
            .when(self.perfil_tela.edicao.is_some(), |d| d.mr(px(32.)))
            .on_click(cx.listener(|t, _, _, cx| {
                t.ir_para_secao(Aba::Analises);
                cx.notify()
            }));
        let cabecalho = linha()
            .child(titulo("OPINIÕES PUBLICADAS", "Análises"))
            .child(link);
        cartao().child(cabecalho)
            .when(lista.is_empty(),|d|d.child(vazio("Nenhuma análise publicada","Clique com o botão direito em uma instância de modpack para escrever sua primeira análise.")))
            .children(lista.iter().map(analise))
    }
    pub(super) fn comentarios_perfil(&self, cx: &mut Context<Self>) -> Div {
        let painel = &self.perfil_tela;
        cartao()
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(8.))
                    .child(titulo("MURAL DO PERFIL", "Comentários"))
                    .child(detalhe().child(painel.comentarios.len().to_string())),
            )
            .child(
                linha()
                    .gap(px(10.))
                    .p(px(12.))
                    .border_1()
                    .border_color(rgb(0x2b2b2b))
                    .bg(rgb(0x141414))
                    .children(self.social_dome.perfil.as_ref().map(|p| {
                        foto(
                            p.avatar_perfil_url
                                .as_deref()
                                .or(self.avatar_social_url(p, true, 64).as_deref()),
                            &p.nome_social,
                        )
                        .size(px(40.))
                    }))
                    .child(div().flex_1().min_w_0().child(Input::new(&painel.entrada)))
                    .child(
                        self.primario_perfil("comentar-perfil", "Publicar")
                            .on_click(cx.listener(|t, _, j, cx| t.comentar_perfil(j, cx))),
                    ),
            )
            .when(painel.comentarios.is_empty(), |d| {
                d.child(vazio("Nenhum comentário ainda.", ""))
            })
            .children(painel.comentarios.iter().map(|c| {
                div()
                    .flex()
                    .gap(px(12.))
                    .border_b_1()
                    .border_color(rgb(0x282828))
                    .pb(px(14.))
                    .child(foto(c.autor_avatar_url.as_deref(), &c.autor_nome).size(px(40.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(nome(c.autor_nome.clone()))
                                    .children(
                                        c.emblema_destaque
                                            .as_ref()
                                            .and_then(|e| imagem_publica(&e.imagem_url))
                                            .map(|i| i.size(px(16.))),
                                    )
                                    .child(detalhe().child(data(&c.criado_em))),
                            )
                            .child(detalhe().mt(px(4.)).child(c.conteudo.clone())),
                    )
            }))
    }
}

fn analise(a: &serde_json::Value) -> Div {
    let (recomendacao, cor) = if a["recomendado"].as_bool().unwrap_or(false) {
        ("◆ RECOMENDADO", 0x61d48e)
    } else {
        ("◆ NÃO RECOMENDADO", 0xf59e59)
    };
    let capa = imagem_opcional(None, a["projectIcon"].as_str(), "campfire.png")
        .size(px(56.))
        .object_fit(ObjectFit::Contain);
    let projeto = a["projectNome"]
        .as_str()
        .or(a["projetoNome"].as_str())
        .unwrap_or("Análise");
    let publicada = data(a["criadoEm"].as_str().unwrap_or_default());
    let total = a["totalCurtidas"].as_u64().unwrap_or(0);
    let curtidas = if total == 1 {
        "pessoa achou útil"
    } else {
        "pessoas acharam útil"
    };
    let cabecalho = linha()
        .child(detalhe().text_color(rgb(cor)).child(recomendacao))
        .children(
            a["horasRegistradas"]
                .as_f64()
                .map(|h| detalhe().child(format!("{} h registradas", horas(h)))),
        );
    let corpo = div()
        .flex_1()
        .min_w_0()
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(cabecalho)
        .child(nome(projeto.to_owned()))
        .child(detalhe().child(format!("“{}”", a["conteudo"].as_str().unwrap_or_default())))
        .child(
            detalhe()
                .text_size(px(9.))
                .child(format!("Publicada em {publicada} · {total} {curtidas}")),
        );
    div()
        .flex()
        .border_1()
        .border_color(rgb(0x292929))
        .bg(rgb(0x141414))
        .child(
            div()
                .w(px(100.))
                .min_h(px(142.))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x1d1d1d))
                .child(capa),
        )
        .child(corpo)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn horas_no_perfil_seguem_formato_brasileiro() {
        assert_eq!(horas(0.), "0");
        assert_eq!(horas(2.54), "2,5");
        assert_eq!(horas(3.99), "4");
    }
}
