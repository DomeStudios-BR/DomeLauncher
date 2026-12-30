use super::*;

impl Launcher {
    pub(super) fn modal_site(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let id = self.pedido_site.as_ref()?;
        let perfil = self.social_dome.perfil.as_ref();
        let nome = perfil
            .map(|p| format!("Entrar como {} em domestudios.com.br?", p.nome_social))
            .unwrap_or_else(|| "Conecte uma conta ao Launcher antes de autorizar.".into());
        let cancelar = id.clone();
        let autorizar = id.clone();
        let conta = perfil.map(|p| p.perfil_id.clone());
        Some(div().absolute().inset_0().occlude().bg(rgba(0x000000bb)).flex().items_center().justify_center()
            .child(div().w(px(420.)).max_w_full().bg(rgb(0x181818)).rounded_xl().border_1().border_color(rgb(0x383838))
                .p_6().flex().flex_col().gap_4().text_color(rgb(0xffffff))
                .child(div().text_xl().child("Dome ID"))
                .child(nome)
                .child(div().text_sm().text_color(rgb(0xbdbdbd)).child("Autorize apenas se você iniciou o login e a identificação abaixo aparece no seu navegador."))
                .child(div().text_xl().text_color(rgb(0x72e7bb)).child(id[..8].to_ascii_uppercase()))
                .child(div().flex().gap_3().justify_end()
                    .child(div().id("recusar-site").cursor_pointer().rounded_md().bg(rgb(0x333333)).px_4().py_2().child("Recusar")
                        .on_click(cx.listener(move |t,_,_,cx| t.responder_site(&cancelar,None,cx))))
                    .when_some(conta, |row,perfil_id| row.child(div().id("autorizar-site").cursor_pointer().rounded_md().bg(rgb(0x83efc7)).text_color(rgb(0x111111)).px_4().py_2().child("Autorizar")
                        .on_click(cx.listener(move |t,_,_,cx| t.responder_site(&autorizar,Some(perfil_id.clone()),cx))))))))
    }

    fn responder_site(&mut self, id: &str, perfil: Option<String>, cx: &mut Context<Self>) {
        if self.pedido_site.as_deref() != Some(id) {
            return;
        }
        let pedido = self.pedido_site.take().unwrap();
        cx.notify();
        let servico = self.social_dome.servico.clone();
        let aceitar = perfil.is_some();
        let tarefa = self.runtime.spawn(async move {
            let mut req = reqwest::Client::new()
                .post(format!(
                    "{}/api/dome-id/launcher/responder",
                    crate::dome_social::api_publica()
                ))
                .timeout(Duration::from_secs(12))
                .json(&serde_json::json!({"pedido":pedido,"perfil":perfil}));
            if aceitar {
                req = req.bearer_auth(servico.token().await?);
            }
            let res = req
                .send()
                .await
                .map_err(|_| "Não foi possível acessar o Dome ID.".to_string())?;
            if !res.status().is_success() {
                return Err(
                    "Pedido inválido ou expirado. Inicie o login novamente no site.".to_string(),
                );
            }
            Ok(())
        });
        cx.spawn(async move |tela, cx| {
            if let Ok(Err(erro)) = tarefa.await {
                let _ = tela.update(cx, |t, cx| t.mostrar_erro(erro, cx));
            }
        })
        .detach();
    }
}
