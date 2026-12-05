use std::{path::Path, sync::Arc};

use base64::{engine::general_purpose::STANDARD, Engine};
use gpui::Image;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    comandos::{
        modpacks,
        social_launcher::{
            self, modpacks_dome,
            pacotes_sociais::{PreviaSocial, Temporario},
        },
    },
    dome_social::{api_publica, ServicoSocial},
    launcher::LauncherState,
};

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum EstadoProjeto {
    #[default]
    Rascunho,
    Pendente,
    Publicado,
    Rejeitado,
    Retirado,
}

impl EstadoProjeto {
    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Rascunho => "Rascunho",
            Self::Pendente => "Em análise",
            Self::Publicado => "Publicado",
            Self::Rejeitado => "Rejeitado",
            Self::Retirado => "Retirado",
        }
    }
}

#[derive(Clone, Deserialize)]
pub(super) struct Projeto {
    pub id: String,
    #[serde(rename = "title")]
    pub nome: String,
    #[serde(rename = "description", default)]
    pub descricao: String,
    #[serde(rename = "body", default)]
    pub corpo: String,
    #[serde(rename = "icon_url", default)]
    pub foto: String,
    #[serde(rename = "author", default)]
    pub autor: String,
    #[serde(default)]
    pub dono: String,
    #[serde(default)]
    pub estado: EstadoProjeto,
    #[serde(default)]
    pub motivo: String,
    #[serde(default)]
    pub revisao: String,
    #[serde(default)]
    pub tipo: String,
    pub endereco: Option<String>,
    #[serde(default)]
    pub versoes: Vec<VersaoResumo>,
    #[serde(skip)]
    pub imagem: Option<Arc<Image>>,
}

#[derive(Clone, Deserialize)]
pub(super) struct VersaoResumo {
    pub numero: String,
    pub minecraft: String,
    pub loader: String,
}

#[derive(Clone, Deserialize)]
pub(super) struct Versao {
    pub id: String,
    #[serde(rename = "version_number")]
    pub numero: String,
    #[serde(rename = "version_type")]
    pub canal: String,
    #[serde(rename = "game_versions", default)]
    pub minecraft: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(rename = "changelog", default)]
    pub notas: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ListaProjetos {
    pub pode_moderar: bool,
    pub permitido: bool,
    pub perfil_id: String,
    pub projetos: Vec<Projeto>,
}

#[derive(Clone, Copy)]
pub(super) enum Decisao {
    Aprovar,
    Rejeitar,
    Retirar,
}

impl Decisao {
    pub fn comando(self) -> &'static str {
        match self {
            Self::Aprovar => "aprovar",
            Self::Rejeitar => "rejeitar",
            Self::Retirar => "retirar",
        }
    }

    pub fn confirmar(self) -> &'static str {
        match self {
            Self::Aprovar => "Confirmar aprovação",
            Self::Rejeitar => "Confirmar rejeição",
            Self::Retirar => "Confirmar retirada",
        }
    }

    pub fn concluida(self) -> &'static str {
        match self {
            Self::Aprovar => "Projeto aprovado e publicado.",
            Self::Rejeitar => "Projeto rejeitado.",
            Self::Retirar => "Projeto retirado do Explorar.",
        }
    }
}

pub(super) async fn consultar<T: DeserializeOwned>(
    acao: &str,
    id: Option<String>,
    dados: Option<Value>,
) -> Result<T, String> {
    let resposta =
        modpacks_dome::gerenciar_modpacks_dome(api_publica(), acao.into(), id, dados).await?;
    serde_json::from_value(resposta)
        .map_err(|erro| format!("Resposta de Projetos inválida: {erro}"))
}

pub(super) async fn instancias_publicaveis(estado: &LauncherState) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();
    for instancia in estado.get_instances()? {
        if matches!(
            modpacks::get_modpack_info(estado, instancia.id.clone(), Some(true)).await,
            Ok(None)
        ) {
            ids.push(instancia.id);
        }
    }
    Ok(ids)
}

#[derive(Serialize)]
pub(super) struct Apresentacao {
    pub nome: String,
    pub descricao: String,
    pub corpo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foto: Option<String>,
}

pub(super) fn validar_nome_resumo(nome: &str, descricao: &str) -> Result<(), String> {
    if !(3..=64).contains(&nome.chars().count()) {
        return Err("Use um nome de 3 a 64 caracteres.".into());
    }
    if !(3..=512).contains(&descricao.chars().count()) {
        return Err("Preencha um resumo de 3 a 512 caracteres.".into());
    }
    Ok(())
}

#[derive(Clone)]
pub(super) enum Conteudo {
    Instancia(String),
    Arquivo(String),
}

