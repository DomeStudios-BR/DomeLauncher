use super::*;
use crate::comandos::social_launcher::gerenciar_favoritos_projetos;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contagem {
    source: String,
    project_id: String,
    total: u64,
    favoritado_por_mim: bool,
}

impl Contagem {
    // O voto deste perfil vem da coleção local, inclusive durante a sincronização.
    fn outros(&self) -> u64 {
        self.total
            .saturating_sub(u64::from(self.favoritado_por_mim))
    }
}

impl Resultado {
    pub(super) fn variantes(&self) -> impl Iterator<Item = &ProjetoFavorito> {
        std::iter::once(&self.projeto).chain(&self.outras_fontes)
    }

    pub(super) fn total_favoritos(
        &self,
        contagens: &HashMap<String, u64>,
        locais: &[ProjetoFavorito],
    ) -> u64 {
        self.variantes().fold(self.seguidores, |total, p| {
            let marcado = locais.iter().any(|f| f.source == p.source && f.id == p.id);
            total
                .saturating_add(contagens.get(&p.chave()).copied().unwrap_or_default())
                .saturating_add(u64::from(marcado))
        })
    }
}

impl Launcher {
    pub(in crate::interface) fn atualizar_contagens_explorar(&mut self, cx: &mut Context<Self>) {
        let explorar = &mut self.explorar;
        explorar.revisao_contagens += 1;
        explorar.contagens.clear();
        explorar.pendentes.clear();
        if self.pagina == Pagina::Explorar && explorar.tem_catalogo_projetos() {
            self.consultar_contagens_explorar(cx);
        }
    }

    pub(super) fn consultar_contagens_explorar(&mut self, cx: &mut Context<Self>) {
        let e = &mut self.explorar;
        let revisao = e.revisao_contagens;
        let projetos: Vec<_> = e
            .resultados
            .iter()
            .flat_map(Resultado::variantes)
            .filter_map(|p| {
                let chave = p.chave();
                if e.contagens.contains_key(&chave) || !e.pendentes.insert(chave.clone()) {
                    return None;
                }
                Some((
                    chave,
                    serde_json::json!({"source":p.source,"projectId":p.id}),
                ))
            })
            .collect();
        for lote in projetos.chunks(150) {
            let chaves: Vec<_> = lote.iter().map(|(k, _)| k.clone()).collect();
            let dados =
                serde_json::json!({"projetos": lote.iter().map(|(_,p)|p).collect::<Vec<_>>()});
            let tarefa = self.runtime.spawn(async move {
                let resposta =
                    gerenciar_favoritos_projetos(api_publica(), "contagens".into(), dados)
                        .await
                        .ok()?;
                serde_json::from_value::<Vec<Contagem>>(resposta).ok()
            });
            cx.spawn(async move |tela, cx| {
                let resposta = tarefa.await.ok().flatten();
                let _ = tela.update(cx, |t, cx| {
                    let e = &mut t.explorar;
                    if e.revisao_contagens != revisao {
                        return;
                    }
                    for chave in chaves {
                        e.pendentes.remove(&chave);
                    }
                    if let Some(contagens) = resposta {
                        for c in contagens {
                            e.contagens
                                .insert(format!("{}:{}", c.source, c.project_id), c.outros());
                        }
                        if t.pagina == Pagina::Explorar {
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn soma_fontes_e_substitui_voto_remoto_pelo_local() {
        let projeto = |source: &str| {
            serde_json::from_value(serde_json::json!({"id":"1","source":source})).unwrap()
        };
        let r = Resultado {
            novo: false,
            projeto: projeto("modrinth"),
            outras_fontes: vec![projeto("curseforge")],
            seguidores: 37,
            lancamento: None,
        };
        let c:Contagem = serde_json::from_value(serde_json::json!({"source":"modrinth","projectId":"1","total":5,"favoritadoPorMim":true})).unwrap();
        let contagens = HashMap::from([
            ("modrinth:1".into(), c.outros()),
            ("curseforge:1".into(), 2),
        ]);
        assert_eq!(r.total_favoritos(&contagens, &[projeto("modrinth")]), 44);
        assert_eq!(r.total_favoritos(&contagens, &[]), 43);
        assert_eq!(r.total_favoritos(&contagens, &[projeto("curseforge")]), 44);
        assert_eq!(
            r.total_favoritos(&HashMap::new(), &[projeto("modrinth")]),
            38
        );
    }
}
