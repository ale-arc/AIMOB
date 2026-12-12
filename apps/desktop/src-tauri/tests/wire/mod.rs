//! IPC wire fixtures, decoded by the TypeScript client (`apps/web/src/client/wire-fixtures.test.ts`)
//! and replayed through the real command handler (`tests/ipc_wire_contract.rs`):
//!
//! - `commands`: the arguments of every registered command, as the client sends them to `invoke`,
//!   and the `clientSchemas` key that decodes its response;
//! - `responses`: one real response per key, recorded from the offline journey;
//! - `variants`: the same responses varied by their own serde type (see [`probe`]), so optional
//!   fields go `null` and enums show every variant, each reduced to what it adds (see [`minimal`]);
//! - `exceptions`: commands left without fixtures, each with its reason.
//!
//! Identity values are replaced by deterministic stand-ins of the same form (UUID, SHA-256,
//! RFC 3339 timestamp, temporary path), so the committed file changes only when the wire shape or
//! the calculated content changes. A second file lists the enum variants and `null`s the fixtures
//! show; one that stops showing fails the test. So does any divergence; regenerate with
//! `AIMOB_UPDATE_WIRE_FIXTURES=1 cargo test -p aimob-desktop --test integration full_offline_journey`.
#![allow(dead_code)]

pub mod coverage;
pub mod minimal;
pub mod probe;
pub mod shape;

use coverage::Coverage;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

const FIXTURE_RELATIVE_PATH: &str = "protocols/ipc/0.1.0/wire-fixtures.json";

/// Placeholder for the temporary directory in normalized paths; the replay maps it back.
pub const TEMP_ROOT: &str = "<tmp>";

/// Registered commands without fixtures, each with the reason. Keep it short: a command here is a
/// command whose wire shape nothing checks.
pub const EXCEPTIONS: &[(&str, &str)] = &[];

const INSPECTION_RULE: &str = "inspection::validate: `performed` exige performedAt, e \
                               `not_performed` não admite performedAt, escopo nem vistoriador";
const EXECUTION_RULE: &str = "o result de uma execução tem a forma do seu method";
const UPDATE_CHECK_RULE: &str = "UpdateCheck: só o status `available` traz a versão anunciada; \
                                 os demais saem de `without_update`";

/// Paths the probe leaves alone, per `clientSchemas` key (see [`probe::Pin`]).
const PINS: &[(&str, &str, &str)] = &[
    ("execution", ".method", EXECUTION_RULE),
    ("executions", "[].record.method", EXECUTION_RULE),
    ("history", "[].document.subjects[].dossier.inspection.status", INSPECTION_RULE),
    ("history", "[].document.subjects[].dossier.inspection.performedAt", INSPECTION_RULE),
    ("updateCheck", ".status", UPDATE_CHECK_RULE),
];

fn pins_for(schema_key: &str) -> Vec<probe::Pin> {
    PINS.iter()
        .filter(|(key, _, _)| *key == schema_key)
        .map(|(_, path, reason)| probe::Pin { path, reason })
        .collect()
}

struct ProbedType {
    shapes: shape::Shapes,
    roundtrip: minimal::Roundtrip,
}

/// Records the wire fixtures of a journey; see the module documentation for the file layout.
pub struct WireFixtures {
    commands: BTreeMap<&'static str, (Value, &'static str)>,
    responses: BTreeMap<&'static str, Value>,
    variants: BTreeMap<&'static str, Vec<Value>>,
    /// What the probes learned about the type of each probed key.
    probed: BTreeMap<&'static str, ProbedType>,
    /// `key.path` of every pin some sample matched; a pin nothing matches is stale.
    used_pins: BTreeSet<String>,
    temp_roots: Vec<String>,
}

impl WireFixtures {
    /// `temp_roots` are the temporary directories whose paths may leak into responses.
    pub fn new(temp_roots: &[&Path]) -> Self {
        let temp_roots = temp_roots
            .iter()
            .flat_map(|root| {
                let raw = root.to_string_lossy().into_owned();
                let forward = raw.replace('\\', "/");
                [raw, forward]
            })
            .collect();
        Self {
            commands: BTreeMap::new(),
            responses: BTreeMap::new(),
            variants: BTreeMap::new(),
            probed: BTreeMap::new(),
            used_pins: BTreeSet::new(),
            temp_roots,
        }
    }

