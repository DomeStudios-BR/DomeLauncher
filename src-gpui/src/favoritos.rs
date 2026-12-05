use std::{collections::BTreeMap, sync::Arc};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::{
    comandos::social_launcher::gerenciar_favoritos_projetos,
    dome_social::{api_publica, ServicoSocial},
    launcher::pasta_dados_launcher,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProjetoFavorito {
    pub id: String,
    pub source: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon_url: String,
    #[serde(default)]
    pub author: String,
    #[serde(default, rename = "type")]
    pub tipo: String,
    #[serde(default)]
    pub slug: String,
    pub downloads: Option<u64>,
}

impl ProjetoFavorito {
    pub fn chave(&self) -> String {
        format!("{}:{}", self.source, self.id)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GrupoFavoritos {
    pub id: String,
    pub nome: String,
    pub recolhido: bool,
    pub favoritos: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Pendente {
    projeto: ProjetoFavorito,
    favoritado: bool,
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Colecao {
    pub favoritos: Vec<ProjetoFavorito>,
    pub grupos: Vec<GrupoFavoritos>,
    pendentes: BTreeMap<String, Pendente>,
    grupos_pendentes: bool,
}

impl Colecao {
    fn alterar(&mut self, projeto: ProjetoFavorito, favoritado: bool, autenticado: bool) {
        let chave = projeto.chave();
        if favoritado {
            if !self.favoritos.iter().any(|atual| atual.chave() == chave) {
                self.favoritos.push(projeto.clone());
            }
        } else {
            self.favoritos.retain(|atual| atual.chave() != chave);
            for grupo in &mut self.grupos {
                let tamanho = grupo.favoritos.len();
                grupo.favoritos.retain(|atual| *atual != chave);
                self.grupos_pendentes |= grupo.favoritos.len() != tamanho && autenticado;
            }
        }
        if autenticado {
            self.pendentes.insert(
                chave,
                Pendente {
                    projeto,
                    favoritado,
                },
            );
        }
    }

    fn importar_visitante(&mut self, visitante: Self) {
        for favorito in visitante.favoritos {
            if self
                .favoritos
                .iter()
                .all(|atual| atual.chave() != favorito.chave())
            {
                self.alterar(favorito, true, true);
            }
        }
        for mut grupo in visitante.grupos {
            if self.grupos.iter().any(|existente| existente.id == grupo.id) {
                grupo.id = uuid::Uuid::new_v4().simple().to_string();
            }
            grupo.favoritos.retain(|chave| {
                !self
                    .grupos
                    .iter()
                    .any(|existente| existente.favoritos.contains(chave))
            });
            self.grupos.push(grupo);
            self.grupos_pendentes = true;
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FavoritoRemoto {
    source: String,
    project_id: String,
    dados: Option<ProjetoFavorito>,
}

impl FavoritoRemoto {
    fn projeto(self) -> ProjetoFavorito {
        if let Some(mut projeto) = self.dados {
            projeto.id = self.project_id;
            projeto.source = self.source;
            return projeto;
        }
        ProjetoFavorito {
            id: self.project_id.clone(),
            source: self.source,
            title: self.project_id.clone(),
            slug: self.project_id,
            tipo: "mod".into(),
            description: String::new(),
            icon_url: String::new(),
            author: String::new(),
            downloads: None,
        }
    }
}

#[derive(Deserialize)]
struct ColecaoRemota {
    favoritos: Vec<FavoritoRemoto>,
    grupos: Vec<GrupoFavoritos>,
}

pub enum Edicao {
    Favorito(ProjetoFavorito, bool),
    CriarGrupo(String),
    AlternarGrupo(String),
    Mover(String, Option<String>),
}

#[derive(Clone, Default)]
pub struct ServicoFavoritos {
    operacao: Arc<Mutex<()>>,
}

impl ServicoFavoritos {
    pub async fn abrir(&self, perfil: Option<String>) -> Result<Colecao, String> {
        let _operacao = self.operacao.lock().await;
        banco(move |conexao| {
            let mut colecao = ler(conexao, perfil.as_deref())?;
            if let Some(perfil) = perfil.as_deref() {
                let visitante = ler(conexao, None)?;
                if !visitante.favoritos.is_empty() || !visitante.grupos.is_empty() {
                    let transacao = conexao.transaction().map_err(erro_banco)?;
                    colecao.importar_visitante(visitante);
                    gravar(&transacao, Some(perfil), &colecao)?;
                    gravar(&transacao, None, &Colecao::default())?;
                    transacao.commit().map_err(erro_banco)?;
                }
            }
            Ok(colecao)
        })
        .await
    }

    pub async fn editar(&self, perfil: Option<String>, edicao: Edicao) -> Result<Colecao, String> {
        let _operacao = self.operacao.lock().await;
        banco(move |conexao| {
            let mut colecao = ler(conexao, perfil.as_deref())?;
            let autenticado = perfil.is_some();
            match edicao {
                Edicao::Favorito(projeto, favoritado) => {
                    colecao.alterar(projeto, favoritado, autenticado)
                }
                Edicao::CriarGrupo(nome) => {
                    if colecao.grupos.len() >= 100 {
                        return Err("Limite de grupos atingido.".into());
                    }
                    if nome.is_empty() || nome.chars().count() > 80 {
                        return Err("Informe um nome de grupo válido.".into());
                    }
                    colecao.grupos.push(GrupoFavoritos {
                        id: uuid::Uuid::new_v4().simple().to_string(),
                        nome,
                        recolhido: false,
                        favoritos: Vec::new(),
                    });
                    colecao.grupos_pendentes |= autenticado;
                }
                Edicao::AlternarGrupo(id) => {
                    if let Some(grupo) = colecao.grupos.iter_mut().find(|grupo| grupo.id == id) {
                        grupo.recolhido = !grupo.recolhido;
                        colecao.grupos_pendentes |= autenticado;
                    }
                }
                Edicao::Mover(chave, id) => {
                    if colecao.favoritos.iter().all(|item| item.chave() != chave) {
                        return Err("O favorito não pertence a esta coleção.".into());
                    }
                    for grupo in &mut colecao.grupos {
                        grupo.favoritos.retain(|atual| *atual != chave);
                    }
                    if let Some(id) = id {
                        let grupo = colecao
                            .grupos
                            .iter_mut()
                            .find(|grupo| grupo.id == id)
                            .ok_or("Este grupo não existe mais.")?;
                        grupo.favoritos.push(chave);
                    }
                    colecao.grupos_pendentes |= autenticado;
                }
            }
            gravar(conexao, perfil.as_deref(), &colecao)?;
            Ok(colecao)
        })
        .await
    }

    pub async fn sincronizar(
        &self,
        social: ServicoSocial,
        perfil: String,
    ) -> Result<Colecao, String> {
        let _operacao = self.operacao.lock().await;
        social.token().await?;
        let chave = perfil.clone();
        let mut colecao = banco(move |conexao| ler(conexao, Some(&chave))).await?;
        for pendente in colecao.pendentes.values() {
            alterar_remoto(&perfil, pendente).await?;
        }

        let resposta = gerenciar_favoritos_projetos(
            api_publica(),
            "listar".into(),
            serde_json::json!({ "perfilId": perfil }),
        )
        .await?;
        let mut remoto: ColecaoRemota = serde_json::from_value(resposta)
            .map_err(|_| "A Dome retornou uma coleção de favoritos inválida.")?;
        if colecao.grupos_pendentes {
            // Preserva grupos remotos inéditos na primeira importação de um visitante.
            let mut usados: std::collections::HashSet<_> = colecao
                .grupos
                .iter()
                .flat_map(|grupo| grupo.favoritos.iter().cloned())
                .collect();
            for mut grupo in remoto.grupos {
                if colecao.grupos.iter().all(|local| local.id != grupo.id) {
                    grupo
                        .favoritos
                        .retain(|referencia| usados.insert(referencia.clone()));
                    colecao.grupos.push(grupo);
                }
            }
            gerenciar_favoritos_projetos(
                api_publica(),
                "grupos".into(),
                serde_json::json!({ "perfilId": perfil, "grupos": colecao.grupos }),
            )
            .await?;
        } else {
            colecao.grupos = std::mem::take(&mut remoto.grupos);
        }
        colecao.favoritos = remoto
            .favoritos
            .into_iter()
            .map(FavoritoRemoto::projeto)
            .collect();
        colecao.pendentes.clear();
        colecao.grupos_pendentes = false;
        banco(move |conexao| {
            gravar(conexao, Some(&perfil), &colecao)?;
            Ok(colecao)
        })
        .await
    }
}

async fn alterar_remoto(perfil: &str, pendente: &Pendente) -> Result<(), String> {
    gerenciar_favoritos_projetos(
        api_publica(),
        "salvar".into(),
        serde_json::json!({
            "perfilId": perfil, "source": pendente.projeto.source,
            "projectId": pendente.projeto.id, "favoritado": pendente.favoritado,
            "dados": pendente.projeto,
        }),
    )
    .await
    .map(|_| ())
}

async fn banco<T: Send + 'static>(
    operacao: impl FnOnce(&mut Connection) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(move || {
        let pasta = pasta_dados_launcher();
        std::fs::create_dir_all(&pasta).map_err(|erro| format!("Não foi possível acessar os favoritos. {erro}"))?;
        let mut conexao = Connection::open(pasta.join("favoritos-gpui.sqlite")).map_err(erro_banco)?;
        conexao.execute(
            "CREATE TABLE IF NOT EXISTS colecoes (perfil TEXT PRIMARY KEY, dados TEXT NOT NULL)", [],
        ).map_err(erro_banco)?;
        operacao(&mut conexao)
    }).await.map_err(|erro| erro.to_string())?
}

fn ler(conexao: &Connection, perfil: Option<&str>) -> Result<Colecao, String> {
    let dados: Option<String> = conexao
        .query_row(
            "SELECT dados FROM colecoes WHERE perfil = ?1",
            [perfil.unwrap_or_default()],
            |linha| linha.get(0),
        )
        .optional()
        .map_err(erro_banco)?;
    dados
        .map(|dados| {
            serde_json::from_str(&dados)
                .map_err(|_| "A coleção local de favoritos está inválida.".into())
        })
        .transpose()
        .map(Option::unwrap_or_default)
}

fn gravar(conexao: &Connection, perfil: Option<&str>, colecao: &Colecao) -> Result<(), String> {
    let dados = serde_json::to_string(colecao).map_err(|erro| erro.to_string())?;
    conexao.execute(
        "INSERT INTO colecoes (perfil, dados) VALUES (?1, ?2) ON CONFLICT(perfil) DO UPDATE SET dados = excluded.dados",
        params![perfil.unwrap_or_default(), dados],
    ).map_err(erro_banco)?;
    Ok(())
}

fn erro_banco(erro: rusqlite::Error) -> String {
    format!("Não foi possível acessar os favoritos. {erro}")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn importar_visitante_preserva_o_grupo_do_perfil_e_marca_apenas_novos_favoritos() {
        let projeto = |id: &str| ProjetoFavorito {
            id: id.to_owned(),
            source: "modrinth".into(),
            title: id.to_owned(),
            description: String::new(),
            icon_url: String::new(),
            author: String::new(),
            tipo: "mod".into(),
            slug: id.to_owned(),
            downloads: None,
        };
        let mut perfil = Colecao {
            favoritos: vec![projeto("existente")],
            grupos: vec![GrupoFavoritos {
                id: "perfil".into(),
                nome: "Meus mods".into(),
                recolhido: false,
                favoritos: vec!["modrinth:existente".into()],
            }],
            ..Colecao::default()
        };
        perfil.importar_visitante(Colecao {
            favoritos: vec![projeto("existente"), projeto("novo")],
            grupos: vec![GrupoFavoritos {
                id: "visitante".into(),
                nome: "Visitante".into(),
                recolhido: false,
                favoritos: vec!["modrinth:existente".into(), "modrinth:novo".into()],
            }],
            ..Colecao::default()
        });

        assert_eq!(perfil.favoritos.len(), 2);
        assert_eq!(perfil.grupos[0].favoritos, ["modrinth:existente"]);
        assert_eq!(perfil.grupos[1].favoritos, ["modrinth:novo"]);
        assert_eq!(
            perfil
                .pendentes
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["modrinth:novo"]
        );
        assert!(perfil.grupos_pendentes);
    }
}
