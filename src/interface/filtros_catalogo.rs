use crate::favoritos::ProjetoFavorito;

pub(super) const ORDENACOES: [(&str, &str); 5] = [
    ("relevancia", "Relevância"),
    ("popularidade", "Popularidade"),
    ("downloads", "Mais baixados"),
    ("atualizados", "Atualizados recentemente"),
    ("recentes", "Mais novos"),
];

pub(super) struct Identidade {
    tipo: String,
    fonte: String,
    slug: String,
    titulo: String,
}

impl Identidade {
    pub(super) fn nova(p: &ProjetoFavorito) -> Self {
        fn normalizar(texto: &str) -> String {
            texto
                .to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric())
                .collect()
        }
        Self {
            tipo: p.tipo.clone(),
            fonte: p.source.clone(),
            slug: normalizar(&p.slug),
            titulo: normalizar(&p.title),
        }
    }

    pub(super) fn corresponde(&self, outra: &Self) -> bool {
        self.tipo == outra.tipo
            && self.fonte != outra.fonte
            && ((!self.slug.is_empty() && self.slug == outra.slug)
                || (!self.titulo.is_empty() && self.titulo == outra.titulo))
    }
}

pub(super) fn correspondem(a: &ProjetoFavorito, b: &ProjetoFavorito) -> bool {
    Identidade::nova(a).corresponde(&Identidade::nova(b))
}
