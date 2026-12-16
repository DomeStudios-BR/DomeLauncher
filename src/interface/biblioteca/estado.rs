use crate::launcher::Instance;
use indexmap::IndexSet;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::interface) enum Ordem {
    Manual,
    #[default]
    Nome,
    UltimoJogado,
    Versao,
    Loader,
}

impl Ordem {
    pub const TODAS: [Self; 5] = [
        Self::Manual,
        Self::Nome,
        Self::UltimoJogado,
        Self::Versao,
        Self::Loader,
    ];
    pub fn titulo(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Nome => "Nome",
            Self::UltimoJogado => "Último jogado",
            Self::Versao => "Versão",
            Self::Loader => "Loader",
        }
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct Grupo {
    pub id: u64,
    pub nome: String,
    pub recolhido: bool,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Grupos(Vec<Grupo>);

impl Grupos {
    pub fn todos(&self) -> &[Grupo] {
        &self.0
    }
    pub fn criar(&mut self, nome: String) -> u64 {
        let id = self.0.iter().map(|g| g.id).max().unwrap_or(0) + 1;
        self.0.push(Grupo {
            id,
            nome,
            recolhido: false,
        });
        id
    }
    pub fn obter(&mut self, id: u64) -> Option<&mut Grupo> {
        self.0.iter_mut().find(|g| g.id == id)
    }
    pub fn reposicionar(&mut self, origem: u64, destino: u64) {
        if let (Some(a), Some(b)) = (
            self.0.iter().position(|g| g.id == origem),
            self.0.iter().position(|g| g.id == destino),
        ) {
            let grupo = self.0.remove(a);
            self.0.insert(b, grupo);
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::interface) struct Preferencias {
    pub lista: bool,
    pub ordem: Ordem,
    pub inversa: bool,
    #[serde(skip_serializing)]
    recolhida: bool,
    pub(super) grupos: Grupos,
    destinos: HashMap<String, u64>,
    #[serde(skip)]
    pub(in crate::interface) selecao: Option<IndexSet<String>>,
    #[serde(skip)]
    pub(in crate::interface) mover_aberto: bool,
    #[serde(skip)]
    pub(super) editando: Option<u64>,
    #[serde(skip)]
    pub(super) excluindo: Option<u64>,
    #[serde(skip)]
    pub confirmar_exclusao: Option<Vec<(String, String)>>,
    #[serde(skip)]
    pub exportando: std::collections::VecDeque<String>,
    #[serde(skip)]
    pub criacao: usize,
    manual: Vec<String>,
}

impl Preferencias {
    fn caminho() -> std::path::PathBuf {
        crate::launcher::pasta_dados_launcher().join("biblioteca.json")
    }
    pub fn carregar() -> Self {
        let mut estado: Self = std::fs::read(Self::caminho())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        estado.normalizar();
        estado
    }
    fn normalizar(&mut self) {
        if self.grupos.0.is_empty() {
            self.grupos.0.push(Grupo {
                id: 0,
                nome: "Instâncias".into(),
                recolhido: self.recolhida,
            });
        }
        self.destinos
            .retain(|_, id| self.grupos.0.iter().any(|g| g.id == *id));
    }
    pub fn grupo(&self, id: &str) -> u64 {
        self.destinos.get(id).copied().unwrap_or_else(|| {
            self.grupos
                .0
                .iter()
                .find(|g| g.id == 0)
                .or_else(|| self.grupos.0.first())
                .map_or(0, |g| g.id)
        })
    }
    pub(super) fn alternar_selecao(&mut self, id: &str) {
        let ids = self.selecao.get_or_insert_default();
        if !ids.shift_remove(id) {
            ids.insert(id.to_owned());
        }
        self.mover_aberto = false;
    }

    pub fn transferir(&mut self, ordem: Vec<String>, ids: IndexSet<String>, destino: u64) {
        if self.grupos.obter(destino).is_none() {
            return;
        }
        if ids.is_empty() {
            return;
        }
        let mut restantes = Vec::with_capacity(ordem.len());
        let mut movidas = vec![None; ids.len()];
        for id in ordem {
            if let Some(indice) = ids.get_index_of(&id) {
                movidas[indice] = Some(id)
            } else {
                restantes.push(id)
            }
        }
        let movidas: Vec<_> = movidas.into_iter().flatten().collect();
        self.destinos
            .extend(movidas.iter().map(|id| (id.clone(), destino)));
        restantes.extend(movidas);
        self.manual = restantes;
        self.alternar(Ordem::Manual);
    }
    pub fn excluir(&mut self, id: u64) {
        if self.grupos.0.len() <= 1 {
            return;
        }
        self.grupos.0.retain(|g| g.id != id);
        let novo = self.grupos.0[0].id;
        for destino in self.destinos.values_mut() {
            if *destino == id {
                *destino = novo
            }
        }
    }
    pub fn salvar(&self) -> Result<(), String> {
        let dados = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        std::fs::write(Self::caminho(), dados)
            .map_err(|e| format!("Não foi possível salvar as preferências da biblioteca: {e}"))
    }
    pub fn alternar(&mut self, ordem: Ordem) {
        self.inversa = ordem != Ordem::Manual && ordem == self.ordem && !self.inversa;
        self.ordem = ordem;
    }
    pub fn mover(
        &mut self,
        mut ids: Vec<String>,
        origem: &str,
        destino: &str,
        depois: bool,
    ) -> bool {
        let (Some(a), Some(b)) = (
            ids.iter().position(|i| i == origem),
            ids.iter().position(|i| i == destino),
        ) else {
            return false;
        };
        let grupo = self.grupo(destino);
        let mudou_grupo = self.grupo(origem) != grupo;
        if a == b || (!mudou_grupo && (a < b) != depois) {
            return false;
        }
        let id = ids.remove(a);
        self.destinos.insert(id.clone(), grupo);
        ids.insert(b - usize::from(a < b) + usize::from(depois), id);
        self.manual = ids;
        self.alternar(Ordem::Manual);
        true
    }
    pub fn ordenar(&self, itens: &mut [&Instance]) {
        match self.ordem {
            Ordem::Manual => {
                let indices: std::collections::HashMap<_, _> = self
                    .manual
                    .iter()
                    .enumerate()
                    .map(|(n, id)| (id, n))
                    .collect();
                itens.sort_by_key(|i| indices.get(&i.id).copied().unwrap_or(usize::MAX));
                return;
            }
            Ordem::Nome => itens.sort_by_cached_key(|i| i.name.to_lowercase()),
            Ordem::UltimoJogado => itens.sort_by(|a, b| b.last_played.cmp(&a.last_played)),
            Ordem::Versao => itens.sort_by(|a, b| a.version.cmp(&b.version)),
            Ordem::Loader => itens.sort_by_cached_key(|i| {
                i.loader_type.as_deref().unwrap_or("Vanilla").to_lowercase()
            }),
        }
        if self.inversa {
            itens.reverse();
        }
    }
}

pub(super) fn tempo_jogado(i: &Instance, ativa: bool) -> String {
    let acrescimo = i
        .sessao_iniciada_em
        .as_deref()
        .filter(|_| ativa)
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map_or(0, |t| {
            (chrono::Utc::now().timestamp() - t.timestamp()).max(0) as u64
        });
    formatar_tempo(i.tempo_total_jogado_segundos.saturating_add(acrescimo))
}

fn formatar_tempo(segundos: u64) -> String {
    let minutos = segundos / 60;
    let horas = minutos / 60;
    match segundos {
        0 => "0 min".into(),
        1..60 => "<1 min".into(),
        60..3600 => format!("{minutos} min"),
        3600..86400 if minutos.is_multiple_of(60) => format!("{horas}h"),
        3600..86400 => format!("{horas}h {}m", minutos % 60),
        _ if horas.is_multiple_of(24) => format!("{}d", horas / 24),
        _ => format!("{}d {}h", horas / 24, horas % 24),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn remarcar_move_para_o_fim_sem_reordenar_os_demais() {
        let mut p = Preferencias::default();
        for id in ["b", "a", "d", "c", "b", "b"] {
            p.alternar_selecao(id);
        }
        let ids = p.selecao.take().unwrap();
        assert_eq!(
            ids.iter().map(String::as_str).collect::<Vec<_>>(),
            ["a", "d", "c", "b"]
        );
        let destino = p.grupos.criar("Novo".into());
        p.transferir(["c", "a", "x", "b"].map(String::from).into(), ids, destino);
        assert_eq!(p.manual, ["x", "a", "c", "b"]);
    }
    #[test]
    fn grupos_migram_e_preservam_instancias() {
        let mut p: Preferencias = serde_json::from_str(r#"{"recolhida":true}"#).unwrap();
        p.normalizar();
        assert!(p.grupos.todos()[0].recolhido);
        let id = p.grupos.criar("Outro".into());
        p.transferir(
            vec!["a".into(), "b".into(), "c".into()],
            ["b".into(), "a".into()].into(),
            id,
        );
        assert_eq!(p.manual, ["c", "b", "a"]);
        assert_eq!(p.grupo("b"), id);
        assert_eq!(p.grupo("c"), 0);
        assert!(p.mover(vec!["a".into(), "c".into()], "a", "c", false));
        assert_eq!(p.grupo("a"), 0);
        p.excluir(0);
        assert_eq!(p.grupo("a"), id);
        assert_eq!(p.grupo("c"), id);
        p.excluir(id);
        assert_eq!(p.grupos.todos().len(), 1);
    }
    #[test]
    fn arrasto_preserva_ordem_visivel_e_exige_cruzar_centro() {
        let mut p = Preferencias::default();
        let ids = || vec!["c".into(), "b".into(), "a".into()];
        assert!(!p.mover(ids(), "c", "a", false));
        assert!(p.mover(ids(), "c", "a", true));
        let mut salva: Preferencias =
            serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(salva.manual, ["b", "a", "c"]);
        assert_eq!(salva.ordem, Ordem::Manual);
        assert!(salva.mover(salva.manual.clone(), "a", "b", false));
        assert_eq!(salva.manual, ["a", "b", "c"]);
    }
    #[test]
    fn tempo_no_formato_da_biblioteca() {
        for (s, valor) in [
            (0, "0 min"),
            (35, "<1 min"),
            (120, "2 min"),
            (3600, "1h"),
            (3660, "1h 1m"),
            (86400, "1d"),
            (90060, "1d 1h"),
        ] {
            assert_eq!(formatar_tempo(s), valor);
        }
    }
    #[test]
    fn alterna_sentido_somente_ao_repetir_ordenacao() {
        let mut p = Preferencias::default();
        p.alternar(Ordem::Nome);
        assert!(p.inversa);
        p.alternar(Ordem::Loader);
        assert!(!p.inversa);
        p.alternar(Ordem::Loader);
        assert!(p.inversa);
        p.alternar(Ordem::Manual);
        assert!(!p.inversa);
    }
}
