//! The smallest samples that show what a list of variants shows. Each variant keeps only the parts
//! that say something new about the wire shape (see [`super::shape`]): one that says nothing new
//! is dropped, and the rest of a kept one is emptied as far as its Rust type allows.

use super::{
    probe::{Path, Pin, Segment, get, remove, render, with},
    shape::{Facts, Shapes},
};
use serde_json::{Value, json};

/// Deserializes into the Rust type and serializes back, or `None` when the type refuses.
pub type Roundtrip = fn(&Value) -> Option<Value>;

/// `samples` reduced to what `response` does not show yet. Together with the response, the result
/// shows every fact the samples showed.
pub fn minimize(
    response: Option<&Value>,
    samples: Vec<Value>,
    shapes: &Shapes,
    pins: &[Pin],
    roundtrip: Roundtrip,
) -> Vec<Value> {
    let mut covered = response.map(|value| shapes.facts(value)).unwrap_or_default();
    let mut minimal = Vec::new();
    for sample in samples {
        let news: Facts = shapes.facts(&sample).difference(&covered).cloned().collect();
        if news.is_empty() {
            continue;
        }
        let mut reduction = Reduction { current: sample, news, shapes, pins, roundtrip };
        reduction.reduce(&mut Vec::new());
        covered.extend(shapes.facts(&reduction.current));
        minimal.push(reduction.current);
    }
    minimal
}

struct Reduction<'a> {
    current: Value,
    /// What `current` must keep showing.
    news: Facts,
    shapes: &'a Shapes,
    pins: &'a [Pin],
    roundtrip: Roundtrip,
}

impl Reduction<'_> {
    /// Empties each child of the node at `path`, or, when it carries news, the child's children.
    fn reduce(&mut self, path: &mut Path) {
        if self.shapes.is_opaque(&render(path)) {
            return;
        }
        let Some(node) = get(&self.current, path) else { return };
        match node.clone() {
            Value::Object(fields) => {
                let mut fields: Vec<(&String, usize)> =
                    fields.iter().map(|(key, field)| (key, nodes(field))).collect();
                // The bulk first, so the many attempts that follow work on a small sample.
                fields.sort_by_key(|(_, nodes)| std::cmp::Reverse(*nodes));
                for (key, _) in fields {
                    path.push(Segment::Key(key.clone()));
                    if !self.pinned(path) && !self.try_empty(path) {
                        self.reduce(path);
                    }
                    path.pop();
                }
            }
            Value::Array(items) => {
                // Last to first, so the indexes still to visit stay valid.
                for index in (0..items.len()).rev() {
                    path.push(Segment::Index(index));
                    if !self.adopt_if_equivalent(remove(&self.current, path)) {
                        self.reduce(path);
                    }
                    path.pop();
                }
            }
            _ => {}
        }
    }

    /// Leaves the field out, or else makes it `null` or an empty list. Raw JSON is only left out:
    /// its type takes a `null` the command would never send.
    fn try_empty(&mut self, path: &Path) -> bool {
        if self.adopt_if_equivalent(remove(&self.current, path)) {
            return true;
        }
        let is_list = get(&self.current, path).is_some_and(Value::is_array);
        !self.shapes.is_opaque(&render(path))
            && (self.adopt_if_equivalent(with(&self.current, path, Value::Null))
                || (is_list && self.adopt_if_equivalent(with(&self.current, path, json!([])))))
    }

    /// Adopts `candidate` when the type accepts it and it still shows the news.
    fn adopt_if_equivalent(&mut self, candidate: Value) -> bool {
        let Some(candidate) = (self.roundtrip)(&candidate) else { return false };
        let keeps =
            candidate != self.current && self.news.is_subset(&self.shapes.facts(&candidate));
        if keeps {
            self.current = candidate;
        }
        keeps
    }

    fn pinned(&self, path: &Path) -> bool {
        let rendered = render(path);
        self.pins.iter().any(|pin| pin.path == rendered)
    }
}

