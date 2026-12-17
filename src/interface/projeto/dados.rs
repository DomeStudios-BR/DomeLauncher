use std::sync::Arc;

use gpui::RenderImage;
use serde::Deserialize;

use crate::{
    aplicacao::mods_conteudo::{self, DetalhesProjetoCurseforge, VersaoProjetoCurseforge},
    comandos::{
        projetos_conteudo::{cliente, json_remoto},
        social_launcher::modpacks_dome::gerenciar_modpacks_dome,
    },
    dome_social::api_publica,
    favoritos::ProjetoFavorito,
    launcher::Instance,
};

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Metadados {
    title: String,
    description: String,
    icon_url: Option<String>,
    author: String,
    slug: String,
    downloads: Option<u64>,
    pub followers: Option<u64>,
    #[serde(alias = "categorias")]
    categories: Vec<String>,
    additional_categories: Vec<String>,
    #[serde(alias = "galeria")]
    pub gallery: Vec<ImagemGaleria>,
    pub body: String,
}

impl Metadados {
    pub fn aplicar(&self, projeto: &mut ProjetoFavorito) {
        for (campo, novo) in [
            (&mut projeto.title, self.title.as_str()),
            (&mut projeto.description, self.description.as_str()),
            (
                &mut projeto.icon_url,
                self.icon_url.as_deref().unwrap_or_default(),
            ),
            (&mut projeto.author, self.author.as_str()),
            (&mut projeto.slug, self.slug.as_str()),
        ] {
            if !novo.trim().is_empty() {
                *campo = novo.to_owned();
            }
        }
        projeto.downloads = self.downloads.or(projeto.downloads);
    }

    pub fn categorias(&self) -> impl Iterator<Item = &str> {
        self.categories
            .iter()
            .chain(&self.additional_categories)
            .map(String::as_str)
    }
}

#[derive(Deserialize)]
pub(super) struct ImagemGaleria {
    pub url: String,
    pub title: Option<String>,
    pub description: Option<String>,
    #[serde(skip)]
    pub imagem: Option<Arc<RenderImage>>,
}

#[derive(Clone, Deserialize)]
pub(in crate::interface) struct Versao {
    pub id: String,
    pub version_number: String,
    pub date_published: Option<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub files: Vec<Arquivo>,
    pub changelog: Option<String>,
    pub version_type: Option<String>,
}

#[derive(Clone, Deserialize)]
pub(in crate::interface) struct Arquivo {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
}

impl Versao {
    pub fn arquivo(&self, tipo: &str) -> Option<&Arquivo> {
        let extensao = match tipo {
            "modpack" => ".mrpack",
            "mod" => ".jar",
            _ => ".zip",
        };
        let disponiveis = || self.files.iter().filter(|arquivo| !arquivo.url.is_empty());
        disponiveis()
            .find(|arquivo| arquivo.primary && arquivo.filename.to_lowercase().ends_with(extensao))
            .or_else(|| {
                disponiveis().find(|arquivo| arquivo.filename.to_lowercase().ends_with(extensao))
            })
            .or_else(|| disponiveis().next())
    }

    pub fn compativel(&self, instancia: &Instance, tipo: &str) -> bool {
        let jogo = self.game_versions.is_empty()
            || self.game_versions.iter().any(|tag| {
                tag == &instancia.version
                    || (tag.split('.').count() == 2
                        && tag
                            .bytes()
                            .all(|caractere| caractere.is_ascii_digit() || caractere == b'.')
                        && instancia
                            .version
                            .strip_prefix(tag)
                            .is_some_and(|resto| resto.starts_with('.')))
            });
        let loader = instancia
            .loader_type
            .as_deref()
            .unwrap_or(&instancia.mc_type);
        jogo && (tipo != "mod"
            || self.loaders.is_empty()
            || self
                .loaders
                .iter()
                .any(|valor| valor.eq_ignore_ascii_case(loader)))
    }
}

impl From<VersaoProjetoCurseforge> for Versao {
    fn from(versao: VersaoProjetoCurseforge) -> Self {
        Self {
            id: versao.id,
            version_number: versao.version_number,
            date_published: versao.date_published,
            game_versions: versao.game_versions,
            loaders: versao.loaders,
            files: versao
                .files
                .into_iter()
                .map(|arquivo| Arquivo {
                    url: arquivo.url,
                    filename: arquivo.filename,
                    primary: arquivo.primary,
                })
                .collect(),
            changelog: None,
            version_type: Some(versao.version_type),
        }
    }
}

impl From<DetalhesProjetoCurseforge> for Metadados {
    fn from(dados: DetalhesProjetoCurseforge) -> Self {
        Self {
            title: dados.title,
            description: dados.description,
            body: dados.body,
            icon_url: Some(dados.icon_url),
            author: dados.author,
            slug: dados.slug,
            downloads: dados.downloads,
            followers: None,
            categories: dados.categorias,
            additional_categories: vec![],
            gallery: dados
                .galeria
                .into_iter()
                .map(|imagem| ImagemGaleria {
                    url: imagem.url,
                    title: imagem.title,
                    description: imagem.description,
                    imagem: None,
                })
                .collect(),
        }
    }
}

