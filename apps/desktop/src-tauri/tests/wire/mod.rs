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
pub mod normalize;
pub mod probe;
pub mod shape;

use coverage::Coverage;
use normalize::{Identities, collect_protocol_hashes};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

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
    identities: Identities,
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
            identities: Identities::new(temp_roots),
        }
    }

    /// Keeps `id` recognizable across the keys of the file, for a test that combines the fixtures
    /// of two of them. Every other id is numbered by key.
    pub fn link(&mut self, name: &str, id: Uuid) {
        self.identities.link(name, &id.to_string());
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

    /// The file's content, with the stand-ins of each key numbered on their own. The variants
    /// continue the numbering of the response they vary.
    fn normalized(&self) -> Value {
        let mut responses = Map::new();
        let mut variants = Map::new();
        let keys: BTreeSet<_> = self.responses.keys().chain(self.variants.keys()).collect();
        for key in keys {
            let mut normalizer = self.identities.for_key(key);
            if let Some(response) = self.responses.get(key) {
                responses.insert((*key).into(), normalizer.normalize(response.clone()));
            }
            let values: Vec<Value> = self
                .variants
                .get(key)
                .into_iter()
                .flatten()
                .map(|value| normalizer.normalize(value.clone()))
                .collect();
            if !values.is_empty() {
                variants.insert((*key).into(), Value::Array(values));
            }
        }
        let mut commands = Map::new();
        for (name, (args, key)) in &self.commands {
            let args = self.identities.for_key(&format!("commands.{name}")).normalize(args.clone());
            commands.insert((*name).into(), json!({ "args": args, "response": key }));
        }
        let exceptions: Map<String, Value> =
            EXCEPTIONS.iter().map(|(name, reason)| ((*name).into(), json!(reason))).collect();
        json!({
            "protocol": "aimob-ipc-0.1.0",
            "commands": commands,
            "exceptions": exceptions,
            "responses": responses,
            "variants": variants,
        })
    }

    /// Compares the normalized fixtures with the committed files, or rewrites them on request.
    pub fn verify_or_update(mut self) {
        // Before reducing: a record left with only scalars would read as a protocol reference.
        self.identities.keep_hashes(self.protocol_hashes());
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
        let root = self.normalized();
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

#[cfg(test)]
mod tests {
    use super::*;

    const APPRAISAL: Uuid = Uuid::from_u128(0xa1);
    const EXECUTION: Uuid = Uuid::from_u128(0xe1);

    fn record(id: Uuid, hash: char, created_at: &str) -> Value {
        json!({
            "id": id, "appraisalId": APPRAISAL, "executionId": EXECUTION,
            "hash": hash.to_string().repeat(64), "createdAt": created_at
        })
    }

    /// `appraisal` and `get_appraisal` come first in the file, before everything they could shift.
    fn fixtures(appraisals: &[Value], args: Value) -> Value {
        let mut wire = WireFixtures::new(&[]);
        wire.link("appraisal", APPRAISAL);
        wire.command("get_appraisal", args, "appraisal");
        wire.command("list_decisions", record(EXECUTION, 'd', "2026-12-12T10:00:00Z"), "decisions");
        wire.record("appraisal", &appraisals);
        wire.record("decisions", &[record(Uuid::from_u128(0xd1), 'd', "2026-12-12T11:00:00Z")]);
        wire.variants
            .insert("decisions", vec![record(Uuid::from_u128(0xd2), 'e', "2026-12-12T12:00:00Z")]);
        wire.normalized()
    }

    #[test]
    fn a_value_added_to_one_key_leaves_the_stand_ins_of_the_others() {
        let first = record(APPRAISAL, 'a', "2026-12-12T08:00:00Z");
        let added = record(Uuid::from_u128(0xa2), 'b', "2026-12-12T09:00:00Z");
        let before = fixtures(std::slice::from_ref(&first), json!({ "appraisalId": APPRAISAL }));
        let after = fixtures(&[added.clone(), first], added);

        assert_ne!(after["responses"]["appraisal"], before["responses"]["appraisal"]);
        assert_ne!(after["commands"]["get_appraisal"], before["commands"]["get_appraisal"]);
        assert_eq!(after["responses"]["decisions"], before["responses"]["decisions"]);
        assert_eq!(after["variants"], before["variants"]);
        assert_eq!(after["commands"]["list_decisions"], before["commands"]["list_decisions"]);
    }

    #[test]
    fn only_a_linked_id_has_the_same_stand_in_in_two_keys() {
        let appraisal = record(APPRAISAL, 'a', "2026-12-12T08:00:00Z");
        let root = fixtures(&[appraisal], json!({ "appraisalId": APPRAISAL }));
        let appraisal = &root["responses"]["appraisal"][0];
        let decision = &root["responses"]["decisions"][0];
        let variant = &root["variants"]["decisions"][0];

        assert_eq!(appraisal["id"], appraisal["appraisalId"]);
        assert_eq!(decision["appraisalId"], appraisal["id"]);
        assert_eq!(root["commands"]["get_appraisal"]["args"]["appraisalId"], appraisal["id"]);
        assert_ne!(decision["executionId"], appraisal["executionId"]);
        assert_eq!(variant["executionId"], decision["executionId"]);
        assert_ne!(variant["id"], decision["id"]);
        assert_ne!(decision["hash"], appraisal["hash"]);
    }
}