    /// The arguments `name` receives from the client and the `clientSchemas` key of its response.
    pub fn command(&mut self, name: &'static str, args: Value, response_key: &'static str) {
        assert!(args.is_object(), "argumentos de {name} precisam ser um objeto");
        assert!(
            self.commands.insert(name, (args, response_key)).is_none(),
            "comando registrado duas vezes: {name}"
        );
    }

    /// A real response for `schema_key`, for types whose serde shape has nothing to vary or that
    /// do not deserialize.
    pub fn record<T: Serialize>(&mut self, schema_key: &'static str, response: &T) {
        let value = serde_json::to_value(response).expect("serialize wire response");
        assert!(
            self.responses.insert(schema_key, value).is_none(),
            "resposta registrada duas vezes: {schema_key}"
        );
    }

    /// A real response plus the variants its own type admits (`null` fields, enum variants).
    pub fn record_probed<T: Serialize + DeserializeOwned>(
        &mut self,
        schema_key: &'static str,
        response: &T,
    ) {
        self.record(schema_key, response);
        self.add_variants(schema_key, response);
    }

    /// Variants of an extra sample for a key already recorded: a second response whose optional
    /// parts are filled where the first had them empty.
    pub fn add_variants<T: Serialize + DeserializeOwned>(
        &mut self,
        schema_key: &'static str,
        sample: &T,
    ) {
        let probed = probe::probe(sample, &pins_for(schema_key));
        let variants = self.variants.entry(schema_key).or_default();
        let sample = serde_json::to_value(sample).expect("serialize wire sample");
        if self.responses.get(schema_key) != Some(&sample) {
            variants.push(sample);
        }
        self.probed
            .entry(schema_key)
            .or_insert_with(|| ProbedType {
                shapes: shape::Shapes::default(),
                roundtrip: probe::roundtrip::<T>,
            })
            .shapes
            .learn(&probed);
        variants.extend(probed.variants);
        self.used_pins
            .extend(probed.used_pins.into_iter().map(|path| format!("{schema_key}{path}")));
    }

    /// Reduces the variants of each key to what they add to its response. Only now: a sample
    /// recorded late may be the one that tells an enum from free text.
    fn minimize(&mut self) {
        for (key, variants) in &mut self.variants {
            let ProbedType { shapes, roundtrip } = &self.probed[key];
            *variants = minimal::minimize(
                self.responses.get(key),
                std::mem::take(variants),
                shapes,
                &pins_for(key),
                *roundtrip,
            );
        }
    }

    fn protocol_hashes(&self) -> HashSet<String> {
        let mut constants = HashSet::new();
        self.responses
            .values()
            .chain(self.variants.values().flatten())
            .chain(self.commands.values().map(|(args, _)| args))
            .for_each(|value| collect_protocol_hashes(value, &mut constants));
        constants
    }

    /// The response and the variants recorded for `key`.
    fn values(&self, key: &str) -> impl Iterator<Item = &Value> {
        self.responses.get(key).into_iter().chain(self.variants.get(key).into_iter().flatten())
    }

    /// What the fixtures of each probed key show of its type.
    fn coverage(&self) -> Coverage {
        self.probed
            .iter()
            .map(|(key, probed)| ((*key).to_owned(), probed.shapes.shown(self.values(key))))
            .filter(|(_, shown)| !shown.is_empty())
            .collect()
    }