/// How many values `value` is made of. Text length would not do: it varies between runs.
fn nodes(value: &Value) -> usize {
    1 + match value {
        Value::Object(fields) => fields.values().map(nodes).sum(),
        Value::Array(items) => items.iter().map(nodes).sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::probe::{self, roundtrip};
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Color {
        Red,
        Green,
    }

    #[derive(Serialize, Deserialize)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    enum Origin {
        Declared { color: Color },
        Measured { color: Color, meters: u32 },
    }

    #[derive(Serialize, Deserialize)]
    struct Sample {
        title: String,
        note: Option<String>,
        bulk: Vec<u32>,
        origins: Vec<Origin>,
        raw: Option<Value>,
    }

    fn sample(origins: Vec<Origin>, raw: Value) -> Sample {
        let (title, note) = ("Caso".into(), Some("Nota".into()));
        Sample { title, note, bulk: (0..200).collect(), origins, raw: Some(raw) }
    }

    /// The response, the raw variants a probe of each sample gives and what it learned.
    fn recorded(samples: &[Sample]) -> (Value, Vec<Value>, Shapes) {
        let mut shapes = Shapes::default();
        let mut variants = Vec::new();
        for sample in samples {
            let probed = probe::probe(sample, &[]);
            shapes.learn(&probed);
            variants.push(json!(sample));
            variants.extend(probed.variants);
        }
        (variants.remove(0), variants, shapes)
    }

    #[test]
    fn minimal_samples_show_every_fact_without_the_bulk() {
        let (response, variants, shapes) = recorded(&[
            sample(vec![Origin::Declared { color: Color::Red }], json!({"a": 1})),
            sample(vec![Origin::Measured { color: Color::Red, meters: 3 }], json!({"a": 1})),
        ]);
        let all = |values: &[Value]| -> Facts {
            values.iter().chain([&response]).flat_map(|value| shapes.facts(value)).collect()
        };
        let minimal =
            minimize(Some(&response), variants.clone(), &shapes, &[], roundtrip::<Sample>);

        assert!(all(&variants).is_subset(&all(&minimal)));
        assert!(minimal.len() < variants.len());
        let size = |values: &[Value]| json!(values).to_string().len();
        assert!(size(&minimal) * 5 < size(&variants), "{minimal:#?}");
        // The same enum beside another variant of `kind` is another thing to show.
        for color in [
            ".origins[]<color=green,kind=declared>.color: = green",
            ".origins[]<color=red,kind=measured>.color: = red",
        ] {
            assert!(all(&minimal).contains(color), "{color}");
        }
        let shown = shapes.shown(minimal.iter().chain([&response]));
        let colors: Vec<&String> = shown.keys().filter(|path| path.ends_with("color")).collect();
        assert_eq!(colors, [".origins[]<kind=declared>.color", ".origins[]<kind=measured>.color"]);
        assert!(shapes.missing_from(&shown).is_empty());
    }

    #[test]
    fn raw_json_is_kept_whole_when_it_differs_and_dropped_when_it_repeats() {
        let origins = || vec![Origin::Declared { color: Color::Red }];
        let (response, variants, shapes) = recorded(&[
            sample(origins(), json!({"a": 1})),
            sample(origins(), json!({"b": [1, 2]})),
        ]);
        let minimal = minimize(Some(&response), variants, &shapes, &[], roundtrip::<Sample>);
        let raws: Vec<&Value> =
            minimal.iter().map(|value| &value["raw"]).filter(|raw| !raw.is_null()).collect();
        assert_eq!(raws, [&json!({"b": [1, 2]})]);
    }

    #[test]
    fn an_enum_variant_no_sample_shows_is_listed() {
        let origins = vec![Origin::Declared { color: Color::Red }];
        let (response, _, shapes) = recorded(&[sample(origins, json!(0))]);
        assert_eq!(
            shapes.missing_from(&shapes.shown([&response].into_iter())),
            [".origins[].color = green", ".origins[].kind = measured"]
        );
    }

    #[test]
    fn pinned_fields_stay_beside_the_news() {
        let (response, variants, shapes) =
            recorded(&[sample(vec![Origin::Declared { color: Color::Red }], json!(0))]);
        let pins = [Pin { path: ".note", reason: "teste" }];
        let green: Vec<Value> = variants
            .into_iter()
            .filter(|variant| variant["origins"][0]["color"] == "green")
            .collect();
        let minimal = minimize(Some(&response), green, &shapes, &pins, roundtrip::<Sample>);
        assert_eq!(minimal[0]["note"], "Nota");
        assert_eq!(minimal[0]["bulk"], json!([]));
    }
}
