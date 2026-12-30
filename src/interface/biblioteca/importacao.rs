use super::*;
use crate::aplicacao::importacao_exportacao::{
    InstanciaImportavelExterna as Externa, ProgressoImportacaoInstancia as Progresso,
    ResultadoImportacaoInstancia as Resultado,
};
use crate::comandos::progresso_operacao::ProgressoOperacao;
use std::collections::HashSet;
mod tela;

#[derive(Default, PartialEq)]
enum Modal {
    #[default]
    Fechado,
    Escolha,
    Externas,
}

#[derive(Default)]
pub(in crate::interface) struct Importacao {
    modal: Modal,
    consulta: u64,
    buscando: bool,
    dialogo: bool,
    pastas: Vec<String>,
    opcoes: Vec<Externa>,
    selecao: HashSet<String>,
    erro: Option<String>,
    arquivo: Option<ProgressoOperacao>,
    fila: Vec<(Externa, Progresso)>,
    resultado: Option<(String, Option<String>)>,
}

impl Importacao {
    pub(in crate::interface) fn em_curso(&self) -> bool {
        !self.fila.is_empty() || self.arquivo.is_some()
    }
    pub(super) fn rotulo(&self) -> String {
        if let Some((_, p)) = self.fila.iter().find(|(_, p)| p.etapa == "copiando") {
            format!("Importando {}%", p.porcentagem)
        } else if !self.fila.is_empty() {
            format!("Importando {}", self.fila.len())
        } else if self.em_curso() {
            "Importando...".into()
        } else {
            "Importar".into()
        }
    }
    fn todas(&self) -> bool {
        self.selecao.len() == self.opcoes.len()
    }
    fn marcar_todas(&mut self) {
        self.selecao = self.opcoes.iter().map(|i| i.id_externo.clone()).collect();
    }
    fn alternar(&mut self, id: &str) {
        if !self.selecao.remove(id) {
            self.selecao.insert(id.to_owned());
        }
    }
    fn concluir(&mut self, r: Result<Vec<Resultado>, String>) {
        self.fila.clear();
        self.resultado = Some(match r {
            Ok(lista) => {
                let sucessos = lista.iter().filter(|i| i.sucesso).count();
                (
                    format!("{sucessos} de {} instâncias importadas.", lista.len()),
                    lista.into_iter().find(|i| !i.sucesso).map(|i| i.mensagem),
                )
            }
            Err(e) => ("A importação não foi concluída.".into(), Some(e)),
        });
    }
}

impl Launcher {
    pub(in crate::interface) fn importar(&mut self, cx: &mut Context<Self>) {
        if self.estado.is_none() || self.operacao.is_some() || self.importacao.em_curso() {
            return;
        }
        self.importacao.modal = Modal::Escolha;
        self.importacao.erro = None;
        cx.notify();
    }

    pub(in crate::interface) fn fechar_importacao(&mut self, cx: &mut Context<Self>) -> bool {
        let estado = &mut self.importacao;
        if estado.modal == Modal::Fechado {
            return false;
        }
        if !estado.dialogo && !estado.em_curso() {
            estado.modal = Modal::Fechado;
            estado.consulta += 1;
            estado.buscando = false;
            cx.notify();
        }
        true
    }

