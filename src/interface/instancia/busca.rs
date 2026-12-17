use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use futures::StreamExt;
use gpui::{AppContext, Context, Entity, Image, ScrollHandle, Window};
use gpui_component::input::{InputEvent, InputState};
use uuid::Uuid;

use crate::{
    aplicacao::{
        conteudo_instalado::{listar_instalados, ArquivoInstalado},
        mods_conteudo::{
            self, fila::PlanoInstalacaoConteudo, CategoriaBuscaOnline, FiltrosBuscaOnline,
            ModSearchResult, SelecaoInstalacaoConteudo,
        },
    },
    favoritos::ProjetoFavorito,
    interface::{
        assets,
        favoritos::item_do_resultado,
        filtros_catalogo::{correspondem, ORDENACOES},
        Launcher, Pagina,
    },
    launcher::{Instance, ModPlatform},
};

mod revisao;
mod tela;
use revisao::{Progresso, Revisao};

const PAGINA: usize = 20;
const LIMITE_SELECAO: usize = 50;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fonte {
    Modrinth,
    CurseForge,
}

impl Fonte {
    const TODAS: [Self; 2] = [Self::Modrinth, Self::CurseForge];

    fn indice(self) -> usize {
        usize::from(self == Self::CurseForge)
    }

    fn nome(self) -> &'static str {
        match self {
            Self::Modrinth => "Modrinth",
            Self::CurseForge => "CurseForge",
        }
    }

    fn plataforma(self) -> ModPlatform {
        match self {
            Self::Modrinth => ModPlatform::Modrinth,
            Self::CurseForge => ModPlatform::CurseForge,
        }
    }

    fn tem(self, categoria: &CategoriaBuscaOnline) -> bool {
        match self {
            Self::Modrinth => categoria.modrinth.is_some(),
            Self::CurseForge => categoria.curseforge.is_some(),
        }
    }
}

pub(in crate::interface) struct Busca {
    campo: Entity<InputState>,
    pub(in crate::interface) posicao: ScrollHandle,
    tipo: &'static str,
    fontes: [bool; 2],
    ordenacao: usize,
    inclui: HashSet<String>,
    nega: HashSet<String>,
    filtros: bool,
    categorias_abertas: bool,
    categorias: HashMap<&'static str, Option<Result<Vec<CategoriaBuscaOnline>, String>>>,
    consulta: Uuid,
    buscando: bool,
    resultados: Vec<ProjetoFavorito>,
    grupos: Vec<GrupoResultado>,
    icones: HashMap<String, Option<Arc<gpui::RenderImage>>>,
    instalados: HashMap<&'static str, IndiceInstalados>,
    arquivos_instalados: HashMap<String, (&'static str, String)>,
    consulta_instalados: Uuid,
    offsets: [u32; 2],
    mais: [bool; 2],
    erros: Vec<String>,
    selecao: Vec<ProjetoFavorito>,
    revisao: Option<Revisao>,
    direto: Option<String>,
    planejando: bool,
    instalando: bool,
    progresso: Option<Progresso>,
    mensagem: Option<String>,
}

impl Busca {
    pub(super) fn categoria(&self) -> &'static str {
        diretorio_conteudo(self.tipo)
    }

    fn nova(campo: Entity<InputState>, tipo: &'static str) -> Self {
        Self {
            campo,
            posicao: ScrollHandle::new(),
            tipo,
            fontes: [false; 2],
            ordenacao: 0,
            inclui: HashSet::new(),
            nega: HashSet::new(),
            filtros: false,
            categorias_abertas: false,
            categorias: HashMap::new(),
            consulta: Uuid::nil(),
            buscando: false,
            resultados: Vec::new(),
            grupos: Vec::new(),
            icones: HashMap::new(),
            instalados: HashMap::new(),
            arquivos_instalados: HashMap::new(),
            consulta_instalados: Uuid::nil(),
            offsets: [0; 2],
            mais: [true; 2],
            erros: Vec::new(),
            selecao: Vec::new(),
            revisao: None,
            direto: None,
            planejando: false,
            instalando: false,
            progresso: None,
            mensagem: None,
        }
    }

