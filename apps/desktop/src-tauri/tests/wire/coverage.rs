//! The committed list of what the fixtures show, per `clientSchemas` key and path: the guard that
//! a variant does not leave them unnoticed.

use super::shape::Shown;
use serde_json::json;
use std::collections::BTreeMap;

pub const RELATIVE_PATH: &str = "protocols/ipc/0.1.0/wire-coverage.json";

pub type Coverage = BTreeMap<String, Shown>;

/// Fails, also when regenerating, if a variant the committed list names is shown no more. A
/// variant that left the contract on purpose leaves the list by hand, where the diff shows it.
///
/// `committed` is the text of the list. Without it there is nothing to guard, so its absence fails
/// too: an emptied list (`{}`) is the way to start over.
pub fn refuse_lost(current: &Coverage, committed: &str) {
    let committed: Coverage = serde_json::from_str(committed)
        .unwrap_or_else(|error| panic!("{RELATIVE_PATH} ausente ou ilegível: {error}"));
    let lost = lost(&committed, current);
    assert!(
        lost.is_empty(),
        "variantes que {RELATIVE_PATH} lista e nenhuma fixture mostra mais: {lost:#?}. \
         Registre uma amostra com add_variants ou, se a variante saiu do contrato, apague-a da \
         lista e regenere."
    );
}

fn lost(committed: &Coverage, current: &Coverage) -> Vec<String> {
    let mut lost = Vec::new();
    for (key, paths) in committed {
        for (path, variants) in paths {
            let shown = current.get(key).and_then(|paths| paths.get(path));
            for variant in variants {
                if !shown.is_some_and(|shown| shown.contains(variant)) {
                    lost.push(format!("{key}{path} = {variant}"));
                }
            }
        }
    }
    lost
}

/// One path per line, so the diff of a new variant is the line of its field.
pub fn render(coverage: &Coverage) -> String {
    let keys: Vec<String> = coverage
        .iter()
        .map(|(key, paths)| {
            let paths: Vec<String> = paths
                .iter()
                .map(|(path, variants)| format!("    {}: {}", json!(path), json!(variants)))
                .collect();
            format!("  {}: {{\n{}\n  }}", json!(key), paths.join(",\n"))
        })
        .collect();
    format!("{{\n{}\n}}\n", keys.join(",\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coverage(variants: &[&str]) -> Coverage {
        let shown = variants.iter().map(|variant| (*variant).to_owned()).collect();
        Coverage::from([("execution".into(), BTreeMap::from([(".status".into(), shown)]))])
    }

    #[test]
    fn a_variant_that_stops_showing_is_lost_and_a_new_one_is_not() {
        let committed = coverage(&["completed", "failed"]);
        assert_eq!(lost(&committed, &coverage(&["completed"])), ["execution.status = failed"]);
        assert_eq!(lost(&committed, &Coverage::new()).len(), 2);
        let grown = coverage(&["completed", "failed", "cancelled"]);
        assert!(lost(&committed, &grown).is_empty());
    }

    #[test]
    fn the_rendered_coverage_reads_back() {
        let expected = coverage(&["completed", "null"]);
        let read: Coverage = serde_json::from_str(&render(&expected)).expect("json");
        assert_eq!(read, expected);
    }

    #[test]
    #[should_panic(expected = "ausente ou ilegível")]
    fn a_missing_list_does_not_pass_for_an_empty_one() {
        refuse_lost(&coverage(&["completed"]), "");
    }
}
