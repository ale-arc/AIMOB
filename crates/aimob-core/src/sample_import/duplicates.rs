//! Same data under different IDs: rows whose mapped variables all repeat another element.
use super::ImportRow;
use crate::domain::{Comparable, Variable};
use std::collections::{BTreeMap, btree_map::Entry};

/// Marks each imported row that repeats an earlier row of the file or an element that stays.
pub(super) fn mark(rows: &mut [ImportRow], remaining: &[&Comparable], mapped: &[&Variable]) {
    let mut seen = BTreeMap::new();
    for element in remaining {
        if let Some(content) = content(element, mapped) {
            seen.entry(content).or_insert_with(|| element.id.clone());
        }
    }
    for row in rows {
        let Some(content) = content(&row.incoming, mapped) else { continue };
        match seen.entry(content) {
            Entry::Occupied(first) => row.duplicate_of = Some(first.get().clone()),
            Entry::Vacant(slot) => {
                slot.insert(row.incoming.id.clone());
            }
        }
    }
}

/// Values of the mapped variables, in mapping order; `None` when nothing is mapped.
fn content(element: &Comparable, mapped: &[&Variable]) -> Option<String> {
    if mapped.is_empty() {
        return None;
    }
    let cells: Vec<Option<String>> = mapped
        .iter()
        .map(|variable| {
            if variable.representation == "text" {
                element.text_values.get(&variable.key).cloned()
            } else {
                element.values.get(&variable.key).map(|value| value.to_string())
            }
        })
        .collect();
    serde_json::to_string(&cells).ok()
}