    fn fonte_unica(&self) -> Option<Fonte> {
        match self.fontes {
            [true, false] => Some(Fonte::Modrinth),
            [false, true] => Some(Fonte::CurseForge),
            _ => None,
        }
    }

    fn categorias(&self) -> Option<&[CategoriaBuscaOnline]> {
        self.categorias
            .get(self.tipo)?
            .as_ref()?
            .as_ref()
            .ok()
            .map(Vec::as_slice)
    }

    fn parametros(&self, fonte: Fonte, instancia: &Instance, limite: usize) -> FiltrosBuscaOnline {
        let mut filtros = FiltrosBuscaOnline {
            game_version: Some(instancia.version.clone()),
            loader: (self.tipo == "mod").then(|| {
                instancia
                    .loader_type
                    .clone()
                    .unwrap_or_else(|| instancia.mc_type.clone())
            }),
            sort: Some(ORDENACOES[self.ordenacao].0.into()),
            offset: Some(self.offsets[fonte.indice()]),
            limit: Some(limite as u32),
            ..Default::default()
        };
        if self.fonte_unica() == Some(fonte) {
            for categoria in self.categorias().into_iter().flatten() {
                let (mr, cf) = if self.inclui.contains(&categoria.id) {
                    (
                        &mut filtros.categorias_modrinth,
                        &mut filtros.categorias_curseforge,
                    )
                } else if self.nega.contains(&categoria.id) {
                    (
                        &mut filtros.categorias_negadas_modrinth,
                        &mut filtros.categorias_negadas_curseforge,
                    )
                } else {
                    continue;
                };
                match fonte {
                    Fonte::Modrinth => mr.extend(categoria.modrinth.clone()),
                    Fonte::CurseForge => cf.extend(categoria.curseforge),
                }
            }
        }
        filtros
    }
}

fn diretorio_conteudo(tipo: &str) -> &'static str {
    match tipo {
        "resourcepack" => "resourcepacks",
        "shader" => "shaders",
        _ => "mods",
    }
}

pub(super) fn tipo_projeto(categoria: &str) -> &'static str {
    match categoria {
        "resourcepacks" => "resourcepack",
        "shaders" => "shader",
        _ => "mod",
    }
}

