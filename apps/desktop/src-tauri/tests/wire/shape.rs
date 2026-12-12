//! What a recorded value shows of its serde type, as a set of [`Facts`]: two samples with the same
//! facts say the same about the wire shape, whatever their content.
//!
//! Every fact is told by path, and the path carries the enum variants of the objects it crosses
//! (`.data<kind=budget>.rows[]`): the TypeScript client may decode an object by one of its enums,
//! so a field seen beside one variant says nothing about the same field beside another. Raw JSON
//! is the exception: it is told by its content alone, so each content is kept once.

use super::probe::Probed;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// `null` in the list of what an optional field shows.
const NULL: &str = "null";

pub type Facts = BTreeSet<String>;

/// Per path, the enum variants and the `null` some sample shows. The path carries only the tags it
/// crosses (`.data<kind=budget>.rows[]`): members of a tagged enum reuse field names, and losing a
/// variant in one of them is a loss. With every enum, as in [`Facts`], the list would be unreadable.
pub type Shown = BTreeMap<String, BTreeSet<String>>;

/// What the probes of one schema key learned about its Rust type, by the paths
/// [`super::probe`] renders.
#[derive(Default)]
pub struct Shapes {
    /// Enum fields and the variants their types list.
    enums: BTreeMap<String, BTreeSet<String>>,
    /// Enum fields that decide the other fields of their object.
    tags: BTreeSet<String>,
    /// Raw JSON subtrees: Rust gives them no shape, so only an equal value says the same.
    opaque: BTreeSet<String>,
    /// Every path a probe visited.
    known: BTreeSet<String>,
}

impl Shapes {
    pub fn learn(&mut self, probed: &Probed) {
        for field in &probed.enums {
            let listed = self.enums.entry(field.path.clone()).or_default();
            listed.extend(field.listed.iter().cloned());
            if field.tag {
                self.tags.insert(field.path.clone());
            }
        }
        self.opaque.extend(probed.opaque.iter().cloned());
        self.known.extend(probed.known.iter().cloned());
    }

    /// Whether the Rust type keeps the value at `path` as raw JSON.
    pub fn is_opaque(&self, path: &str) -> bool {
        self.opaque.contains(path)
    }

    /// Everything `value` shows: the kind of each field, the variant of each enum and the fields
    /// of each object.
    pub fn facts(&self, value: &Value) -> Facts {
        let mut facts = Facts::new();
        self.read(value, "", "", &mut facts);
        facts
    }

    fn read(&self, value: &Value, path: &str, context: &str, facts: &mut Facts) {
        if self.is_opaque(path) {
            facts.insert(format!("{path} == {value}"));
            return;
        }
        let kind = match value {
            Value::Null => NULL.into(),
            Value::Bool(_) => "bool".into(),
            Value::Number(_) => "number".into(),
            Value::String(text) if self.enums.contains_key(path) => format!("= {text}"),
            Value::String(_) if self.known.contains(path) => "string".into(),
            // No probe classified this text (it only appears past the first item of a list): it
            // may be an enum, so nothing but the same text stands for it.
            Value::String(text) => format!("== {text}"),
            Value::Array(items) => {
                let (path, context) = (format!("{path}[]"), format!("{context}[]"));
                items.iter().for_each(|item| self.read(item, &path, &context, facts));
                if items.is_empty() { "[]".into() } else { "[..]".into() }
            }
            Value::Object(fields) => {
                let context = format!(
                    "{context}{}",
                    variants_of(fields, path, |field| self.enums.contains_key(field))
                );
                for (key, field) in fields {
                    self.read(field, &format!("{path}.{key}"), &format!("{context}.{key}"), facts);
                }
                let keys: Vec<&str> = fields.keys().map(String::as_str).collect();
                facts.insert(format!("{context}: {{{}}}", keys.join(", ")));
                return;
            }
        };
        facts.insert(format!("{context}: {kind}"));
    }

    /// The enum variants and the `null`s that `values` show.
    pub fn shown<'a>(&self, values: impl Iterator<Item = &'a Value>) -> Shown {
        let mut shown = Shown::new();
        values.for_each(|value| self.show(value, "", "", &mut shown));
        shown
    }

    fn show(&self, value: &Value, path: &str, tagged: &str, shown: &mut Shown) {
        if self.is_opaque(path) {
            return;
        }
        let mut add = |variant: &str| {
            shown.entry(tagged.to_owned()).or_default().insert(variant.to_owned());
        };
        match value {
            Value::Null => add(NULL),
            Value::String(text) if self.enums.contains_key(path) => add(text),
            Value::Array(items) => {
                let (path, tagged) = (format!("{path}[]"), format!("{tagged}[]"));
                items.iter().for_each(|item| self.show(item, &path, &tagged, shown));
            }
            Value::Object(fields) => {
                let tags = variants_of(fields, path, |field| self.tags.contains(field));
                for (key, field) in fields {
                    let tagged = format!("{tagged}{tags}.{key}");
                    self.show(field, &format!("{path}.{key}"), &tagged, shown);
                }
            }
            _ => {}
        }
    }

    /// Enum variants the types list and `shown` lacks under any tag, as `path = variant`.
    pub fn missing_from(&self, shown: &Shown) -> Vec<String> {
        let seen: BTreeSet<(String, &str)> = shown
            .iter()
            .flat_map(|(path, variants)| {
                variants.iter().map(move |variant| (untagged(path), variant.as_str()))
            })
            .collect();
        self.enums
            .iter()
            .flat_map(|(path, listed)| listed.iter().map(move |variant| (path, variant)))
            .filter(|(path, variant)| !seen.contains(&((*path).clone(), variant.as_str())))
            .map(|(path, variant)| format!("{path} = {variant}"))
            .collect()
    }
}

/// The variants of the object's own enum fields that `selects` picks by path, as
/// `<kind=budget,state=pending>`.
fn variants_of(fields: &Map<String, Value>, path: &str, selects: impl Fn(&str) -> bool) -> String {
    let variants: Vec<String> = fields
        .iter()
        .filter(|(key, _)| selects(&format!("{path}.{key}")))
        .filter_map(|(key, field)| Some(format!("{key}={}", field.as_str()?)))
        .collect();
    if variants.is_empty() { String::new() } else { format!("<{}>", variants.join(",")) }
}

fn untagged(path: &str) -> String {
    path.split('<')
        .enumerate()
        .map(|(index, part)| match part.split_once('>') {
            Some((_, rest)) if index > 0 => rest,
            _ => part,
        })
        .collect()
}