pub(super) async fn consultar_metadados(projeto: &ProjetoFavorito) -> Result<Metadados, String> {
    let mut metadados: Metadados = match projeto.source.as_str() {
        "modrinth" => {
            let dados = json_remoto(cliente()?.get(format!(
                "https://api.modrinth.com/v2/project/{}",
                urlencoding::encode(&projeto.id)
            )))
            .await?;
            serde_json::from_value(dados).map_err(|erro| erro.to_string())
        }
        "curseforge" => mods_conteudo::buscar_detalhes_projeto_curseforge(projeto.id.clone())
            .await
            .map(Into::into),
        "dome" => {
            let dados = gerenciar_modpacks_dome(
                api_publica(),
                "detalhes".into(),
                Some(projeto.id.clone()),
                None,
            )
            .await?;
            serde_json::from_value(dados).map_err(|erro| erro.to_string())
        }
        _ => Err("Fonte de projeto inválida.".into()),
    }?;
    metadados.body = html_projeto(&projeto.source, &metadados.body);
    Ok(metadados)
}

pub(in crate::interface) async fn consultar_versoes(
    projeto: &ProjetoFavorito,
    instancia: Option<&Instance>,
) -> Result<Vec<Versao>, String> {
    let mut versoes: Vec<Versao> = match projeto.source.as_str() {
        "modrinth" | "dome" => {
            let dados = if projeto.source == "dome" {
                gerenciar_modpacks_dome(
                    api_publica(),
                    "versoes".into(),
                    Some(projeto.id.clone()),
                    None,
                )
                .await?
            } else {
                json_remoto(cliente()?.get(format!(
                    "https://api.modrinth.com/v2/project/{}/version",
                    urlencoding::encode(&projeto.id)
                )))
                .await?
            };
            serde_json::from_value(dados).map_err(|erro| erro.to_string())?
        }
        "curseforge" => {
            let loader = instancia
                .filter(|_| projeto.tipo == "mod")
                .and_then(|instancia| instancia.loader_type.clone());
            mods_conteudo::listar_versoes_projeto_curseforge(
                projeto.id.clone(),
                instancia.map(|instancia| instancia.version.clone()),
                loader,
                Some(projeto.tipo.clone()),
            )
            .await?
            .into_iter()
            .map(Into::into)
            .collect()
        }
        _ => return Err("Fonte de projeto inválida.".into()),
    };
    versoes.sort_by(|a, b| b.date_published.cmp(&a.date_published));
    if let Some(instancia) = instancia {
        versoes.retain(|versao| {
            versao.compativel(instancia, &projeto.tipo) && versao.arquivo(&projeto.tipo).is_some()
        });
    }
    Ok(versoes)
}

pub(in crate::interface) async fn consultar_changelog(
    projeto: &ProjetoFavorito,
    versao: Versao,
) -> Result<String, String> {
    let conteudo = if projeto.source == "curseforge" {
        mods_conteudo::obter_changelog_versao_curseforge(projeto.id.clone(), versao.id).await?
    } else if projeto.source == "modrinth" && versao.changelog.is_none() {
        let dados = json_remoto(cliente()?.get(format!(
            "https://api.modrinth.com/v2/version/{}",
            urlencoding::encode(&versao.id)
        )))
        .await?;
        dados["changelog"].as_str().unwrap_or_default().to_owned()
    } else {
        versao.changelog.unwrap_or_default()
    };
    Ok(html_projeto(&projeto.source, &conteudo))
}

pub(in crate::interface) fn html_projeto(fonte: &str, conteudo: &str) -> String {
    if conteudo.trim().is_empty() {
        return String::new();
    }
    let conteudo = conteudo.replace("\\<", "<").replace("\\>", ">");
    let html = if fonte == "curseforge" {
        conteudo
    } else {
        let mut opcoes = markdown::Options::gfm();
        opcoes.compile.allow_dangerous_html = true;
        markdown::to_html_with_options(&conteudo, &opcoes).unwrap_or_default()
    };
    let mut documento = scraper::Html::parse_fragment(&html);
    let elementos: Vec<_> = documento
        .tree
        .root()
        .descendants()
        .filter(|no| no.value().is_element())
        .map(|no| no.id())
        .collect();
    for id in elementos {
        let Some(mut no) = documento.tree.get_mut(id) else {
            continue;
        };
        let scraper::Node::Element(elemento) = no.value() else {
            continue;
        };
        if matches!(
            elemento.name(),
            "script" | "style" | "iframe" | "object" | "embed"
        ) {
            no.detach();
            continue;
        }
        elemento
            .attrs
            .retain(|(nome, valor)| match nome.local.as_ref() {
                "href" | "src" => url::Url::parse(valor)
                    .is_ok_and(|url| url.scheme() == "https" && url.host_str().is_some()),
                "alt" | "title" | "class" | "width" | "height" | "align" => true,
                _ => false,
            });
    }
    documento.root_element().inner_html()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn preserva_markdown_e_impede_que_links_do_projeto_abram_protocolos_locais() {
        let html = html_projeto("modrinth", "# Título\n\n[Projeto](https://example.com/)\n\n<a href=\"file:///tmp/arquivo\">Arquivo</a>");
        assert!(html.contains("<h1>Título</h1>"));
        assert!(html.contains("href=\"https://example.com/\""));
        assert!(!html.contains("file:"));
        assert!(!html_projeto(
            "curseforge",
            "<script>codigo</script><iframe src=\"https://example.com\"></iframe>"
        )
        .contains("codigo"));
    }

    #[test]
    fn escolhe_arquivo_principal_da_extensao_esperada() {
        let versao: Versao = serde_json::from_value(serde_json::json!({
            "id": "1", "version_number": "1.0", "files": [
                {"filename": "fontes.jar", "url": "", "primary": true},
                {"filename": "mod.zip", "url": "https://example.com/mod.zip", "primary": true},
                {"filename": "mod.jar", "url": "https://example.com/mod.jar"}
            ]
        }))
        .unwrap();
        assert_eq!(versao.arquivo("mod").unwrap().filename, "mod.jar");
        assert_eq!(versao.arquivo("resourcepack").unwrap().filename, "mod.zip");
    }
}