impl Launcher {
    pub(in crate::interface) fn abrir_busca_instancia(
        &mut self,
        categoria: &'static str,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Pagina::Instancia(id) = self.pagina.clone() else {
            return;
        };
        let tipo = tipo_projeto(categoria);
        if !self.buscas_instancias.contains_key(&id) {
            let campo = cx.new(|cx| {
                InputState::new(janela, cx).placeholder("Buscar no Modrinth e CurseForge...")
            });
            let destino = id.clone();
            cx.subscribe(&campo, move |tela, _, evento, cx| match evento {
                InputEvent::Change => tela.agendar_busca_instancia(&destino, cx),
                InputEvent::PressEnter { .. } => tela.buscar_conteudo_online(&destino, false, cx),
                _ => {}
            })
            .detach();
            self.buscas_instancias
                .insert(id.clone(), Busca::nova(campo, tipo));
        }
        self.navegar(Pagina::BuscaInstancia(id.clone()), cx);
        if self
            .buscas_instancias
            .get(&id)
            .is_some_and(|busca| busca.consulta.is_nil() || busca.tipo != tipo)
        {
            self.mudar_tipo_busca(&id, tipo, cx);
        } else {
            self.atualizar_instalados_busca(&id, cx);
        }
    }

    pub(super) fn voltar_busca_instancia(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Pagina::BuscaInstancia(id) = &self.pagina else {
            return;
        };
        let instalada = Pagina::Instancia(id.clone());
        if self.anteriores.last() == Some(&instalada) {
            self.voltar(&crate::interface::Voltar, janela, cx);
        } else {
            self.navegar(instalada, cx);
        }
    }

    pub(super) fn mudar_tipo_busca(
        &mut self,
        id: &str,
        tipo: &'static str,
        cx: &mut Context<Self>,
    ) {
        let Some(busca) = self.buscas_instancias.get_mut(id) else {
            return;
        };
        if busca.tipo != tipo {
            busca.tipo = tipo;
            busca.inclui.clear();
            busca.nega.clear();
        }
        if busca.filtros {
            self.buscar_categorias_instancia(id, cx);
        }
        self.buscar_conteudo_online(id, false, cx);
        self.atualizar_instalados_busca(id, cx);
    }

    fn atualizar_instalados_busca(&mut self, id: &str, cx: &mut Context<Self>) {
        let (Some(estado), Some(busca)) = (self.estado.clone(), self.buscas_instancias.get_mut(id))
        else {
            return;
        };
        let tipo = busca.tipo;
        let id = id.to_owned();
        let destino = id.clone();
        let consulta = Uuid::new_v4();
        busca.consulta_instalados = consulta;
        let tarefa = self.runtime.spawn_blocking(move || {
            let (_, arquivos) = listar_instalados(&destino, diretorio_conteudo(tipo), &estado)?;
            let nomes: HashSet<_> = arquivos
                .iter()
                .flat_map(|a| {
                    std::iter::once(a.file_name.as_str())
                        .chain(a.file_name.strip_suffix(".disabled"))
                })
                .map(str::to_owned)
                .collect();
            Ok::<_, String>((nomes, IndiceInstalados::novo(arquivos)))
        });
        cx.spawn(async move |tela, cx| {
            let Ok(Ok((nomes, instalados))) = tarefa.await else {
                return;
            };
            let _ = tela.update(cx, |tela, cx| {
                if let Some(busca) = tela
                    .buscas_instancias
                    .get_mut(&id)
                    .filter(|b| b.consulta_instalados == consulta)
                {
                    busca.arquivos_instalados.retain(|_, (categoria, nome)| {
                        *categoria != diretorio_conteudo(tipo) || nomes.contains(nome.as_str())
                    });
                    busca.instalados.insert(tipo, instalados);
                    busca.atualizar_grupos();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn agendar_busca_instancia(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(busca) = self.buscas_instancias.get_mut(id) else {
            return;
        };
        let consulta = Uuid::new_v4();
        busca.consulta = consulta;
        let id = id.to_owned();
        cx.spawn(async move |tela, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let _ = tela.update(cx, |tela, cx| {
                if tela
                    .buscas_instancias
                    .get(&id)
                    .is_some_and(|b| b.consulta == consulta)
                {
                    tela.buscar_conteudo_online(&id, false, cx);
                }
            });
        })
        .detach();
    }

    pub(in crate::interface) fn buscar_conteudo_online(
        &mut self,
        id: &str,
        acumular: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(instancia) = self.instancias.iter().find(|i| i.id == id) else {
            return;
        };
        let favoritos = if acumular {
            Vec::new()
        } else {
            self.projetos_favoritos().to_vec()
        };
        let Some(busca) = self.buscas_instancias.get_mut(id) else {
            return;
        };
        if acumular && (busca.buscando || !busca.mais.contains(&true)) {
            return;
        }
        if !acumular {
            busca.offsets = [0; 2];
            busca.mais = if busca.fontes == [false; 2] {
                [true; 2]
            } else {
                busca.fontes
            };
            busca
                .posicao
                .set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
            busca.resultados.clear();
            busca.grupos.clear();
            for imagem in busca.icones.drain().filter_map(|(_, imagem)| imagem) {
                cx.drop_image(imagem, None);
            }
            busca.erros.clear();
        }
        let consulta = Uuid::new_v4();
        busca.consulta = consulta;
        let tipo = busca.tipo;
        let termo = busca.campo.read(cx).value().trim().to_owned();
        let fontes: Vec<_> = Fonte::TODAS
            .into_iter()
            .filter(|f| {
                (busca.fontes == [false; 2] || busca.fontes[f.indice()]) && busca.mais[f.indice()]
            })
            .collect();
        let limite = if fontes.len() > 1 { 50 } else { PAGINA };
        let pedidos: Vec<_> = fontes
            .into_iter()
            .map(|f| (f, busca.parametros(f, instancia, limite)))
            .collect();
        busca.buscando = true;
        let termo_local = termo.to_lowercase();
        let tarefa = self.runtime.spawn(async move {
            futures::future::join_all(pedidos.into_iter().map(|(fonte, filtros)| {
                let termo = termo.clone();
                async move {
                    let resultado = mods_conteudo::search_mods_online(
                        termo,
                        Some(fonte.plataforma()),
                        Some(tipo.into()),
                        Some(filtros),
                    )
                    .await;
                    (fonte, resultado)
                }
            }))
            .await
        });
        let id = id.to_owned();
        cx.spawn(async move |tela, cx| {
            let resposta = tarefa.await;
            let _ = tela.update(cx, |tela, cx| {
                let busca = tela
                    .buscas_instancias
                    .get_mut(&id)
                    .filter(|b| b.consulta == consulta)?;
                busca.buscando = false;
                match resposta {
                    Ok(paginas) => {
                        if paginas.iter().any(|(_, pagina)| pagina.is_ok()) {
                            busca.anexar_favoritos(favoritos, &termo_local);
                        }
                        busca.anexar_paginas(tipo, paginas);
                        busca.atualizar_grupos();
                    }
                    Err(erro) => busca.erros.push(erro.to_string()),
                }
                cx.notify();
                tela.carregar_icones_busca(id, cx);
                Some(())
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::interface) fn liberar_buscas_ocultas(&mut self, cx: &mut Context<Self>) {
        for (id, busca) in &mut self.buscas_instancias {
            if matches!(&self.pagina, Pagina::BuscaInstancia(visivel) if visivel == id) {
                continue;
            }
            for imagem in busca.icones.drain().filter_map(|(_, imagem)| imagem) {
                cx.drop_image(imagem, None);
            }
        }
    }

    pub(in crate::interface) fn carregar_icones_busca(
        &mut self,
        id: String,
        cx: &mut Context<Self>,
    ) {
        if !matches!(&self.pagina, Pagina::BuscaInstancia(visivel) if visivel == &id) {
            return;
        }
        let Some(busca) = self.buscas_instancias.get_mut(&id) else {
            return;
        };
        let imagens: Vec<_> = busca
            .resultados
            .iter()
            .filter_map(|projeto| {
                let chave = projeto.chave();
                if projeto.icon_url.is_empty() || busca.icones.contains_key(&chave) {
                    return None;
                }
                busca.icones.insert(chave.clone(), None);
                Some((chave, projeto.icon_url.clone()))
            })
            .collect();
        if imagens.is_empty() {
            return;
        }
        let carregar = assets::carregador_miniaturas(self.runtime.clone(), 128);
        cx.spawn(async move |tela, cx| {
            #[cfg(all(target_os = "linux", target_env = "gnu"))]
            let lote_grande = imagens.len() >= 6;
            let mut imagens = futures::stream::iter(imagens)
                .map(carregar)
                .buffer_unordered(6)
                .ready_chunks(6);
            while let Some(lote) = imagens.next().await {
                let ativo = tela.update(cx, |tela, cx| {
                    let Some(busca) = tela.buscas_instancias.get_mut(&id) else {
                        return false;
                    };
                    if busca.icones.is_empty() {
                        return false;
                    }
                    let mut mudou = false;
                    for (chave, imagem) in lote.into_iter().flatten() {
                        let Some(imagem) = imagem else { continue };
                        if let Some(slot) =
                            busca.icones.get_mut(&chave).filter(|slot| slot.is_none())
                        {
                            *slot = Some(imagem);
                            mudou = true;
                        }
                    }
                    if mudou
                        && matches!(&tela.pagina, Pagina::BuscaInstancia(visivel) if visivel == &id)
                    {
                        cx.notify();
                    }
                    true
                });
                if !matches!(ativo, Ok(true)) {
                    break;
                }
            }
            #[cfg(all(target_os = "linux", target_env = "gnu"))]
            if lote_grande {
                cx.background_executor()
                    .spawn(async { crate::interface::memoria_linux::devolver_blocos_livres() })
                    .detach();
            }
        })
        .detach();
        cx.notify();
    }

    fn buscar_categorias_instancia(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(busca) = self.buscas_instancias.get_mut(id) else {
            return;
        };
        if busca.fonte_unica().is_none()
            || busca
                .categorias
                .get(busca.tipo)
                .is_some_and(|r| !matches!(r, Some(Err(_))))
        {
            return;
        }
        let tipo = busca.tipo;
        busca.categorias.insert(tipo, None);
        let tarefa = self
            .runtime
            .spawn(mods_conteudo::listar_categorias_busca_online(Some(
                tipo.into(),
            )));
        let id = id.to_owned();
        cx.spawn(async move |tela, cx| {
            let resposta = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                if let Some(busca) = tela.buscas_instancias.get_mut(&id) {
                    busca.categorias.insert(tipo, Some(resposta));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn selecionar_conteudo_online(
        &mut self,
        id: &str,
        projeto: ProjetoFavorito,
        cx: &mut Context<Self>,
    ) {
        let Some(busca) = self.buscas_instancias.get_mut(id) else {
            return;
        };
        if busca.planejando || busca.instalando || busca.ja_instalado(&projeto) {
            return;
        }
        if let Some(indice) = busca
            .selecao
            .iter()
            .position(|p| p.chave() == projeto.chave())
        {
            busca.selecao.remove(indice);
        } else if let Some(anterior) = busca.selecao.iter_mut().find(|p| correspondem(p, &projeto))
        {
            *anterior = projeto;
        } else if busca.selecao.len() < LIMITE_SELECAO {
            busca.selecao.push(projeto);
        }
        cx.notify();
    }

    fn revisar_selecao_online(
        &mut self,
        id: &str,
        direto: Option<ProjetoFavorito>,
        cx: &mut Context<Self>,
    ) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let Some(busca) = self.buscas_instancias.get_mut(id) else {
            return;
        };
        if busca.planejando || self.operacao.is_some() {
            return;
        }
        let selecao = direto
            .as_ref()
            .map(std::slice::from_ref)
            .unwrap_or(&busca.selecao);
        let itens: Vec<_> = selecao
            .iter()
            .filter(|p| !busca.ja_instalado(p))
            .map(|p| SelecaoInstalacaoConteudo {
                id: p.id.clone(),
                nome: p.title.clone(),
                icone_url: Some(p.icon_url.clone()),
                tipo_projeto: p.tipo.clone(),
                plataforma: if p.source == "curseforge" {
                    ModPlatform::CurseForge
                } else {
                    ModPlatform::Modrinth
                },
            })
            .collect();
        if itens.is_empty() {
            return;
        }
        let consulta = Uuid::new_v4();
        busca.direto = direto.as_ref().map(ProjetoFavorito::chave);
        if direto.is_none() {
            busca.revisao = Some(Revisao::nova(consulta));
        }
        busca.planejando = true;
        busca.mensagem = None;
        let id = id.to_owned();
        let destino = id.clone();
        let tarefa = self.runtime.spawn(async move {
            mods_conteudo::planejar_instalacao_conteudo(destino, itens, &estado).await
        });
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                let Some(busca) = tela.buscas_instancias.get_mut(&id) else {
                    return;
                };
                if direto.is_none()
                    && !busca
                        .revisao
                        .as_ref()
                        .is_some_and(|r| r.consulta == consulta)
                {
                    return;
                }
                busca.planejando = false;
                match resultado {
                    Ok(plano) if direto.is_some() && !plano.itens.is_empty() => {
                        tela.instalar_selecao_online(&id, Arc::new(plano), cx);
                    }
                    Ok(plano) if direto.is_some() => {
                        busca.direto = None;
                        busca.mensagem = Some(
                            plano
                                .falhas
                                .into_iter()
                                .map(|f| format!("{} · {}", f.nome, f.motivo))
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                    }
                    Ok(plano) => {
                        if let Some(r) = &mut busca.revisao {
                            r.plano = Arc::new(plano);
                        }
                        tela.carregar_icones_revisao(&id, consulta, cx);
                    }
                    Err(erro) => {
                        busca.direto = None;
                        if let Some(r) = &mut busca.revisao {
                            r.erro = Some(erro);
                        } else {
                            busca.mensagem = Some(erro);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn instalar_selecao_online(
        &mut self,
        id: &str,
        plano: std::sync::Arc<PlanoInstalacaoConteudo>,
        cx: &mut Context<Self>,
    ) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let Some(busca) = self.buscas_instancias.get_mut(id) else {
            return;
        };
        if self.operacao.is_some() {
            return;
        }
        if estado.obter_pid_instancia(id).is_some() {
            busca.direto = None;
            let erro = "Feche o jogo antes de instalar conteúdo.".to_owned();
            if let Some(r) = &mut busca.revisao {
                r.erro = Some(erro);
            } else {
                busca.mensagem = Some(erro);
            }
            cx.notify();
            return;
        }
        if plano.itens.is_empty() {
            return;
        }
        busca.instalando = true;
        self.operacao = Some("instalar-busca-instancia".into());
        let id = id.to_owned();
        let alvo = id.clone();
        let (enviar, mut receber) = tokio::sync::mpsc::unbounded_channel();
        let tarefa = self.runtime.spawn(async move {
            let mut pendentes: HashSet<_> = plano.falhas.iter().map(|f| f.chave.clone()).collect();
            let mut falhas: Vec<_> = plano
                .falhas
                .iter()
                .map(|f| (f.nome.clone(), f.motivo.clone()))
                .collect();
            let mut concluidos = HashSet::new();
            let mut instalados = HashMap::new();
            let total = plano.itens.len();
            for (indice, item) in plano.itens.iter().enumerate() {
                if item.selecoes.iter().all(|chave| pendentes.contains(chave)) {
                    continue;
                }
                let informar = |percentual: u8| {
                    let _ = enviar.send(Progresso::novo(&item.nome, indice, total, percentual));
                };
                informar(0);
                let (progresso, mut atualizacoes) = tokio::sync::mpsc::unbounded_channel();
                let categoria = diretorio_conteudo(&item.tipo_projeto);
                let instalar = mods_conteudo::install_project_file(
                    alvo.clone(),
                    item.tipo_projeto.clone(),
                    item.download_url.clone(),
                    item.nome_arquivo.clone(),
                    &estado,
                    Some(progresso),
                );
                let relatar = async {
                    while let Some(atualizacao) = atualizacoes.recv().await {
                        informar(atualizacao.porcentagem);
                    }
                };
                let (resultado, ()) = tokio::join!(instalar, relatar);
                match resultado {
                    Ok(nome) => {
                        informar(100);
                        if item.selecionado {
                            concluidos.insert(item.chave.clone());
                        }
                        instalados.insert(item.chave.clone(), (categoria, nome));
                    }
                    Err(erro) => {
                        falhas.push((item.nome.clone(), erro));
                        pendentes.extend(item.selecoes.iter().cloned());
                    }
                }
            }
            concluidos.retain(|id| !pendentes.contains(id));
            (concluidos, instalados, falhas)
        });
        cx.spawn(async move |tela, cx| {
            while let Some(progresso) = receber.recv().await {
                let _ = tela.update(cx, |tela, cx| {
                    if let Some(busca) = tela.buscas_instancias.get_mut(&id) {
                        busca.progresso = Some(progresso);
                        cx.notify();
                    }
                });
            }
            let (concluidos, instalados, falhas) = tarefa.await.unwrap_or_else(|e| {
                (
                    HashSet::new(),
                    HashMap::new(),
                    vec![("Instalação".into(), e.to_string())],
                )
            });
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                if let Some(busca) = tela.buscas_instancias.get_mut(&id) {
                    busca.instalando = false;
                    busca.progresso = None;
                    busca.arquivos_instalados.extend(instalados);
                    busca.atualizar_grupos();
                    busca.selecao.retain(|p| {
                        !concluidos.contains(&format!("{}:project:{}", p.source, p.id))
                    });
                    busca.direto = None;
                    if falhas.is_empty() {
                        busca.revisao = None;
                        busca.mensagem = Some("Conteúdo instalado.".into());
                    } else if let Some(r) = &mut busca.revisao {
                        r.plano = Arc::default();
                        r.falhas = falhas;
                    } else {
                        busca.mensagem = Some(
                            falhas
                                .into_iter()
                                .map(|(n, e)| format!("{n} · {e}"))
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                    }
                }
                tela.atualizar_instalados_busca(&id, cx);
                if tela.pagina == Pagina::Instancia(id) {
                    tela.atualizar_detalhe(cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

struct GrupoResultado {
    principal: usize,
    alternativa: Option<usize>,
    instalado: bool,
}

// Os índices continuam válidos até a próxima alteração dos resultados.
// A seleção e os favoritos continuam sendo consultados a cada quadro.
fn agrupar_resultados(
    projetos: &[ProjetoFavorito],
    downloads: bool,
    instalado: impl Fn(&ProjetoFavorito) -> bool,
) -> Vec<GrupoResultado> {
    let mut grupos: Vec<GrupoResultado> = Vec::new();
    let nomes: Vec<_> = projetos
        .iter()
        .map(super::super::filtros_catalogo::Identidade::nova)
        .collect();
    for (indice, projeto) in projetos.iter().enumerate() {
        if let Some(grupo) = grupos.iter_mut().find(|grupo| {
            grupo.alternativa.is_none() && nomes[grupo.principal].corresponde(&nomes[indice])
        }) {
            grupo.instalado |= instalado(projeto);
            grupo.alternativa = Some(if projeto.source == "modrinth" {
                std::mem::replace(&mut grupo.principal, indice)
            } else {
                indice
            });
        } else {
            grupos.push(GrupoResultado {
                principal: indice,
                alternativa: None,
                instalado: instalado(projeto),
            });
        }
    }
    if downloads {
        grupos.sort_by_cached_key(|g| {
            let a = projetos[g.principal].downloads.unwrap_or(0);
            let b = g
                .alternativa
                .and_then(|i| projetos[i].downloads)
                .unwrap_or(0);
            std::cmp::Reverse(a.saturating_add(b))
        });
    }
    grupos
}

impl Busca {
    fn atualizar_grupos(&mut self) {
        self.grupos = agrupar_resultados(
            &self.resultados,
            ORDENACOES[self.ordenacao].0 == "downloads",
            |p| self.ja_instalado(p),
        );
    }

    fn ja_instalado(&self, projeto: &ProjetoFavorito) -> bool {
        self.arquivos_instalados
            .contains_key(&format!("{}:project:{}", projeto.source, projeto.id))
            || self
                .instalados
                .get(projeto.tipo.as_str())
                .is_some_and(|indice| indice.contem(projeto))
    }

    fn anexar_favoritos(&mut self, favoritos: Vec<ProjetoFavorito>, termo: &str) {
        let ativos = self.fontes;
        let novos: Vec<_> = favoritos
            .into_iter()
            .filter(|projeto| {
                let fonte = match projeto.source.as_str() {
                    "modrinth" => Fonte::Modrinth,
                    "curseforge" => Fonte::CurseForge,
                    _ => return false,
                };
                projeto.tipo == self.tipo
                    && (ativos == [false; 2] || ativos[fonte.indice()])
                    && (termo.is_empty()
                        || format!("{} {}", projeto.title, projeto.author)
                            .to_lowercase()
                            .contains(termo))
                    && !self.ja_instalado(projeto)
            })
            .collect();
        self.resultados.extend(novos);
    }

    fn anexar_paginas(
        &mut self,
        tipo: &str,
        paginas: Vec<(Fonte, Result<Vec<ModSearchResult>, String>)>,
    ) {
        let mut principais = [Vec::new(), Vec::new()];
        let mut complementos = [Vec::new(), Vec::new()];
        for (fonte, resultado) in paginas {
            let indice = fonte.indice();
            match resultado {
                Ok(itens) => {
                    self.mais[indice] = itens.len() >= PAGINA;
                    self.offsets[indice] += itens.len().min(PAGINA) as u32;
                    for (posicao, item) in itens.into_iter().enumerate() {
                        if item.oculto_por_categoria {
                            continue;
                        }
                        if let Some(projeto) = item_do_resultado(&item, tipo) {
                            if posicao < PAGINA {
                                principais[indice].push(projeto);
                            } else {
                                complementos[indice].push(projeto);
                            }
                        }
                    }
                }
                Err(erro) => {
                    self.mais[indice] = false;
                    self.erros.push(erro);
                }
            }
        }
        let mut chaves: HashSet<_> = self.resultados.iter().map(ProjetoFavorito::chave).collect();
        let tamanho = principais.iter().map(Vec::len).max().unwrap_or(0);
        for indice in 0..tamanho {
            for projeto in principais.iter().filter_map(|fonte| fonte.get(indice)) {
                if chaves.insert(projeto.chave()) {
                    self.resultados.push(projeto.clone());
                }
            }
        }
        for (fonte, projetos) in complementos.into_iter().enumerate() {
            for projeto in projetos {
                if principais[1 - fonte]
                    .iter()
                    .any(|p| correspondem(p, &projeto))
                    && chaves.insert(projeto.chave())
                {
                    self.resultados.push(projeto);
                }
            }
        }
    }
}

// Guarde somente os campos usados na busca, sem reter os metadados
// completos de cada arquivo da instância entre as consultas.
#[derive(Default)]
struct IndiceInstalados {
    projetos: HashMap<String, HashSet<String>>,
    nomes: Vec<String>,
    compactos: Vec<String>,
}

impl IndiceInstalados {
    fn novo(arquivos: Vec<ArquivoInstalado>) -> Self {
        let mut indice = Self::default();
        for arquivo in arquivos {
            if let Some(dados) = arquivo.identificacao {
                if let (Some(fonte), Some(id)) = (dados.source, dados.project_id) {
                    indice.projetos.entry(fonte).or_default().insert(id);
                }
            }
            indice.adicionar_nome(&arquivo.file_name);
        }
        indice.nomes.sort_unstable();
        indice.compactos.sort_unstable();
        indice
    }

    fn normalizar(texto: &str) -> String {
        texto
            .to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|parte| !parte.is_empty())
            .collect::<Vec<_>>()
            .join("-")
    }

    fn adicionar_nome(&mut self, nome: &str) {
        let arquivo = nome.to_lowercase();
        let arquivo = arquivo.strip_suffix(".disabled").unwrap_or(&arquivo);
        let arquivo = arquivo
            .strip_suffix(".jar")
            .or_else(|| arquivo.strip_suffix(".zip"))
            .unwrap_or(arquivo);
        let nome = Self::normalizar(arquivo);
        self.compactos.push(nome.replace('-', ""));
        self.nomes.push(nome);
    }

    fn contem(&self, projeto: &ProjetoFavorito) -> bool {
        self.projetos
            .get(&projeto.source)
            .is_some_and(|ids| ids.contains(&projeto.id))
            || self.contem_slug(&projeto.slug)
    }

    fn contem_slug(&self, slug: &str) -> bool {
        let slug = Self::normalizar(slug);
        if slug.is_empty() {
            return false;
        }
        let i = self.nomes.partition_point(|nome| nome < &slug);
        if self.nomes.get(i).is_some_and(|nome| {
            nome == &slug
                || nome
                    .strip_prefix(&slug)
                    .is_some_and(|resto| resto.starts_with('-'))
        }) {
            return true;
        }
        let compacto = slug.replace('-', "");
        if compacto.len() < 4 {
            return false;
        }
        let i = self.compactos.partition_point(|nome| nome < &compacto);
        self.compactos
            .get(i)
            .is_some_and(|nome| nome.starts_with(&compacto))
    }
}

#[test]
fn indice_preserva_extensoes_versoes_e_slugs_curtos() {
    let mut indice = IndiceInstalados::default();
    indice.adicionar_nome("AB-1.0.jar.disabled");
    indice.adicionar_nome("MeuModV2.zip");
    assert!(indice.contem_slug("ab"));
    assert!(indice.contem_slug("meu-mod"));
    assert!(!indice.contem_slug("a"));
    assert!(!indice.contem_slug("meu"));
    assert!(!indice.contem_slug(""));
}

#[test]
fn agrupa_fontes_preservando_instalacao_e_prioridade_modrinth() {
    let projeto = |source: &str, title: &str, downloads: u64| -> ProjetoFavorito {
        serde_json::from_value(serde_json::json!({"source": source, "title": title, "id":title, "type":"mod", "downloads": downloads})).unwrap()
    };
    let projetos = [
        projeto("modrinth", "Outro", 8),
        projeto("curseforge", "Meu Mod", 5),
        projeto("modrinth", "Meu-Mod", 4),
        projeto("modrinth", "Meu Mod", 1),
    ];
    let grupos = agrupar_resultados(&projetos, true, |p| p.source == "curseforge");
    assert_eq!(grupos.len(), 3);
    assert_eq!((grupos[0].principal, grupos[0].alternativa), (2, Some(1)));
    assert!(grupos[0].instalado);
    assert_eq!(grupos[1].principal, 0);
    assert!(!grupos[1].instalado);
}
