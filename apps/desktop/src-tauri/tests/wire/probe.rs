//! Variants of a response built by its own serde type: every field the type accepts as `null`
//! goes null at least once, and every enum variant it lists appears at least once.
//!
//! The probe starts from a real response and asks the Rust type, not the TypeScript schema, what
//! it accepts: a change is kept only if `T` deserializes it, and the variant is `T` serialized
//! again, so a skipped `None` comes out absent exactly as the command would send it. Subtrees the
//! type keeps as raw JSON (`serde_json::Value`) accept anything and are left alone: they have no
//! serde shape of their own to vary.
//!
//! The type admits more than the domain produces when a validation rule ties two fields together
//! (an inspection that is `performed` carries its date; an execution's `result` follows its
//! `method`). Those paths are pinned: the probe leaves them as they are, and the variants of a
//! pinned enum must come from samples the journey records.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const SENTINEL: &str = "__wireProbe__";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Segment {
    Key(String),
    Index(usize),
}

type Path = Vec<Segment>;

/// A path the probe must not vary, written as [`render`] prints it (`.document.sample[].id`),
/// with the domain rule that ties it to another field.
pub struct Pin {
    pub path: &'static str,
    pub reason: &'static str,
}

/// An enum field: the variants its type lists and those this sample and its variants show. A
/// variant may stay uncovered: one that carries fields (an internally tagged enum) cannot be
/// reached by swapping a string, and a pinned enum is never swapped; another sample covers it.
pub struct EnumCoverage {
    pub path: String,
    pub listed: Vec<String>,
    pub covered: BTreeSet<String>,
}

pub struct Probed {
    pub variants: Vec<Value>,
    pub enums: Vec<EnumCoverage>,
    /// Pins that matched a path of this sample.
    pub used_pins: BTreeSet<String>,
}

pub fn probe<T: Serialize + DeserializeOwned>(sample: &T, pins: &[Pin]) -> Probed {
    let base = serde_json::to_value(sample).expect("serialize probe sample");
    let accepts = |value: &Value| -> Option<Value> {
        serde_json::from_value::<T>(value.clone())
            .ok()
            .map(|typed| serde_json::to_value(typed).expect("reserialize probe variant"))
    };
    let rejection = |value: &Value| serde_json::from_value::<T>(value.clone()).err();

    let mut nullable: Vec<Path> = Vec::new();
    let mut enums: Vec<(Path, Vec<String>)> = Vec::new();
    let mut coverage = Vec::new();
    let mut used_pins = BTreeSet::new();
    let mut paths = Vec::new();
    collect_paths(&base, &mut Vec::new(), &mut paths);
    let mut opaque: Vec<Path> = Vec::new();
    for path in paths {
        if opaque.iter().any(|root| path.starts_with(root)) {
            continue;
        }
        let current = get(&base, &path).expect("collected path exists");
        if accepts(&with(&base, &path, json!(SENTINEL))).is_some()
            && accepts(&with(&base, &path, json!({ SENTINEL: 0 }))).is_some()
        {
            opaque.push(path);
            continue;
        }
        let rendered = render(&path);
        let pinned = pins.iter().any(|pin| pin.path == rendered);
        if pinned {
            used_pins.insert(rendered.clone());
        }
        if !pinned && !current.is_null() && accepts(&with(&base, &path, Value::Null)).is_some() {
            nullable.push(path.clone());
        }
        if let Some(shown) = current.as_str()
            && let Some(error) = rejection(&with(&base, &path, json!(SENTINEL)))
            && let Some(listed) = listed_variants(&error.to_string())
        {
            coverage.push(EnumCoverage {
                path: rendered,
                listed: listed.clone(),
                covered: BTreeSet::from([shown.to_owned()]),
            });
            if !pinned {
                enums.push((path, listed));
            }
        }
    }
    let mut variants = null_variants(&base, nullable, &accepts);
    let (enum_variants, placed) = enum_variants(&base, &enums, &accepts);
    variants.extend(enum_variants);
    for (path, variant) in placed {
        let rendered = render(&path);
        let entry = coverage.iter_mut().find(|entry| entry.path == rendered).expect("enum path");
        entry.covered.insert(variant);
    }
    let mut seen = BTreeSet::from([base.to_string()]);
    variants.retain(|variant| seen.insert(variant.to_string()));
    Probed { variants, enums: coverage, used_pins }
}

