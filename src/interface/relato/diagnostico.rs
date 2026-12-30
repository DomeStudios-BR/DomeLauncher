use std::sync::LazyLock;

use regex::Regex;

pub(super) fn sanitizar(texto: &str) -> String {
    static SUBSTITUICOES: LazyLock<[(Regex, &str); 8]> = LazyLock::new(|| {
        [
            (r#"(?i)(\b(?:access[_-]?token|refresh[_-]?token|id[_-]?token|token|authorization|password|senha|client[_-]?secret|secret|cookie|api[_-]?key|session[_-]?id|signature|assinatura|x-amz-signature|x-amz-credential|x-amz-security-token|authorization[_-]?code)\b["']?\s*[:=]\s*)(?:Bearer\s+[^\s"',;]+|"[^"\r\n]*"|'[^'\r\n]*'|[^\s,;&}]+)"#, "${1}\"[Credencial omitida]\""),
            (r#"(?i)\bBearer\s+[^\s"',;]+"#, "Bearer \"[Credencial omitida]\""),
            (r"\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+", "[Credencial omitida]"),
            (r"\b(?:gh[pousr]_[A-Za-z0-9_]+|github_pat_[A-Za-z0-9_]+)", "[Credencial omitida]"),
            (r"(?i)(https?://)[^/\s@]+:[^/\s@]+@", "${1}[Credencial omitida]@"),
            (r#"(?i)([A-Za-z]:[\\/]Users[\\/])[^\\/\s"']+"#, "${1}[Usuário]"),
            (r#"(/(?:home|Users)/)[^/\s"']+"#, "${1}[Usuário]"),
            (r"[\w.+-]+@[\w.-]+\.[A-Za-z]{2,}", "[Email omitido]"),
        ].map(|(padrao, substituicao)| (Regex::new(padrao).expect("expressão fixa de diagnóstico"), substituicao))
    });
    let mut limpo: String = texto
        .chars()
        .filter(|c| !c.is_control() || matches!(*c, '\n' | '\r' | '\t'))
        .collect();
    for (padrao, substituicao) in &*SUBSTITUICOES {
        if let std::borrow::Cow::Owned(novo) = padrao.replace_all(&limpo, *substituicao) {
            limpo = novo;
        }
    }
    limpo
}

pub(super) fn ultimos(texto: &str, limite: usize) -> &str {
    texto
        .char_indices()
        .rev()
        .nth(limite.saturating_sub(1))
        .map_or(texto, |(inicio, _)| &texto[inicio..])
}

#[cfg(test)]
mod testes {
    #[test]
    fn omite_credenciais_enderecos_e_nomes_das_pastas() {
        let texto = super::sanitizar(
            r#"authorization: Bearer senha-fixture /home/usuario/.dome contato@exemplo.test C:\Users\Pessoa\AppData"#,
        );
        assert_eq!(texto, "authorization: \"[Credencial omitida]\" /home/[Usuário]/.dome [Email omitido] C:\\Users\\[Usuário]\\AppData");
        assert_eq!(super::ultimos("ação aqui", 8), "ção aqui");
    }
}
