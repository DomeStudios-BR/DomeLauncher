use crate::favoritos::ProjetoFavorito;

pub(super) const ORDENACOES: [(&str, &str); 5] = [
    ("relevancia", "Relevância"),
    ("popularidade", "Popularidade"),
    ("downloads", "Mais baixados"),
    ("atualizados", "Atualizados recentemente"),
    ("recentes", "Mais novos"),
];

pub(super) fn correspondem(a: &ProjetoFavorito, b: &ProjetoFavorito) -> bool {
    fn normalizar(texto: &str) -> String {
        texto
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    }
    a.tipo == b.tipo
        && a.source != b.source
        && [(&a.slug, &b.slug), (&a.title, &b.title)]
            .into_iter()
            .any(|(a, b)| {
                let a = normalizar(a);
                !a.is_empty() && a == normalizar(b)
            })
}
