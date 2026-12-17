use std::{collections::HashMap, sync::Arc, time::Duration};

use gpui::{
    AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable, Image, SharedString, Window,
};
use gpui_component::{
    input::{InputEvent, InputState},
    select::{SelectEvent, SelectItem, SelectState},
    IndexPath,
};
use tokio::task::AbortHandle;

use crate::{
    aplicacao::{
        instancias_basicas,
        servidores_catalogo::{self, Consulta, Fonte, Ordenacao, Resultado, Servidor, Tipo},
    },
    comandos::{instancia_sistema, progresso_operacao::ProgressoOperacao},
};

use crate::interface::{assets, Launcher, Pagina};

mod tela;

#[derive(Clone)]
struct Opcao<T> {
    valor: T,
    titulo: SharedString,
}

impl<T: Clone + PartialEq> SelectItem for Opcao<T> {
    type Value = T;

    fn title(&self) -> SharedString {
        self.titulo.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.valor
    }
}

type Seletor<T> = Entity<SelectState<Vec<Opcao<T>>>>;

struct ModalServidor {
    servidor: Arc<Servidor>,
    jogar: bool,
    instancia: Seletor<String>,
    selecionada: Option<String>,
    tem_destinos: bool,
    foco_anterior: Option<FocusHandle>,
    foco_cancelar: FocusHandle,
    foco_confirmar: FocusHandle,
    gravando: bool,
    erro: Option<String>,
}

struct Preparacao {
    servidor: Arc<Servidor>,
    nome: String,
    progresso: Option<ProgressoOperacao>,
}

pub(super) struct ExplorarServidores {
    busca: Entity<InputState>,
    fonte: Seletor<Fonte>,
    tipo: Seletor<Tipo>,
    ordenacao: Seletor<Ordenacao>,
    consulta: Consulta,
    resultado: Option<Result<Resultado, String>>,
    entrada: super::entrada::Entrada,
    geracao: u64,
    tarefa: Option<AbortHandle>,
    icones: HashMap<String, Arc<Image>>,
    modal: Option<ModalServidor>,
    aviso: Option<(String, Result<String, String>)>,
    preparacao: Option<Preparacao>,
}

fn seletor<T: Clone + PartialEq + 'static>(
    opcoes: impl IntoIterator<Item = (T, SharedString)>,
    indice: Option<usize>,
    janela: &mut Window,
    cx: &mut Context<Launcher>,
) -> Seletor<T> {
    let opcoes = opcoes
        .into_iter()
        .map(|(valor, titulo)| Opcao { valor, titulo })
        .collect();
    cx.new(|cx| SelectState::new(opcoes, indice.map(IndexPath::new), janela, cx))
}

