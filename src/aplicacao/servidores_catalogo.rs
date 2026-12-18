use std::time::Duration;

use serde::Deserialize;

use crate::{
    comandos::{
        atualizacao_modpacks,
        instancia_sistema::get_running_instances,
        modpacks,
        progresso_operacao::CanalProgresso,
        projetos_conteudo::{cliente, json_remoto},
        social_launcher::modpacks_dome,
    },
    dome_social::api_publica,
    favoritos::ProjetoFavorito,
    launcher::{Instance, LauncherState},
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Fonte {
    #[default]
    Todas,
    Dome,
    Modrinth,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Tipo {
    #[default]
    Todos,
    Vanilla,
    Modpack,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Ordenacao {
    #[default]
    Relevancia,
    Jogadores,
    MaisJogados,
}

#[derive(Clone, Default)]
pub(crate) struct Consulta {
    pub busca: String,
    pub fonte: Fonte,
    pub tipo: Tipo,
    pub ordenacao: Ordenacao,
    pub pagina: usize,
}

impl Consulta {
    fn usar_dome(&self) -> bool {
        self.fonte != Fonte::Modrinth
    }

    fn usar_modrinth(&self) -> bool {
        self.fonte != Fonte::Dome
    }

    fn limite(&self) -> usize {
        if self.usar_dome() && self.usar_modrinth() {
            10
        } else {
            20
        }
    }

    fn parametros_modrinth(&self) -> [(&'static str, String); 5] {
        let mut filtros = "project_types = minecraft_java_server".to_owned();
        let tipo = match self.tipo {
            Tipo::Todos => "",
            Tipo::Vanilla => "vanilla",
            Tipo::Modpack => "modpack",
        };
        if !tipo.is_empty() {
            filtros.push_str(" AND minecraft_java_server.content.kind = ");
            filtros.push_str(tipo);
        }
        let indice = match self.ordenacao {
            Ordenacao::Relevancia => "relevance",
            Ordenacao::Jogadores => "minecraft_java_server.ping.data.players_online",
            Ordenacao::MaisJogados => "minecraft_java_server.verified_plays_2w",
        };
        [
            ("query", self.busca.trim().into()),
            ("index", indice.into()),
            ("new_filters", filtros),
            ("limit", self.limite().to_string()),
            (
                "offset",
                self.pagina.saturating_mul(self.limite()).to_string(),
            ),
        ]
    }
}

#[derive(Clone, Deserialize)]
pub(crate) struct Servidor {
    pub project_id: String,
    pub slug: Option<String>,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    pub icon_url: Option<String>,
    pub minecraft_java_server: Option<DadosServidor>,
    #[serde(skip)]
    pub dome: bool,
}

#[derive(Clone, Deserialize)]
pub(crate) struct DadosServidor {
    address: Option<String>,
    content: Option<ConteudoServidor>,
    ping: Option<Ping>,
}

#[derive(Clone, Deserialize)]
struct ConteudoServidor {
    kind: String,
    supported_game_versions: Option<Vec<String>>,
    recommended_game_version: Option<String>,
    project_id: Option<String>,
    project_name: Option<String>,
    project_icon: Option<String>,
    version_id: Option<String>,
}

#[derive(Clone, Deserialize)]
struct Ping {
    data: Option<Jogadores>,
}

#[derive(Clone, Deserialize)]
pub(crate) struct Jogadores {
    pub players_online: Option<u64>,
    pub players_max: Option<u64>,
}

impl Servidor {
    pub fn chave(&self) -> String {
        let fonte = if self.dome { "dome" } else { "modrinth" };
        format!("{fonte}:{}", self.project_id)
    }

    pub fn endereco(&self) -> Option<&str> {
        self.minecraft_java_server
            .as_ref()?
            .address
            .as_deref()
            .map(str::trim)
            .filter(|endereco| !endereco.is_empty())
    }

    pub fn jogadores(&self) -> Option<&Jogadores> {
        self.minecraft_java_server
            .as_ref()?
            .ping
            .as_ref()?
            .data
            .as_ref()
    }

    fn conteudo(&self) -> Option<&ConteudoServidor> {
        self.minecraft_java_server.as_ref()?.content.as_ref()
    }

    pub fn compativel(&self, instancia: &Instance) -> bool {
        self.conteudo()
            .and_then(|c| c.supported_game_versions.as_ref())
            .is_none_or(|versoes| versoes.is_empty() || versoes.contains(&instancia.version))
    }

    pub fn versao_recomendada(&self) -> Option<&str> {
        self.conteudo()?.recommended_game_version.as_deref()
    }

    pub fn exige_modpack(&self) -> bool {
        self.conteudo().is_some_and(|c| c.kind == "modpack")
    }

    pub fn modpack(&self) -> Option<(ProjetoFavorito, Option<String>)> {
        let conteudo = self.conteudo().filter(|c| c.kind == "modpack")?;
        let id = conteudo.project_id.as_ref().filter(|id| !id.is_empty())?;
        Some((
            ProjetoFavorito {
                id: id.clone(),
                slug: id.clone(),
                title: conteudo
                    .project_name
                    .as_ref()
                    .filter(|nome| !nome.is_empty())
                    .unwrap_or(&self.name)
                    .clone(),
                description: String::new(),
                author: String::new(),
                icon_url: conteudo.project_icon.clone().unwrap_or_default(),
                source: if self.dome { "dome" } else { "modrinth" }.into(),
                tipo: "modpack".into(),
                downloads: None,
            },
            conteudo.version_id.clone().filter(|id| !id.is_empty()),
        ))
    }
}

#[derive(Deserialize)]
struct ResultadoFonte {
    hits: Vec<Servidor>,
    total_hits: usize,
}

pub(crate) struct Resultado {
    pub servidores: Vec<Servidor>,
    pub total_paginas: usize,
    pub falha_parcial: bool,
}

pub(crate) async fn consultar(consulta: Consulta) -> Result<Resultado, String> {
    let dome = async {
        if !consulta.usar_dome() {
            return Ok(None);
        }
        let limite = consulta.limite();
        let dados = modpacks_dome::gerenciar_modpacks_dome(
            api_publica(),
            "buscar-servidores".into(),
            None,
            Some(serde_json::json!({
                "busca": consulta.busca.trim(),
                "tipo": match consulta.tipo { Tipo::Todos => "", Tipo::Vanilla => "vanilla", Tipo::Modpack => "modpack" },
                "limit": limite,
                "offset": consulta.pagina.saturating_mul(limite),
            })),
        )
        .await?;
        let mut resultado: ResultadoFonte =
            serde_json::from_value(dados).map_err(|e| e.to_string())?;
        for servidor in &mut resultado.hits {
            servidor.dome = true;
        }
        Ok::<_, String>(Some(resultado))
    };
    let modrinth = async {
        if !consulta.usar_modrinth() {
            return Ok(None);
        }
        let requisicao = cliente()?
            .get("https://api.modrinth.com/v3/search")
            .timeout(Duration::from_secs(12))
            .query(&consulta.parametros_modrinth());
        let dados = json_remoto(requisicao).await?;
        serde_json::from_value(dados)
            .map(Some)
            .map_err(|e| e.to_string())
    };
    let (dome, modrinth) = tokio::join!(dome, modrinth);
    let falha_parcial = dome.is_err() || modrinth.is_err();
    let resultados = [dome.ok().flatten(), modrinth.ok().flatten()];
    let total_paginas = resultados
        .iter()
        .flatten()
        .map(|fonte| fonte.total_hits.div_ceil(consulta.limite()))
        .max()
        .ok_or("Não foi possível consultar o catálogo de servidores.")?;
    Ok(Resultado {
        servidores: resultados
            .into_iter()
            .flatten()
            .flat_map(|fonte| fonte.hits)
            .collect(),
        total_paginas,
        falha_parcial,
    })
}

pub(crate) async fn preparar_modpack(
    estado: &LauncherState,
    projeto: ProjetoFavorito,
    versao: String,
    progresso: CanalProgresso,
) -> Result<String, String> {
    let mut compativeis = Vec::new();
    for instancia in estado.get_instances()? {
        let id = instancia.id;
        if let Ok(Some(info)) = modpacks::get_modpack_info(estado, id.clone(), Some(true)).await {
            if info.source == projeto.source
                && info.project_id == projeto.id
                && info.version_id == versao
            {
                compativeis.push(id);
            }
        }
    }

    if compativeis.is_empty() && projeto.source == "dome" {
        return modpacks_dome::instalar_modpack_dome(
            api_publica(),
            projeto.id,
            versao,
            None,
            false,
            estado,
            progresso,
        )
        .await;
    }
    if compativeis.is_empty() {
        return atualizacao_modpacks::instalar_modpack_publico(
            estado, projeto, versao, None, progresso,
        )
        .await;
    }
    let rodando = get_running_instances(compativeis.clone(), estado).await?;
    compativeis
        .into_iter()
        .find(|id| rodando.get(id) == Some(&false))
        .ok_or_else(|| {
            "Feche a instância que está em execução antes de entrar neste servidor.".into()
        })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn servidor_dome_mantem_origem_e_versao_do_modpack() {
        let mut servidor: Servidor = serde_json::from_value(serde_json::json!({
            "project_id":"servidor","name":"SMP","minecraft_java_server":{"address":"mc.example.org",
            "content":{"kind":"modpack","project_id":"pacote","project_name":"Meu pacote","version_id":"versao"}}
        })).unwrap();
        servidor.dome = true;
        let (projeto, versao) = servidor.modpack().unwrap();
        assert_eq!(projeto.source, "dome");
        assert_eq!(projeto.id, "pacote");
        assert_eq!(versao.as_deref(), Some("versao"));
    }

    #[test]
    fn combina_fontes_e_preserva_a_paginacao_de_cada_catalogo() {
        let mut consulta = Consulta {
            busca: "  céu e terra ".into(),
            pagina: 2,
            ordenacao: Ordenacao::Jogadores,
            ..Default::default()
        };
        assert!(consulta.usar_dome());
        assert!(consulta.usar_modrinth());
        assert_eq!(
            consulta.parametros_modrinth(),
            [
                ("query", "céu e terra".into()),
                (
                    "index",
                    "minecraft_java_server.ping.data.players_online".into()
                ),
                (
                    "new_filters",
                    "project_types = minecraft_java_server".into()
                ),
                ("limit", "10".into()),
                ("offset", "20".into()),
            ]
        );

        consulta.tipo = Tipo::Modpack;
        assert!(consulta.usar_dome());
        let parametros = consulta.parametros_modrinth();
        assert_eq!(parametros[2].1, "project_types = minecraft_java_server AND minecraft_java_server.content.kind = modpack");
        assert_eq!(parametros[3].1, "10");
        assert_eq!(parametros[4].1, "20");

        consulta.fonte = Fonte::Dome;
        assert!(consulta.usar_dome());
        assert!(!consulta.usar_modrinth());
        assert_eq!(consulta.limite(), 20);
    }
}
