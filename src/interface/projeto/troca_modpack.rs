use gpui::{
    div, px, rgb, rgba, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Pixels, Size, StatefulInteractiveElement, Styled,
};

use crate::comandos::modpacks;

use super::{Launcher, Pagina};
use crate::interface::{componentes::acao, rolagem};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct AlvoModpack {
    pub(super) instancia: String,
    pub(super) versao: String,
}

pub(super) struct Confirmacao {
    pub(super) alvo: AlvoModpack,
    pub(super) versao: String,
    pub(super) projeto: String,
    pub(super) conflitos: Vec<String>,
}

impl Launcher {
    pub(in crate::interface) fn carregar_modpacks_instalados(&mut self, cx: &mut Context<Self>) {
        self.consulta_modpacks += 1;
        let consulta = self.consulta_modpacks;
        let instancias: Vec<_> = self
            .instancias
            .iter()
            .map(|i| (i.id.clone(), i.path.clone()))
            .collect();
        let tarefa = self.runtime.spawn_blocking(move || {
            instancias
                .into_iter()
                .filter_map(|(id, pasta)| {
                    let info = modpacks::ler_modpack_info(&pasta, true).ok().flatten()?;
                    (!info.project_id.is_empty()
                        && !info.version_id.is_empty()
                        && matches!(info.source.as_str(), "modrinth" | "curseforge" | "dome"))
                    .then_some((id, info))
                })
                .collect()
        });
        cx.spawn(async move |tela, cx| {
            let Ok(modpacks) = tarefa.await else {
                return;
            };
            let _ = tela.update(cx, |tela, cx| {
                if tela.consulta_modpacks != consulta {
                    return;
                }
                tela.modpacks_instalados = modpacks;
                if let Pagina::VersaoModpack(id) = tela.pagina.clone() {
                    if tela.projeto.alvo_modpack.is_none() {
                        tela.preparar_projeto_modpack(&id, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::interface) fn preparar_projeto_modpack(
        &mut self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(info) = self.modpacks_instalados.get(id) else {
            return false;
        };
        let alvo = AlvoModpack {
            instancia: id.to_owned(),
            versao: info.version_id.clone(),
        };
        let projeto = info.projeto();
        let ja_aberto = self.projeto.alvo_modpack.as_ref() == Some(&alvo)
            && self
                .projeto
                .projeto
                .as_ref()
                .is_some_and(|atual| atual.id == projeto.id && atual.source == projeto.source);
        if !ja_aberto {
            self.preparar_projeto(projeto, Some(alvo), cx);
        }
        true
    }

    fn confirmar_substituicao_modpack(&mut self, cx: &mut Context<Self>) {
        let Some(confirmacao) = self.projeto.confirmacao_modpack.take() else {
            return;
        };
        if self.projeto.alvo_modpack.as_ref() == Some(&confirmacao.alvo)
            && self.projeto.versao.as_deref() == Some(confirmacao.versao.as_str())
        {
            self.instalar_projeto_com_confirmacao(Some(confirmacao), cx);
        }
        cx.notify();
    }

    pub(in crate::interface) fn fechar_confirmacao_modpack(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.projeto.confirmacao_modpack.take().is_none() {
            return false;
        }
        self.projeto.instalacao = Some(Err(
            "Atualização cancelada. Os arquivos locais foram preservados.".into(),
        ));
        cx.notify();
        true
    }

    pub(in crate::interface) fn modal_confirmacao_modpack(
        &self,
        tamanho: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let confirmacao = self.projeto.confirmacao_modpack.as_ref()?;
        Some(div().id("confirmacao-troca-modpack").absolute().inset_0().occlude()
            .flex().items_center().justify_center().bg(rgba(0x000000b3))
            .child(div().w((tamanho.width - px(32.)).min(px(576.))).max_h(tamanho.height * 0.8)
                .flex().flex_col().gap_3().p_5().rounded(px(12.))
                .border_1().border_color(rgba(0xffffff26)).bg(rgb(0x151516))
                .child(div().text_base().font_weight(FontWeight::BOLD).child("Arquivos locais foram alterados."))
                .child(div().text_sm().text_color(rgba(0xffffffb3))
                    .child("Substituir os arquivos alterados? A instância anterior será guardada em backup."))
                .child(rolagem::suave("arquivos-conflito-modpack", div().min_h_0().flex().flex_col().gap_1()
                    .children(confirmacao.conflitos.iter().map(|caminho| {
                        div().text_xs().text_color(rgba(0xfcd34dff)).child(caminho.clone())
                    }))))
                .child(div().flex().justify_end().items_center().gap_2()
                    .child(acao("cancelar-troca-modpack", "Cancelar", "fechar")
                        .on_click(cx.listener(|tela, _, _, cx| { tela.fechar_confirmacao_modpack(cx); })))
                    .child(acao("substituir-arquivos-modpack", "Substituir arquivos", "checagem")
                        .bg(rgb(0x10b981)).text_color(rgb(0x061b11))
                        .on_click(cx.listener(|tela, _, _, cx| tela.confirmar_substituicao_modpack(cx)))))))
    }
}