    /// Compares the normalized fixtures with the committed files, or rewrites them on request.
    pub fn verify_or_update(mut self) {
        // Before reducing: a record left with only scalars would read as a protocol reference.
        let constants = self.protocol_hashes();
        self.minimize();
        let coverage = self.coverage();
        let nothing = shape::Shown::new();
        let unshown: Vec<String> = self
            .probed
            .iter()
            .flat_map(|(key, ProbedType { shapes, .. })| {
                let missing = shapes.missing_from(coverage.get(*key).unwrap_or(&nothing));
                missing.into_iter().map(move |variant| format!("{key}{variant}"))
            })
            .collect();
        assert!(
            unshown.is_empty(),
            "variantes de enum que nenhuma fixture mostra (a sonda não as monta sozinha: enum \
             fixado ou com campos); registre uma amostra com add_variants: {unshown:#?}"
        );
        let stale: Vec<String> = PINS
            .iter()
            .map(|(key, path, _)| format!("{key}{path}"))
            .filter(|pin| !self.used_pins.contains(pin))
            .collect();
        assert!(stale.is_empty(), "pinos que nenhuma amostra alcança: {stale:#?}");
        for (name, (_, key)) in &self.commands {
            assert!(
                self.responses.contains_key(key),
                "{name} responde com {key}, que não tem resposta registrada"
            );
        }
        coverage::refuse_lost(&coverage, &read_committed(coverage::RELATIVE_PATH));
        let mut normalizer =
            Normalizer { temp_roots: self.temp_roots, constants, ..Normalizer::default() };
        let mut responses = Map::new();
        for (key, value) in self.responses {
            responses.insert(key.into(), normalizer.normalize(value));
        }
        let mut variants = Map::new();
        for (key, values) in self.variants {
            let values: Vec<Value> =
                values.into_iter().map(|value| normalizer.normalize(value)).collect();
            if !values.is_empty() {
                variants.insert(key.into(), Value::Array(values));
            }
        }
        let mut commands = Map::new();
        for (name, (args, key)) in self.commands {
            commands.insert(
                name.into(),
                json!({ "args": normalizer.normalize(args), "response": key }),
            );
        }
        let exceptions: Map<String, Value> =
            EXCEPTIONS.iter().map(|(name, reason)| ((*name).into(), json!(reason))).collect();
        let root = json!({
            "protocol": "aimob-ipc-0.1.0",
            "commands": commands,
            "exceptions": exceptions,
            "responses": responses,
            "variants": variants,
        });
        let rendered =
            format!("{}\n", serde_json::to_string_pretty(&root).expect("render fixtures"));

        let files = [
            (FIXTURE_RELATIVE_PATH, rendered),
            (coverage::RELATIVE_PATH, coverage::render(&coverage)),
        ];
        if std::env::var_os("AIMOB_UPDATE_WIRE_FIXTURES").is_some() {
            for (relative, rendered) in files {
                fs::write(repository_path(relative), rendered).expect("write wire fixtures");
            }
            return;
        }
        let outdated: Vec<String> = files
            .iter()
            .filter(|(relative, rendered)| read_committed(relative) != *rendered)
            .map(|(relative, rendered)| {
                let name = relative.rsplit('/').next().expect("file name");
                let actual =
                    std::env::temp_dir().join(format!("aimob-{}", name.replace(".", ".actual.")));
                fs::write(&actual, rendered).expect("write actual wire fixtures");
                format!("{relative} (saída atual em {})", actual.display())
            })
            .collect();
        assert!(
            outdated.is_empty(),
            "O contrato de fio do IPC mudou e está desatualizado: {outdated:#?}. Regenere com \
             AIMOB_UPDATE_WIRE_FIXTURES=1 e confira o diff: o cliente TypeScript decodifica as \
             fixtures."
        );
    }
}

fn read_committed(relative: &str) -> String {
    fs::read_to_string(repository_path(relative)).unwrap_or_default().replace("\r\n", "\n")
}

fn repository_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(relative)
}

/// Hashes of versioned protocol references: a flat object with a version and a hash, such as
/// `{ version, sha256 }` or `{ criterionId, criterionVersion, criterionHash }`. They seal a
/// protocol constant (contract, criterion, profile) the client compares literally; they are not
/// run identity, so they stay as they are wherever they appear.
fn collect_protocol_hashes(value: &Value, constants: &mut HashSet<String>) {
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

#[derive(Default)]
struct Normalizer {
    temp_roots: Vec<String>,
    constants: HashSet<String>,
    uuids: HashMap<String, String>,
    hashes: HashMap<String, String>,
    timestamps: HashMap<String, String>,
}

impl Normalizer {
    fn normalize(&mut self, value: Value) -> Value {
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
            let next = self.uuids.len() + 1;
            return self
                .uuids
                .entry(text)
                .or_insert_with(|| format!("00000000-0000-4000-8000-{next:012x}"))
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
        let temp_relative = self.temp_roots.iter().find_map(|root| {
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
        if self.constants.contains(&hash) {
            return hash;
        }
        let next = self.hashes.len() + 1;
        self.hashes.entry(hash).or_insert_with(|| format!("{next:064x}")).clone()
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