impl ExplorarServidores {
    pub(super) fn novo(janela: &mut Window, cx: &mut Context<Launcher>) -> Self {
        let busca = cx.new(|cx| InputState::new(janela, cx).placeholder("Pesquisar servidores..."));
        cx.subscribe(&busca, |tela, campo, evento, cx| {
            if !matches!(evento, InputEvent::Change | InputEvent::PressEnter { .. }) {
                return;
            }
            let estado = &mut tela.explorar.servidores;
            estado.consulta.busca = campo.read(cx).value().to_string();
            estado.consulta.pagina = 0;
            tela.consultar_servidores(cx);
        })
        .detach();
        let fonte = seletor(
            [
                (Fonte::Todas, "Todas as fontes".into()),
                (Fonte::Dome, "Dome".into()),
                (Fonte::Modrinth, "Modrinth".into()),
            ],
            Some(0),
            janela,
            cx,
        );
        cx.subscribe_in(
            &fonte,
            janela,
            |tela, _, SelectEvent::Confirm(valor), janela, cx| {
                let Some(fonte) = *valor else { return };
                let estado = &mut tela.explorar.servidores;
                estado.consulta.fonte = fonte;
                estado.consulta.pagina = 0;
                if fonte == Fonte::Dome {
                    estado.consulta.tipo = Tipo::Todos;
                    estado.tipo.update(cx, |seletor, cx| {
                        seletor.set_selected_index(Some(IndexPath::new(0)), janela, cx)
                    });
                }
                tela.consultar_servidores(cx);
            },
        )
        .detach();
        let tipo = seletor(
            [
                (Tipo::Todos, "Todos os tipos".into()),
                (Tipo::Vanilla, "Vanilla".into()),
                (Tipo::Modpack, "Modpack".into()),
            ],
            Some(0),
            janela,
            cx,
        );
        cx.subscribe(&tipo, |tela, _, SelectEvent::Confirm(valor), cx| {
            let Some(tipo) = *valor else { return };
            let consulta = &mut tela.explorar.servidores.consulta;
            consulta.tipo = tipo;
            consulta.pagina = 0;
            tela.consultar_servidores(cx);
        })
        .detach();
        let ordenacao = seletor(
            [
                (Ordenacao::Relevancia, "Relevância".into()),
                (Ordenacao::Jogadores, "Jogadores online".into()),
                (Ordenacao::MaisJogados, "Mais jogados".into()),
            ],
            Some(0),
            janela,
            cx,
        );
        cx.subscribe(&ordenacao, |tela, _, SelectEvent::Confirm(valor), cx| {
            let Some(ordenacao) = *valor else { return };
            let consulta = &mut tela.explorar.servidores.consulta;
            consulta.ordenacao = ordenacao;
            consulta.pagina = 0;
            tela.consultar_servidores(cx);
        })
        .detach();

        Self {
            busca,
            fonte,
            tipo,
            ordenacao,
            consulta: Consulta::default(),
            resultado: None,
            entrada: Default::default(),
            geracao: 0,
            tarefa: None,
            icones: HashMap::new(),
            modal: None,
            aviso: None,
            preparacao: None,
        }
    }

    fn cancelar_consulta(&mut self) {
        if let Some(tarefa) = self.tarefa.take() {
            tarefa.abort();
        }
        self.geracao += 1;
    }

    pub(super) fn ocultar(&mut self) {
        self.cancelar_consulta();
        if self.modal.as_ref().is_some_and(|modal| !modal.gravando) {
            self.modal = None;
        }
    }
}

