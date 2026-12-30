use super::*;
use crate::interface::{
    assets,
    componentes::{base_acao, icone, Dica},
    motd,
};
use gpui::{FontWeight, Image, Pixels, Size};
use gpui_component::input::Input;
use std::sync::Arc;
mod tela;

#[derive(Default)]
pub(super) struct Estado {
    geracao: uuid::Uuid,
    status: HashMap<String, Status>,
    imagens: HashMap<String, Arc<Image>>,
    modal: Option<Modal>,
    salvando: bool,
    erro: Option<String>,
}
enum Status {
    Verificando(uuid::Uuid),
    Online(Box<ServerInfo>, Option<Arc<Image>>),
    Offline,
}
enum Modal {
    Novo {
        nome: Entity<InputState>,
        endereco: Entity<InputState>,
    },
    Remover {
        nome: String,
        endereco: String,
    },
}

fn chave(s: &ServerInfo) -> String {
    if s.address.contains(':') && !s.address.starts_with('[') {
        format!("[{}]:{}", s.address, s.port)
    } else {
        format!("{}:{}", s.address, s.port)
    }
}

impl Estado {
    pub(super) fn sincronizar(&mut self, lista: &[ServerInfo]) {
        if self.geracao.is_nil() {
            self.geracao = uuid::Uuid::new_v4()
        }
        self.imagens = lista
            .iter()
            .filter_map(|s| {
                let imagem = assets::imagem_embutida(s.icon.as_deref()?)?;
                Some((chave(s), imagem))
            })
            .collect();
        self.status
            .retain(|id, _| lista.iter().any(|s| chave(s) == *id));
    }
}

impl Launcher {
    fn estado_servidores(&mut self) -> Option<&mut Estado> {
        self.detalhe.as_mut().map(|d| &mut d.servidores)
    }
    fn novo_servidor(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(e) = self.estado_servidores() else {
            return;
        };
        let nome = cx.new(|cx| InputState::new(w, cx).placeholder("Meu servidor"));
        let endereco =
            cx.new(|cx| InputState::new(w, cx).placeholder("play.exemplo.com ou 127.0.0.1:25565"));
        for campo in [&nome, &endereco] {
            cx.subscribe_in(campo, w, |t, _, ev, w, cx| match ev {
                InputEvent::PressEnter { secondary: false } => t.gravar_servidor(w, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            })
            .detach();
        }
        nome.update(cx, |input, cx| input.focus(w, cx));
        e.erro = None;
        e.modal = Some(Modal::Novo { nome, endereco });
        cx.notify();
    }

    pub(in crate::interface) fn fechar_servidor_instancia(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(e) = self.estado_servidores().filter(|e| e.modal.is_some()) else {
            return false;
        };
        if !e.salvando {
            e.modal = None;
            e.erro = None;
            w.focus(&self.foco);
            cx.notify()
        }
        true
    }

    fn gravar_servidor(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let (Some(estado), Pagina::Instancia(id)) = (self.estado.clone(), self.pagina.clone())
        else {
            return;
        };
        let Some(e) = self.estado_servidores().filter(|e| !e.salvando) else {
            return;
        };
        let (nome, endereco) = match &e.modal {
            Some(Modal::Novo { nome, endereco }) => {
                let n = nome.read(cx).value().trim().to_owned();
                let a = endereco.read(cx).value().trim().to_owned();
                if n.is_empty() || a.is_empty() {
                    return;
                }
                (Some(n), a)
            }
            Some(Modal::Remover { endereco, .. }) => (None, endereco.clone()),
            None => return,
        };
        let acao = if nome.is_some() {
            "adicionar"
        } else {
            "remover"
        };
        e.salvando = true;
        e.erro = None;
        let geracao = e.geracao;
        w.focus(&self.foco);
        let tarefa = self.runtime.spawn_blocking(move || match nome {
            Some(n) => instancia_sistema::add_server(id, n, endereco, &estado),
            None => instancia_sistema::remove_server(id, endereco, &estado),
        });
        cx.spawn(async move |t, cx| {
            let resultado = tarefa.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = t.update(cx, |t, cx| {
                let Some(e) = t.estado_servidores().filter(|e| e.geracao == geracao) else {
                    return;
                };
                e.salvando = false;
                if let Err(erro) = resultado {
                    e.erro = Some(format!("Não foi possível {acao} o servidor: {erro}"));
                } else {
                    e.modal = None;
                    t.abrir_aba_instancia(Aba::Servidores, cx);
                }
                cx.notify()
            });
        })
        .detach();
        cx.notify();
    }

    fn verificar_status_instancia(&mut self, id: String, endereco: String, cx: &mut Context<Self>) {
        let Some(e) = self.estado_servidores() else {
            return;
        };
        if matches!(e.status.get(&id), Some(Status::Verificando(_))) {
            return;
        }
        let consulta = uuid::Uuid::new_v4();
        e.status.insert(id.clone(), Status::Verificando(consulta));
        let runtime = self.runtime.clone();
        let tarefa = self.runtime.spawn(async move {
            let ping = tokio::task::spawn_blocking(move || {
                runtime.block_on(instancia_sistema::ping_server(endereco))
            });
            let Ok(Ok(Ok(s))) = tokio::time::timeout(std::time::Duration::from_secs(7), ping).await
            else {
                return Status::Offline;
            };
            let imagem = match &s.icon {
                Some(f) if f.starts_with("data:image/") => assets::imagem_instancia(f).await,
                _ => None,
            };
            Status::Online(Box::new(s), imagem)
        });
        cx.spawn(async move |t, cx| {
            let status = tarefa.await.unwrap_or(Status::Offline);
            let _ = t.update(cx, |t, cx| {
                if let Some(atual) = t.estado_servidores().and_then(|e| e.status.get_mut(&id)) {
                    if matches!(atual,Status::Verificando(v) if *v==consulta) {
                        *atual = status;
                        cx.notify()
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn recarregar_conserva_apenas_status_da_porta_correta() {
        let s: ServerInfo = serde_json::from_value(
            serde_json::json!({"name":"A","address":"localhost","port":25565}),
        )
        .unwrap();
        let mut e = Estado::default();
        e.status.insert("localhost:25565".into(), Status::Offline);
        e.status.insert("localhost:25566".into(), Status::Offline);
        e.sincronizar(&[s]);
        assert_eq!(e.status.len(), 1);
        assert!(e.status.contains_key("localhost:25565"));
    }
}