    fn buscar_externas(&mut self, cx: &mut Context<Self>) {
        let estado = &mut self.importacao;
        estado.modal = Modal::Externas;
        estado.consulta += 1;
        estado.buscando = true;
        estado.erro = None;
        estado.resultado = None;
        let consulta = estado.consulta;
        let pastas = estado.pastas.clone();
        let tarefa = self.runtime.spawn_blocking(move || {
            importacao_exportacao::listar_instancias_importaveis(Some(pastas))
        });
        cx.spawn(async move |tela, cx| {
            let r = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |t, cx| {
                let estado = &mut t.importacao;
                if consulta != estado.consulta {
                    return;
                }
                estado.buscando = false;
                estado.opcoes = r.unwrap_or_else(|e| {
                    estado.erro = Some(e);
                    Vec::new()
                });
                estado.marcar_todas();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn escolher_caminho(&mut self, pasta: bool, cx: &mut Context<Self>) {
        if self.importacao.dialogo || self.importacao.em_curso() {
            return;
        }
        self.importacao.dialogo = true;
        self.importacao.erro = None;
        let dialogo = cx.prompt_for_paths(PathPromptOptions {
            files: !pasta,
            directories: pasta,
            multiple: false,
            prompt: Some(
                if pasta {
                    "Selecionar instalação do launcher"
                } else {
                    "Selecionar arquivo de instância"
                }
                .into(),
            ),
        });
        cx.spawn(async move |tela, cx| {
            let resposta = dialogo.await;
            let _ = tela.update(cx, |t, cx| {
                t.importacao.dialogo = false;
                cx.notify();
                let caminho = match resposta {
                    Ok(Ok(Some(arquivos))) => arquivos.into_iter().next(),
                    Ok(Err(e)) => {
                        t.importacao.erro = Some(e.to_string());
                        return;
                    }
                    _ => None,
                };
                let Some(caminho) = caminho else { return };
                let Ok(caminho) = caminho.into_os_string().into_string() else {
                    t.importacao.erro = Some("Caminho inválido.".into());
                    return;
                };
                if pasta {
                    if !t.importacao.pastas.contains(&caminho) {
                        t.importacao.pastas.push(caminho);
                    }
                    t.buscar_externas(cx);
                } else {
                    t.importar_arquivo(caminho, cx)
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn importar_arquivo(&mut self, caminho: String, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        if self.operacao.is_some() {
            return;
        }
        self.operacao = Some("importar".into());
        self.importacao.arquivo = Some(ProgressoOperacao {
            etapa: "Lendo arquivo da instância".into(),
            porcentagem: 0,
        });
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let tarefa = self.runtime.spawn(async move {
            modpacks::importacao::importar_arquivo_biblioteca(&estado, caminho, Some(tx)).await
        });
        cx.spawn(async move |tela, cx| {
            while let Some(progresso) = rx.recv().await {
                if tela
                    .update(cx, |t, cx| {
                        t.importacao.arquivo = Some(progresso);
                        cx.notify()
                    })
                    .is_err()
                {
                    return;
                }
            }
            let r = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |t, cx| {
                t.operacao = None;
                t.importacao.arquivo = None;
                match r {
                    Ok(id) => {
                        t.selecionada = Some(id);
                        t.importacao.modal = Modal::Fechado;
                        t.recarregar_instancias(cx);
                    }
                    Err(e) => t.importacao.erro = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::interface) fn progresso_importacao(
        &mut self,
        dados: serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        let Ok(novo) = serde_json::from_value::<Progresso>(dados) else {
            return;
        };
        if let Some((_, p)) = self
            .importacao
            .fila
            .iter_mut()
            .find(|(i, _)| i.id_externo == novo.id_externo)
        {
            *p = novo;
            cx.notify();
        }
    }

    fn importar_selecionadas(&mut self, cx: &mut Context<Self>) {
        let Some(estado) = self.estado.clone() else {
            return;
        };
        let imp = &mut self.importacao;
        if self.operacao.is_some() || imp.buscando || imp.dialogo || imp.selecao.is_empty() {
            return;
        }
        let itens: Vec<_> = imp
            .opcoes
            .iter()
            .filter(|i| imp.selecao.contains(&i.id_externo))
            .cloned()
            .collect();
        imp.fila = itens
            .iter()
            .map(|i| {
                (
                    i.clone(),
                    Progresso {
                        etapa: "aguardando".into(),
                        id_externo: i.id_externo.clone(),
                        ..Default::default()
                    },
                )
            })
            .collect();
        imp.modal = Modal::Fechado;
        self.operacao = Some("importar".into());
        let eventos = self.eventos.clone();
        let tarefa = self.runtime.spawn(async move {
            importacao_exportacao::importar_instancias_externas(itens, eventos, &estado).await
        });
        cx.spawn(async move |tela, cx| {
            let r = tarefa.await.map_err(|e| e.to_string()).and_then(|r| r);
            let _ = tela.update(cx, |t, cx| {
                t.operacao = None;
                t.importacao.concluir(r);
                t.recarregar_instancias(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn externa(id: &str) -> Externa {
        serde_json::from_value(serde_json::json!({
            "idExterno":id,"launcher":"prism","nome":"Vale",
            "versaoMinecraft":"1.20.1","caminhoOrigem":"perfil","caminhoJogo":"perfil/.minecraft"
        }))
        .unwrap()
    }

    #[test]
    fn selecao_distingue_perfis_com_mesmo_nome() {
        let mut estado = Importacao {
            opcoes: vec![externa("a"), externa("b")],
            ..Default::default()
        };
        estado.marcar_todas();
        assert!(estado.todas());
        estado.alternar("a");
        assert_eq!(estado.selecao, HashSet::from(["b".to_owned()]));
        estado.alternar("a");
        assert!(estado.todas());
    }

    #[test]
    fn mostra_progresso_e_preserva_erro_parcial() {
        let mut estado = Importacao::default();
        let progresso=serde_json::from_value(serde_json::json!({
            "idExterno":"a","etapa":"copiando","porcentagem":43,"totalArquivos":100,"arquivosCopiados":43
        })).unwrap();
        estado.fila.push((externa("a"), progresso));
        assert_eq!(estado.rotulo(), "Importando 43%");
        estado.concluir(Ok([true, false]
            .into_iter()
            .map(|sucesso| Resultado {
                id_externo: String::new(),
                launcher: "prism".into(),
                nome_origem: "Vale".into(),
                sucesso,
                instancia_id: None,
                mensagem: if sucesso { "OK" } else { "Cópia incompleta" }.into(),
            })
            .collect()));
        assert_eq!(estado.rotulo(), "Importar");
        assert_eq!(
            estado.resultado,
            Some((
                "1 de 2 instâncias importadas.".into(),
                Some("Cópia incompleta".into())
            ))
        );
    }
}
