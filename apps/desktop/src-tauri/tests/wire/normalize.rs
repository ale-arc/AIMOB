//! Replaces the identity of one run by deterministic stand-ins of the same form, so the committed
//! fixtures change only when the contract does.
//!
//! Each key of the file numbers its own stand-ins, inside a namespace derived from its name: a
//! value recorded in one key never renumbers another, and two keys never show the same UUID or hash
//! by accident (timestamps carry no namespace). Only a linked id (see [`Identities::link`]) keeps
//! one stand-in across the keys.

use super::TEMP_ROOT;
use aimob_core::sha256_hex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// What every key of the file shares.
pub struct Identities {
    temp_roots: Vec<String>,
    /// Hashes that seal protocol constants; they stay as they are.
    constants: HashSet<String>,
    links: HashMap<String, String>,
}

impl Identities {
    /// `temp_roots` are the paths a response may carry from the run's temporary directories.
    pub fn new(temp_roots: Vec<String>) -> Self {
        Self { temp_roots, constants: HashSet::new(), links: HashMap::new() }
    }

    /// Leaves `constants` as they are in the whole file (see [`collect_protocol_hashes`]).
    pub fn keep_hashes(&mut self, constants: HashSet<String>) {
        self.constants = constants;
    }

    /// Gives the UUID `id` one stand-in in the whole file, named after `name` and not numbered.
    pub fn link(&mut self, name: &str, id: &str) {
        assert!(is_uuid(id), "a ligação {name} precisa de um UUID: {id}");
        let stand_in = uuid_stand_in(&namespace(&format!("links.{name}")), 1);
        assert!(
            !self.links.values().any(|linked| *linked == stand_in),
            "ligação declarada duas vezes: {name}"
        );
        assert!(
            self.links.insert(id.to_owned(), stand_in).is_none(),
            "o id da ligação {name} já tem outra ligação"
        );
    }

    /// Numbers the response and the variants of the `clientSchemas` key `key`.
    pub fn for_response(&self, key: &str) -> Normalizer<'_> {
        self.numbering(key)
    }

    /// Numbers the arguments of the command `name`.
    pub fn for_command(&self, name: &str) -> Normalizer<'_> {
        self.numbering(&format!("commands.{name}"))
    }

    fn numbering(&self, name: &str) -> Normalizer<'_> {
        Normalizer {
            identities: self,
            namespace: namespace(name),
            uuids: HashMap::new(),
            hashes: HashMap::new(),
            timestamps: HashMap::new(),
        }
    }
}

/// Eight hex digits that tell the stand-ins of `name` from the others.
fn namespace(name: &str) -> String {
    sha256_hex(name.as_bytes())[..8].to_owned()
}

fn uuid_stand_in(namespace: &str, number: usize) -> String {
    format!("{namespace}-0000-4000-8000-{number:012x}")
}

/// Hashes of versioned protocol references: a flat object with a version and a hash, such as
/// `{ version, sha256 }` or `{ criterionId, criterionVersion, criterionHash }`. They seal a
/// protocol constant (contract, criterion, profile) the client compares literally; they are not
/// run identity, so they stay as they are wherever they appear.
pub fn collect_protocol_hashes(value: &Value, constants: &mut HashSet<String>) {
    match value {
        Value::Object(fields) => {
            let flat = fields.values().all(|field| !field.is_object() && !field.is_array());
            let versioned = fields.keys().any(|key| key == "version" || key.ends_with("Version"));
            if flat && versioned {
                constants.extend(
                    fields
                        .iter()
                        .filter(|(key, _)| *key == "sha256" || key.ends_with("Hash"))
                        .filter_map(|(_, field)| field.as_str())
                        .filter(|text| is_sha256(text))
                        .map(str::to_owned),
                );
            }
            fields.values().for_each(|field| collect_protocol_hashes(field, constants));
        }
        Value::Array(items) => {
            items.iter().for_each(|item| collect_protocol_hashes(item, constants))
        }
        _ => {}
    }
}

pub struct Normalizer<'a> {
    identities: &'a Identities,
    namespace: String,
    uuids: HashMap<String, String>,
    hashes: HashMap<String, String>,
    timestamps: HashMap<String, String>,
}