/// Rounds of variants that null as many fields as can be nulled together. A field and one of its
/// ancestors never go null in the same round, so a nested optional field is not hidden by its
/// optional parent; the deepest fields go first.
fn null_variants(
    base: &Value,
    mut remaining: Vec<Path>,
    accepts: &impl Fn(&Value) -> Option<Value>,
) -> Vec<Value> {
    remaining.sort_by_key(|path| std::cmp::Reverse(path.len()));
    let mut variants = Vec::new();
    while !remaining.is_empty() {
        let mut current = base.clone();
        let mut nulled: Vec<Path> = Vec::new();
        let mut left = Vec::new();
        for path in remaining {
            let related =
                nulled.iter().any(|done| done.starts_with(&path) || path.starts_with(done));
            let candidate = with(&current, &path, Value::Null);
            if !related && accepts(&candidate).is_some() {
                current = candidate;
                nulled.push(path);
            } else {
                left.push(path);
            }
        }
        if nulled.is_empty() {
            // Only reachable alone: one variant each.
            for path in left {
                variants.extend(accepts(&with(base, &path, Value::Null)));
            }
            break;
        }
        variants.extend(accepts(&current));
        remaining = left;
    }
    variants
}

/// Rounds that move every enum field to a variant it has not shown yet, until each listed variant
/// appears once or proves unreachable by itself. Returns the variants and what they placed.
fn enum_variants(
    base: &Value,
    enums: &[(Path, Vec<String>)],
    accepts: &impl Fn(&Value) -> Option<Value>,
) -> (Vec<Value>, Vec<(Path, String)>) {
    let mut pending: Vec<(usize, String)> = enums
        .iter()
        .enumerate()
        .flat_map(|(index, (path, listed))| {
            let shown = get(base, path).and_then(Value::as_str).map(str::to_owned);
            listed
                .iter()
                .filter(move |variant| Some(variant.as_str()) != shown.as_deref())
                .map(move |variant| (index, variant.clone()))
        })
        .collect();
    let mut variants = Vec::new();
    let mut placed = Vec::new();
    while !pending.is_empty() {
        let mut current = base.clone();
        let mut moved = BTreeSet::new();
        let mut left = Vec::new();
        for (index, variant) in pending {
            let candidate = with(&current, &enums[index].0, json!(variant));
            if !moved.contains(&index) && accepts(&candidate).is_some() {
                current = candidate;
                moved.insert(index);
                placed.push((enums[index].0.clone(), variant));
            } else if accepts(&with(base, &enums[index].0, json!(variant))).is_some() {
                left.push((index, variant));
            }
        }
        if moved.is_empty() {
            break;
        }
        variants.extend(accepts(&current));
        pending = left;
    }
    (variants, placed)
}

/// `unknown variant `x`, expected one of `a`, `b`` (or `expected `a` or `b``) lists the
/// serialized names of the enum's unit variants.
fn listed_variants(message: &str) -> Option<Vec<String>> {
    let rest = message.strip_prefix(&format!("unknown variant `{SENTINEL}`, expected"))?;
    let listed: Vec<String> = rest.split('`').skip(1).step_by(2).map(str::to_owned).collect();
    (!listed.is_empty()).then_some(listed)
}

/// Every field and the first element of every array, parents before children.
fn collect_paths(value: &Value, prefix: &mut Path, out: &mut Vec<Path>) {
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                prefix.push(Segment::Key(key.clone()));
                out.push(prefix.clone());
                collect_paths(child, prefix, out);
                prefix.pop();
            }
        }
        Value::Array(items) => {
            if let Some(first) = items.first() {
                prefix.push(Segment::Index(0));
                out.push(prefix.clone());
                collect_paths(first, prefix, out);
                prefix.pop();
            }
        }
        _ => {}
    }
}

fn get<'a>(value: &'a Value, path: &[Segment]) -> Option<&'a Value> {
    path.iter().try_fold(value, |node, segment| match segment {
        Segment::Key(key) => node.get(key),
        Segment::Index(index) => node.get(index),
    })
}

fn with(value: &Value, path: &[Segment], replacement: Value) -> Value {
    let mut copy = value.clone();
    let slot = path.iter().try_fold(&mut copy, |node, segment| match segment {
        Segment::Key(key) => node.get_mut(key),
        Segment::Index(index) => node.get_mut(index),
    });
    *slot.expect("probe path exists") = replacement;
    copy
}

fn render(path: &[Segment]) -> String {
    path.iter()
        .map(|segment| match segment {
            Segment::Key(key) => format!(".{key}"),
            // Only the first element is probed; `[]` reads as "every element".
            Segment::Index(_) => "[]".to_owned(),
        })
        .collect()
}
