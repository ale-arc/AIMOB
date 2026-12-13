//! Evidência citada e quem a cita. O motor não sabe quais evidências são do caso; entrega cada
//! citação com o nome de quem cita para que o núcleo aponte a declaração que recusa.

/// Uma evidência citada por uma declaração.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Citation<'a> {
    /// Quem cita: o id da declaração quando ela tem um (`component:casa`), ou o caminho do campo
    /// no contrato quando não tem (`flows`, `target:purpose`).
    pub by: String,
    pub evidence_id: &'a str,
}

/// As evidências `ids` citadas por `by`, na ordem em que foram declaradas.
pub fn cited_by<'a>(
    by: impl Into<String>,
    ids: impl IntoIterator<Item = &'a String>,
) -> impl Iterator<Item = Citation<'a>> {
    let by = by.into();
    ids.into_iter().map(move |id| Citation { by: by.clone(), evidence_id: id })
}

/// Antepõe `prefix` a quem cita, para a declaração aninhada em outra que tem id próprio.
pub fn within<'a>(
    prefix: impl Into<String>,
    citations: impl IntoIterator<Item = Citation<'a>>,
) -> impl Iterator<Item = Citation<'a>> {
    let prefix = prefix.into();
    citations
        .into_iter()
        .map(move |citation| Citation { by: format!("{prefix}:{}", citation.by), ..citation })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nested_declaration_carries_the_id_of_the_one_that_holds_it() {
        let ids = ["e1".to_string(), "e2".to_string()];
        let nested: Vec<_> = within("scenario:s1", cited_by("component:casa", &ids)).collect();
        let by: Vec<_> = nested.iter().map(|item| (item.by.as_str(), item.evidence_id)).collect();
        assert_eq!(
            by,
            [("scenario:s1:component:casa", "e1"), ("scenario:s1:component:casa", "e2")]
        );
    }
}