impl Normalizer<'_> {
    pub fn normalize(&mut self, value: Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.normalize_text(text)),
            Value::Array(items) => {
                Value::Array(items.into_iter().map(|item| self.normalize(item)).collect())
            }
            Value::Object(fields) => Value::Object(
                fields
                    .into_iter()
                    .map(|(key, mut value)| {
                        if key == "files" {
                            sort_by_extension(&mut value);
                        }
                        let mut value = self.normalize(value);
                        if key == "files" {
                            sort_by_stand_in_path(&mut value);
                        }
                        // Generated DOCX and ZIP sizes vary by a few bytes between runs.
                        if key == "sizeBytes" && value.is_u64() {
                            value = Value::from(1);
                        }
                        // The diagnostic package names the host platform the test runs on.
                        if (key == "os" || key == "arch") && value.is_string() {
                            value = Value::from(format!("<{key}>"));
                        }
                        (key, value)
                    })
                    .collect(),
            ),
            other => other,
        }
    }

    fn normalize_text(&mut self, text: String) -> String {
        if is_uuid(&text) {
            if let Some(stand_in) = self.identities.links.get(&text) {
                return stand_in.clone();
            }
            let next = self.uuids.len() + 1;
            return self
                .uuids
                .entry(text)
                .or_insert_with(|| uuid_stand_in(&self.namespace, next))
                .clone();
        }
        if is_sha256(&text) {
            return self.hash_stand_in(text);
        }
        if is_timestamp(&text) {
            let next = self.timestamps.len();
            return self
                .timestamps
                .entry(text)
                .or_insert_with(|| format!("2026-01-01T{:02}:{:02}:00+00:00", next / 60, next % 60))
                .clone();
        }
        let temp_relative = self.identities.temp_roots.iter().find_map(|root| {
            text.strip_prefix(root.as_str())
                .map(|rest| rest.trim_start_matches(['\\', '/']).replace('\\', "/"))
        });
        let text = match temp_relative {
            Some(name) => normalize_generated_name(format!("{TEMP_ROOT}/{name}")),
            None => text,
        };
        let text = mask_report_stem(&text);
        if text.len() > 64 { self.replace_embedded_hashes(&text) } else { text }
    }

    fn hash_stand_in(&mut self, hash: String) -> String {
        if self.identities.constants.contains(&hash) {
            return hash;
        }
        let next = self.hashes.len() + 1;
        self.hashes.entry(hash).or_insert_with(|| format!("{}{next:056x}", self.namespace)).clone()
    }

    /// Content addresses inside paths (`blobs/sha256/<hash>.docx`) get the same stand-in as the
    /// bare hash, so a path and the descriptor it belongs to stay consistent.
    fn replace_embedded_hashes(&mut self, text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut output = String::with_capacity(text.len());
        let mut index = 0;
        while index < chars.len() {
            let run = chars[index..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
            if run == 64 {
                output.push_str(&self.hash_stand_in(chars[index..index + 64].iter().collect()));
            } else {
                output.extend(&chars[index..index + run.max(1)]);
            }
            index += run.max(1);
        }
        output
    }
}

/// The backup manifest lists files ordered by their real content address, which changes with
/// every generated DOCX; after normalization the order is restored over the stand-ins.
fn sort_by_stand_in_path(files: &mut Value) {
    if let Value::Array(entries) = files {
        entries.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    }
}

/// Before normalization, numbers the manifest's files by kind of file rather than by their real
/// content address: with two generated blobs (DOCX and derived PDF) the address order changes
/// between runs and would swap their stand-ins.
fn sort_by_extension(files: &mut Value) {
    if let Value::Array(entries) = files {
        entries.sort_by_key(|entry| {
            entry["path"]
                .as_str()
                .and_then(|path| path.rsplit_once('.'))
                .map(|(_, ext)| ext.to_string())
        });
    }
}

/// Staged report files are named after the first eight hex digits of the report's id
/// (`aimob-laudo-1a2b3c4d.docx`), which changes every run.
fn mask_report_stem(text: &str) -> String {
    const STEM: &str = "aimob-laudo-";
    let Some(start) = text.find(STEM).map(|index| index + STEM.len()) else {
        return text.to_owned();
    };
    let id = text[start..].chars().take_while(char::is_ascii_hexdigit).count();
    if id == 8 { format!("{}<id>{}", &text[..start], &text[start + 8..]) } else { text.to_owned() }
}

/// Generated file names carry a timestamp and a random suffix; keep only their stable stem.
fn normalize_generated_name(path: String) -> String {
    match path.find("aimob-pre-restore-") {
        Some(index) => format!("{}aimob-pre-restore-<stamp>.zip", &path[..index]),
        None => path,
    }
}

fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.char_indices().all(|(index, c)| match index {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// RFC 3339 date-time with zone (`2026-12-10T21:53:58.123+00:00` or `…Z`).
fn is_timestamp(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits_at = |positions: &[usize]| positions.iter().all(|&i| bytes[i].is_ascii_digit());
    text.len() >= 20
        && digits_at(&[0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18])
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[13] == b':'
        && bytes[16] == b':'
        && (text.ends_with('Z') || bytes[text.len() - 6] == b'+' || bytes[text.len() - 6] == b'-')
}