impl Launcher {
    pub(super) fn consultar_servidores(&mut self, cx: &mut Context<Self>) {
        if self.pagina != Pagina::Explorar || self.explorar.tipo != "server" {
            return;
        }
        let estado = &mut self.explorar.servidores;
        estado.cancelar_consulta();
        estado.resultado = None;
        let geracao = estado.geracao;
        let consulta = estado.consulta.clone();
        let tarefa = self.runtime.spawn(async move {
            tokio::time::sleep(Duration::from_millis(250)).await;
            servidores_catalogo::consultar(consulta).await
        });
        estado.tarefa = Some(tarefa.abort_handle());
        let runtime = self.runtime.clone();
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let imagens = resultado
                .as_ref()
                .ok()
                .into_iter()
                .flat_map(|pagina| &pagina.servidores)
                .filter_map(|servidor| Some((servidor.chave(), servidor.icon_url.clone()?)))
                .collect::<Vec<_>>();
            let pendentes = tela
                .update(cx, |tela, cx| {
                    let estado = &mut tela.explorar.servidores;
                    if estado.geracao != geracao {
                        return None;
                    }
                    estado.tarefa = None;
                    let sem_pagina = resultado.as_ref().is_ok_and(|r| {
                        estado.consulta.pagina > 0
                            && estado.consulta.pagina >= r.total_paginas
                            && r.servidores.is_empty()
                            && !r.falha_parcial
                    });
                    if sem_pagina {
                        estado.consulta.pagina = 0;
                        tela.consultar_servidores(cx);
                        return None;
                    }
                    estado.entrada = Default::default();
                    estado.resultado = Some(resultado);
                    estado
                        .icones
                        .retain(|chave, _| imagens.iter().any(|(id, _)| id == chave));
                    cx.notify();
                    Some(
                        imagens
                            .into_iter()
                            .filter(|(id, _)| !estado.icones.contains_key(id))
                            .collect::<Vec<_>>(),
                    )
                })
                .ok()
                .flatten();
            let Some(pendentes) = pendentes else { return };
            use futures::StreamExt;
            let mut imagens = futures::stream::iter(pendentes)
                .map(|(chave, url)| {
                    runtime.spawn(async move { (chave, assets::baixar_miniatura(&url, 192).await) })
                })
                .buffer_unordered(6);
            while let Some(Ok((chave, imagem))) = imagens.next().await {
                let Some(imagem) = imagem else { continue };
                if !tela
                    .update(cx, |tela, cx| {
                        let estado = &mut tela.explorar.servidores;
                        if estado.geracao != geracao {
                            return false;
                        }
                        estado.icones.insert(chave, imagem);
                        cx.notify();
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    pub(in crate::interface) fn fechar_modal_servidor(
        &mut self,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let estado = &mut self.explorar.servidores;
        let Some(modal) = &estado.modal else {
            return false;
        };
        if !modal.gravando {
            if let Some(foco) = &modal.foco_anterior {
                foco.focus(janela);
            }
            estado.modal = None;
            cx.notify();
        }
        true
    }

    fn escolher_instancia_servidor(
        &mut self,
        servidor: Arc<Servidor>,
        jogar: bool,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let destinos = self
            .instancias
            .iter()
            .filter(|instancia| !jogar || servidor.compativel(instancia))
            .map(|instancia| {
                (
                    instancia.id.clone(),
                    format!("{} · {}", instancia.name, instancia.version).into(),
                )
            })
            .collect::<Vec<_>>();
        let tem_destinos = !destinos.is_empty();
        let foco_anterior = janela.focused(cx);
        let foco_cancelar = cx.focus_handle();
        let foco_confirmar = cx.focus_handle();
        let instancia = seletor(destinos, None, janela, cx);
        cx.subscribe(
            &instancia,
            |tela, entidade, SelectEvent::Confirm(id), cx| {
                if let Some(modal) = &mut tela.explorar.servidores.modal {
                    if modal.instancia == entidade {
                        modal.selecionada.clone_from(id);
                        modal.erro = None;
                        cx.notify();
                    }
                }
            },
        )
        .detach();
        if tem_destinos {
            instancia.read(cx).focus_handle(cx).focus(janela);
        } else {
            foco_cancelar.focus(janela);
        }
        let estado = &mut self.explorar.servidores;
        estado.aviso = None;
        estado.modal = Some(ModalServidor {
            servidor,
            jogar,
            instancia,
            selecionada: None,
            tem_destinos,
            foco_anterior,
            foco_cancelar,
            foco_confirmar,
            gravando: false,
            erro: None,
        });
        cx.notify();
    }

    fn confirmar_instancia_servidor(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(modal) = &mut self.explorar.servidores.modal else {
            return;
        };
        if modal.gravando {
            return;
        }
        let Some(id) = modal.selecionada.clone() else {
            return;
        };
        let Some(endereco) = modal.servidor.endereco().map(str::to_owned) else {
            return;
        };
        if !self.instancias.iter().any(|instancia| {
            instancia.id == id && (!modal.jogar || modal.servidor.compativel(instancia))
        }) {
            modal.erro = Some("A instância selecionada não está mais disponível.".into());
            cx.notify();
            return;
        }
        if self.operacao.is_some() {
            modal.erro = Some("Aguarde a operação da instância antes de continuar.".into());
            cx.notify();
            return;
        }
        if modal.jogar {
            self.fechar_modal_servidor(janela, cx);
            self.executar_jogo(id, Some(endereco), cx);
            cx.notify();
            return;
        }

        let Some(estado) = self.estado.clone() else {
            return;
        };
        let servidor = modal.servidor.clone();
        let nome = servidor.name.clone();
        let janela = janela.window_handle();
        let foco_anterior = modal.foco_anterior.clone();
        modal.gravando = true;
        modal.erro = None;
        self.operacao = Some("adicionar-servidor".into());
        let tarefa = self
            .runtime
            .spawn_blocking(move || instancia_sistema::add_server(id, nome, endereco, &estado));
        cx.spawn(async move |tela, cx| {
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                let catalogo = &mut tela.explorar.servidores;
                match resultado {
                    Ok(()) => {
                        catalogo.modal = None;
                        if let Some(foco) = foco_anterior {
                            cx.defer(move |app| {
                                let _ = janela.update(app, |_, janela, _| foco.focus(janela));
                            });
                        }
                        catalogo.aviso = Some((
                            servidor.chave(),
                            Ok("Servidor adicionado à instância.".into()),
                        ));
                    }
                    Err(erro) => {
                        if let Some(modal) = &mut catalogo.modal {
                            modal.gravando = false;
                            modal.erro = Some(erro);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn copiar_ip_servidor(&mut self, servidor: &Servidor, cx: &mut Context<Self>) {
        if let Some(endereco) = servidor.endereco() {
            cx.write_to_clipboard(ClipboardItem::new_string(endereco.to_owned()));
            self.explorar.servidores.aviso =
                Some((servidor.chave(), Ok("Endereço copiado.".into())));
            cx.notify();
        }
    }

    fn abrir_servidor_no_modrinth(&mut self, servidor: &Servidor, cx: &mut Context<Self>) {
        let mut url = url::Url::parse("https://modrinth.com/server/").expect("URL do Modrinth");
        let slug = servidor
            .slug
            .as_deref()
            .filter(|slug| !slug.is_empty())
            .unwrap_or(&servidor.project_id);
        if let Ok(mut segmentos) = url.path_segments_mut() {
            segmentos.pop_if_empty().push(slug);
        }
        let chave = servidor.chave();
        let tarefa = self
            .runtime
            .spawn_blocking(move || instancias_basicas::open_browser(url.into()));
        cx.spawn(async move |tela, cx| {
            let falhou = !tarefa.await.is_ok_and(|resultado| resultado.is_ok());
            let _ = tela.update(cx, |tela, cx| {
                tela.explorar.servidores.aviso =
                    falhou.then_some((chave, Err("Não foi possível concluir a ação.".into())));
                cx.notify();
            });
        })
        .detach();
    }

    fn jogar_servidor_com_modpack(&mut self, servidor: Arc<Servidor>, cx: &mut Context<Self>) {
        let erro = |tela: &mut Self, mensagem: &str, cx: &mut Context<Self>| {
            tela.explorar.servidores.aviso = Some((servidor.chave(), Err(mensagem.into())));
            cx.notify();
        };
        let Some((projeto, versao)) = servidor.modpack() else {
            erro(self, "O Modrinth não informou o modpack do servidor.", cx);
            return;
        };
        if self.conta.is_none() {
            self.abrir_login(cx);
            return;
        }
        let Some(versao) = versao else {
            erro(
                self,
                "O Modrinth não informou a versão exigida pelo servidor.",
                cx,
            );
            return;
        };
        if self.operacao.is_some() {
            erro(
                self,
                "Aguarde a operação da instância antes de continuar.",
                cx,
            );
            return;
        }
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let Some(endereco) = servidor.endereco().map(str::to_owned) else {
            return;
        };
        let catalogo = &mut self.explorar.servidores;
        catalogo.aviso = None;
        catalogo.preparacao = Some(Preparacao {
            servidor: servidor.clone(),
            nome: projeto.title.clone(),
            progresso: None,
        });
        self.operacao = Some("preparar-servidor".into());
        let (enviar, mut receber) = tokio::sync::mpsc::unbounded_channel();
        let tarefa = self.runtime.spawn(async move {
            servidores_catalogo::preparar_modpack(&estado, projeto, versao, Some(enviar)).await
        });
        cx.spawn(async move |tela, cx| {
            while let Some(progresso) = receber.recv().await {
                let _ = tela.update(cx, |tela, cx| {
                    if let Some(preparacao) = &mut tela.explorar.servidores.preparacao {
                        preparacao.progresso = Some(progresso);
                        cx.notify();
                    }
                });
            }
            let resultado = tarefa
                .await
                .map_err(|erro| erro.to_string())
                .and_then(|r| r);
            let _ = tela.update(cx, |tela, cx| {
                tela.operacao = None;
                tela.explorar.servidores.preparacao = None;
                match resultado {
                    Ok(id) => {
                        tela.recarregar_instancias(cx);
                        tela.executar_jogo(id, Some(endereco), cx);
                    }
                    Err(erro) => {
                        tela.explorar.servidores.aviso = Some((servidor.chave(), Err(erro)))
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