pub(super) fn caminho_publicavel(caminho: &str) -> bool {
    modpacks::PASTAS_CONTEUDO_MODPACK.contains(&caminho.split('/').next().unwrap_or_default())
        || matches!(
            caminho,
            "options.txt" | "optionsof.txt" | "optionsshaders.txt" | "servers.dat"
        )
}

pub(super) fn precisa_selecao(previa: &PreviaSocial) -> bool {
    previa
        .arquivos
        .iter()
        .any(|arquivo| caminho_publicavel(&arquivo.caminho))
}

pub(super) struct NovaVersao {
    pub conteudo: Conteudo,
    pub arquivos: Vec<String>,
    pub numero: String,
    pub notas: String,
    pub canal: &'static str,
}

pub(super) struct ResultadoPublicacao {
    pub projeto: Option<Projeto>,
    pub versao_criada: bool,
    pub resultado: Result<(), String>,
}

pub(super) async fn publicar(
    servico: ServicoSocial,
    estado: LauncherState,
    id: Option<String>,
    apresentacao: Option<Apresentacao>,
    versao: NovaVersao,
) -> ResultadoPublicacao {
    let mut retorno = ResultadoPublicacao {
        projeto: None,
        versao_criada: false,
        resultado: Ok(()),
    };
    let resultado = async {
        servico.token().await?;
        let id = match id {
            Some(id) => id,
            None => {
                let projeto: Projeto = consultar("criar", None, Some(json!(apresentacao))).await?;
                let id = projeto.id.clone();
                retorno.projeto = Some(projeto);
                id
            }
        };
        let (caminho, _temporario) = match versao.conteudo {
            Conteudo::Instancia(instancia) => {
                let pacote = social_launcher::export_launcher_social_sync_package(
                    instancia,
                    Some(versao.arquivos),
                    None,
                    &estado,
                )
                .await?;
                let temporario = Temporario(pacote.caminho_arquivo.clone().into());
                (pacote.caminho_arquivo, Some(temporario))
            }
            Conteudo::Arquivo(caminho) => (caminho, None),
        };
        servico.token().await?;
        modpacks_dome::publicar_versao_modpack_dome(
            api_publica(),
            id.clone(),
            caminho,
            json!({"numero": versao.numero, "notas": versao.notas, "canal": versao.canal}),
        )
        .await?;
        retorno.versao_criada = true;
        consultar::<Value>("enviar", Some(id), None).await?;
        Ok(())
    }
    .await;
    retorno.resultado = resultado;
    retorno
}

pub(super) fn foto_png(imagem: &[u8]) -> Result<String, String> {
    use image::{imageops::FilterType, ImageFormat, ImageReader};
    let original = ImageReader::new(std::io::Cursor::new(imagem))
        .with_guessed_format()
        .map_err(|erro| erro.to_string())?;
    if !matches!(
        original.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ) {
        return Err("Escolha uma imagem PNG, JPEG ou WebP.".into());
    }
    let imagem = original
        .decode()
        .map_err(|erro| format!("Não foi possível ler a imagem: {erro}"))?;
    let mut saida = std::io::Cursor::new(Vec::new());
    imagem
        .resize_to_fill(256, 256, FilterType::Lanczos3)
        .write_to(&mut saida, ImageFormat::Png)
        .map_err(|erro| erro.to_string())?;
    Ok(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(saida.into_inner())
    ))
}

pub(super) async fn reutilizar_foto(fonte: &str) -> Result<String, String> {
    let bytes = if let Some((_, codificado)) = fonte
        .strip_prefix("data:image/")
        .and_then(|dado| dado.split_once(";base64,"))
    {
        STANDARD
            .decode(codificado)
            .map_err(|erro| erro.to_string())?
    } else if fonte.starts_with("https://") {
        let cliente = reqwest::Client::builder()
            .https_only(true)
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .map_err(|e| e.to_string())?;
        let mut resposta = cliente
            .get(fonte)
            .send()
            .await
            .map_err(|e| e.without_url().to_string())?
            .error_for_status()
            .map_err(|e| e.without_url().to_string())?;
        let mut bytes = vec![];
        while let Some(parte) = resposta
            .chunk()
            .await
            .map_err(|e| e.without_url().to_string())?
        {
            if bytes.len() + parte.len() > 32 * 1024 * 1024 {
                return Err("O ícone da instância excede 32 MiB.".into());
            }
            bytes.extend_from_slice(&parte);
        }
        bytes
    } else {
        return Err("Escolha uma foto na etapa Informações.".into());
    };
    tokio::task::spawn_blocking(move || foto_png(&bytes))
        .await
        .map_err(|erro| erro.to_string())?
}

pub(super) fn nome_arquivo(caminho: &str) -> &str {
    Path::new(caminho)
        .file_name()
        .and_then(|nome| nome.to_str())
        .unwrap_or(caminho)
}
