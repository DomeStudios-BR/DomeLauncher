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
    #[serde(default)]
    grupos_excluidos: Vec<String>,
}

pub const PADRAO: &str = "sem_grupo";

impl Colecao {
    pub fn organizar(&mut self) {
        use std::collections::HashSet;
        let mut livres: HashSet<_> = self.favoritos.iter().map(ProjetoFavorito::chave).collect();
        for grupo in self.grupos.iter_mut().filter(|g| g.id != PADRAO) {
            grupo.favoritos.retain(|chave| livres.remove(chave));
        }
        if !self.grupos.iter().any(|g| g.id == PADRAO) {
            self.grupos.insert(
                0,
                GrupoFavoritos {
                    id: PADRAO.into(),
                    nome: "Favoritos".into(),
                    recolhido: false,
                    favoritos: vec![],
                },
            );
        }
        let padrao = self.grupos.iter_mut().find(|g| g.id == PADRAO).unwrap();
        padrao.favoritos.retain(|chave| livres.remove(chave));
        padrao.favoritos.extend(
            self.favoritos
                .iter()
                .map(ProjetoFavorito::chave)
                .filter(|chave| livres.remove(chave)),
        );
    }

    fn editar(&mut self, edicao: Edicao, autenticado: bool) -> Result<(), String> {
        if let Edicao::Favorito(projeto, marcado) = edicao {
            self.alterar(projeto, marcado, autenticado);
            return Ok(());
        }
        self.organizar();
        let indice = |id: &str| {
            self.grupos
                .iter()
                .position(|g| g.id == id)
                .ok_or("Este grupo não existe mais.")
        };
        let validar = |nome: String| {
            let nome = nome.trim();
            if nome.is_empty() || nome.encode_utf16().count() > 80 {
                Err("Informe um nome de grupo válido.")
            } else {
                Ok(nome.to_owned())
            }
        };
        match edicao {
            Edicao::Favorito(..) => unreachable!(),
            Edicao::CriarGrupo(nome) => {
                if self.grupos.len() >= 100 {
                    return Err("Limite de grupos atingido.".into());
                }
                self.grupos.push(GrupoFavoritos {
                    id: uuid::Uuid::new_v4().simple().to_string(),
                    nome: validar(nome)?,
                    recolhido: false,
                    favoritos: vec![],
                });
            }
            Edicao::Renomear(id, nome) => {
                let i = indice(&id)?;
                self.grupos[i].nome = validar(nome)?;
            }
            Edicao::AlternarGrupo(id) => {
                let i = indice(&id)?;
                self.grupos[i].recolhido = !self.grupos[i].recolhido;
            }
            Edicao::ExcluirGrupo(id) => {
                if self.grupos.len() == 1 {
                    return Err("Mantenha pelo menos um grupo.".into());
                }
                let removido = self.grupos.remove(indice(&id)?);
                let destino = &mut self.grupos[0];
                destino.favoritos.extend(removido.favoritos);
                let excluido = if id == PADRAO {
                    std::mem::replace(&mut destino.id, PADRAO.into())
                } else {
                    id
                };
                if autenticado {
                    self.grupos_excluidos.push(excluido);
                }
            }
            Edicao::OrdenarGrupo(id, destino) => {
                let (de, para) = (indice(&id)?, indice(&destino)?);
                let grupo = self.grupos.remove(de);
                self.grupos.insert(para, grupo);
            }
            Edicao::Mover(chave, id, antes) => {
                let i = indice(&id)?;
                if !self.favoritos.iter().any(|item| item.chave() == chave) {
                    return Err("O favorito não pertence a esta coleção.".into());
                }
                if antes.as_ref() == Some(&chave) {
                    return Ok(());
                }
                for g in &mut self.grupos {
                    g.favoritos.retain(|c| c != &chave);
                }
                let grupo = &mut self.grupos[i];
                let pos = grupo
                    .favoritos
                    .iter()
                    .position(|c| Some(c) == antes.as_ref())
                    .unwrap_or(grupo.favoritos.len());
                grupo.favoritos.insert(pos, chave);
                grupo.recolhido = false;
            }
        }
        self.grupos_pendentes |= autenticado;
        Ok(())
    }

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

    fn incorporar_grupos(&mut self, remotos: Vec<GrupoFavoritos>) {
        // Preserva grupos remotos inéditos na primeira importação de um visitante.
        let mut usados: std::collections::HashSet<_> = self
            .grupos
            .iter()
            .flat_map(|grupo| grupo.favoritos.iter().cloned())
            .collect();
        for mut grupo in remotos {
            if !self.grupos_excluidos.contains(&grupo.id)
                && self.grupos.iter().all(|local| local.id != grupo.id)
            {
                grupo
                    .favoritos
                    .retain(|referencia| usados.insert(referencia.clone()));
                self.grupos.push(grupo);
            }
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
    Renomear(String, String),
    ExcluirGrupo(String),
    OrdenarGrupo(String, String),
    Mover(String, String, Option<String>),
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
            colecao.editar(edicao, perfil.is_some())?;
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
            colecao.incorporar_grupos(remoto.grupos);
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
        colecao.grupos_excluidos.clear();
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

    fn colecao_teste() -> Colecao {
        serde_json::from_str(
            r#"{
            "favoritos":[{"source":"modrinth","id":"a"},{"source":"dome","id":"b"}],
            "grupos":[{"id":"mods","nome":"Mods","recolhido":false,"favoritos":["modrinth:a"]}],
            "pendentes":{},"grupos_pendentes":false
        }"#,
        )
        .unwrap()
    }

    #[test]
    fn exclusao_offline_nao_recria_grupo_ao_sincronizar() {
        let mut c = colecao_teste();
        let remoto = c.grupos.clone();
        c.editar(Edicao::ExcluirGrupo("mods".into()), true).unwrap();
        let mut c: Colecao = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        c.incorporar_grupos(remoto);
        assert_eq!(c.grupos.len(), 1);
        assert_eq!(c.grupos[0].favoritos, ["dome:b", "modrinth:a"]);
        assert!(c.editar(Edicao::ExcluirGrupo(PADRAO.into()), true).is_err());
    }

    #[test]
    fn mover_e_renomear_preservam_ordem_e_grupo_unico() {
        let mut c = colecao_teste();
        c.editar(
            Edicao::Mover("modrinth:a".into(), PADRAO.into(), Some("dome:b".into())),
            true,
        )
        .unwrap();
        c.editar(Edicao::Renomear(PADRAO.into(), "  Coleção  ".into()), true)
            .unwrap();
        c.editar(Edicao::OrdenarGrupo("mods".into(), PADRAO.into()), true)
            .unwrap();
        c.organizar();
        assert!(c.grupos[0].favoritos.is_empty());
        assert_eq!(c.grupos[1].nome, "Coleção");
        assert_eq!(c.grupos[1].favoritos, ["modrinth:a", "dome:b"]);
        assert!(c.grupos_pendentes);
    }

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
