//! Recálculo da árvore de assurance em Rust, o primeiro runtime do `assurance/README.md`. O segundo é
//! o TypeScript (`packages/contracts/test/assurance-manifest.ts`); os dois aplicam as mesmas regras e
//! devolvem as mesmas mensagens, para uma divergência entre eles aparecer como diferença de texto e
//! não de semântica.
use aimob_engine::assurance::{assurance_hash, assurance_json};
use aimob_engine::canonical::sha256_hex;
use aimob_engine::linear::policy::Policy;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Campo que sela cada documento: o hash cobre o documento inteiro menos ele.
const SEAL_FIELDS: [&str; 3] = ["contractHash", "documentHash", "policyHash"];
/// Pastas da árvore: uma `ref` que começa por uma delas aponta para uma entrada do manifesto.
const ENTRY_FOLDERS: [&str; 4] = ["contracts/", "golden/", "invariants/", "policies/"];

fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assurance")
}

fn seal_field(document: &Map<String, Value>) -> Option<&'static str> {
    let present: Vec<_> = SEAL_FIELDS.into_iter().filter(|f| document.contains_key(*f)).collect();
    (present.len() == 1).then(|| present[0])
}

fn unsealed(document: &Map<String, Value>) -> Value {
    let mut copy = document.clone();
    if let Some(field) = seal_field(document) {
        copy.remove(field);
    }
    Value::Object(copy)
}

fn document_hash(document: &Map<String, Value>) -> String {
    assurance_hash(&unsealed(document)).expect("números finitos")
}

#[test]
fn numbers_take_the_canonical_form_shared_with_typescript() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../../../test/fixtures/assurance/canonical-numbers.json"
    ))
    .expect("casos");
    assert!(!cases.is_empty());
    for case in cases {
        let literal = case["literal"].as_str().expect("literal");
        let value: Value = serde_json::from_str(literal).expect("número");
        assert_eq!(assurance_json(&value).expect("finito"), case["canonical"], "{literal}");
    }
}

/// A forma dos registros gravados é outra, e não muda: os hashes deles dependem dela.
#[test]
fn the_form_of_stored_records_keeps_the_fraction() {
    let value = serde_json::json!({"b": 5000.0, "a": [2.0, 1e-9, 0.00001, 1e21, 42]});
    assert_eq!(
        aimob_engine::canonical::canonical_json(&value).expect("finito"),
        r#"{"a":[2.0,1e-9,0.00001,1e+21,42],"b":5000.0}"#
    );
}

#[test]
fn a_policy_with_an_integer_written_as_float_is_accepted_as_in_typescript() {
    let text = include_str!("../../../test/fixtures/assurance/custom-policy-integral-float.json");
    assert!(text.contains("\"value\": 2.0"));
    let document: Value = serde_json::from_str(text).expect("política");
    let policy = Policy::resolve(None, Some(&document)).expect("selo na forma da árvore");
    assert_eq!(policy.document["thresholds"]["residualOutlier"]["value"], 2.0);
}

/// Confere uma referência para fora da árvore pela regra que o contrato declara em `hashRule` (ADR
/// 0054); devolve o defeito. `reference` é relativa à raiz do repositório.
fn external_defect(
    repository: &Path,
    reference: &str,
    hash: Option<&Value>,
    rule: Option<&Value>,
) -> Option<String> {
    let bytes = || std::fs::read(repository.join(reference)).ok();
    let (rule, actual) = match rule.and_then(Value::as_str) {
        Some("bytes") => ("bytes", bytes().map(|bytes| sha256_hex(&bytes))),
        Some("canonical") => (
            "canonical",
            bytes()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .and_then(|document| assurance_hash(&document).ok()),
        ),
        _ => return Some("sem regra de hash (bytes ou canonical)".into()),
    };
    match actual {
        None => Some(format!("não recalculável pela regra {rule}")),
        Some(actual) if hash.and_then(Value::as_str) != Some(&actual) => {
            Some(format!("com hash divergente do arquivo pela regra {rule}"))
        }
        Some(_) => None,
    }
}

fn references(
    document: &Value,
    entries: &Map<String, Value>,
    errors: &mut Vec<String>,
    key: &str,
    repository: &Path,
) {
    let check =
        |target: &str, entry: Option<&Value>, hash: &Value, errors: &mut Vec<String>| match entry {
            None => errors.push(format!("{key}: referência {target} não é entrada do manifesto")),
            Some(entry) if entry["documentHash"] != *hash => {
                errors.push(format!("{key}: referência {target} com hash divergente do manifesto"));
            }
            Some(_) => {}
        };
    match document {
        Value::Array(values) => {
            values.iter().for_each(|v| references(v, entries, errors, key, repository));
        }
        Value::Object(object) => {
            if let Some(reference) = object.get("ref").and_then(Value::as_str) {
                let (hash, rule) = (object.get("hash"), object.get("hashRule"));
                // Versão superada anterior à ADR 0054 não declara a regra, e documento selado não é
                // reescrito. Sem hash, só passa o arquivo vivo que o contrato identifica por `version`.
                let superseded = !entries[key]["supersededBy"].is_null();
                if ENTRY_FOLDERS.iter().any(|folder| reference.starts_with(folder)) {
                    let entry = entries.values().find(|entry| entry["path"] == reference);
                    check(reference, entry, hash.unwrap_or(&Value::Null), errors);
                } else if (hash.is_some() || rule.is_some() || object.get("version").is_none())
                    && (rule.is_some() || !superseded)
                    && let Some(defect) = external_defect(repository, reference, hash, rule)
                {
                    errors.push(format!("{key}: referência {reference} {defect}"));
                }
            }
            if let (Some(id), Some(version), Some(hash)) = (
                object.get("policyId").and_then(Value::as_str),
                object.get("policyVersion").and_then(Value::as_str),
                object.get("policyHash"),
            ) {
                let target = format!("{id}@{version}");
                check(&target, entries.get(&target), hash, errors);
            }
            object.values().for_each(|v| references(v, entries, errors, key, repository));
        }
        _ => {}
    }
}

fn lineage(key: &str, entry: &Value, entries: &Map<String, Value>, errors: &mut Vec<String>) {
    for (field, inverse) in [("supersedes", "supersededBy"), ("supersededBy", "supersedes")] {
        let Some(target) = entry[field].as_str() else { continue };
        match entries.get(target) {
            None => errors.push(format!("{key}: {field} {target} não é entrada do manifesto")),
            Some(other) if other[inverse] != key => {
                errors.push(format!("{key}: {field} {target} sem {inverse} recíproco"));
            }
            Some(_) => {}
        }
    }
}

/// Recalcula o hash canônico de cada entrada do manifesto e confere contra o selo do arquivo e o
/// registro, e confere as referências (entre entradas e para arquivos do repositório, que é a
/// pasta-mãe de `root`) e a supersessão. Devolve os defeitos; vazio é árvore íntegra.
fn verify_assurance_tree(root: &Path) -> Vec<String> {
    let manifest: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("manifest.json")).expect("manifesto"),
    )
    .expect("manifesto é JSON");
    let entries = manifest["entries"].as_object().expect("manifesto com entradas");
    let mut errors = Vec::new();
    for (key, entry) in entries {
        lineage(key, entry, entries, &mut errors);
        let path = entry["path"].as_str().unwrap_or_default();
        let parsed = std::fs::read_to_string(root.join(path))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let Some(Value::Object(document)) = parsed else {
            errors.push(format!("{key}: hash não recalculável, {path} ausente ou não é JSON"));
            continue;
        };
        let Some(field) = seal_field(&document) else {
            errors.push(format!("{key}: hash sem campo de selo único em {path}"));
            continue;
        };
        let hash = document_hash(&document);
        if document[field] != hash {
            errors.push(format!("{key}: hash recalculado {hash} difere do {field} do arquivo"));
        }
        if entry["documentHash"] != hash {
            errors.push(format!(
                "{key}: hash recalculado {hash} difere do documentHash do manifesto"
            ));
        }
        references(&unsealed(&document), entries, &mut errors, key, &root.join(".."));
        if let Some(parent) = document.get("extends").and_then(Value::as_str)
            && !entries.keys().any(|other| other.starts_with(&format!("{parent}@")))
        {
            errors.push(format!("{key}: extends {parent} não é entrada do manifesto"));
        }
    }
    errors
}

const FACTORS: &str = "method-contract:direct_comparative_factors@1.2.0";
const SUPERSEDED_LINEAR: &str = "method-contract:direct_comparative_linear@1.3.0";
const LINEAR: &str = "method-contract:direct_comparative_linear@1.4.0";
/// Os arquivos fora da árvore que os contratos selam com regra declarada, com os contratos e a
/// regra de cada um. Contrato superado que declara a regra continua conferido.
const EXTERNAL: [(&[&str], &str, &str); 4] = [
    (
        &[FACTORS],
        "protocols/method-execution/1.0.0/methods/direct_comparative_factors/result.schema.json",
        "bytes",
    ),
    (&[SUPERSEDED_LINEAR, LINEAR], "protocols/urban-linear-diagnostics/1.1.0.json", "canonical"),
    (&[LINEAR], "protocols/urban-inference-review/1.1.0.json", "canonical"),
    (&[SUPERSEDED_LINEAR, LINEAR], "test/reference/serial.v1.json", "bytes"),
];

/// Cópia da árvore e dos arquivos que ela referencia, na mesma posição relativa do repositório, numa
/// pasta temporária apagada ao sair do escopo. O campo é a raiz da árvore copiada.
struct Copy(PathBuf);

impl Copy {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let base = std::env::temp_dir().join(format!(
            "aimob-assurance-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let root = base.join("assurance");
        copy_dir(&tree(), &root);
        for (_, reference, _) in EXTERNAL {
            let target = base.join(reference);
            std::fs::create_dir_all(target.parent().expect("pasta")).expect("pasta temporária");
            std::fs::copy(tree().join("..").join(reference), target).expect("cópia");
        }
        Self(root)
    }

    fn external(&self, reference: &str) -> PathBuf {
        self.0.join("..").join(reference)
    }

    fn read(&self, path: &str) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.0.join(path)).expect("legível"))
            .expect("JSON")
    }

    fn write(&self, path: &str, value: &Value) {
        let text = serde_json::to_string_pretty(value).expect("serializável");
        std::fs::write(self.0.join(path), format!("{text}\n")).expect("gravável");
    }

    /// Edita um byte do texto: o primeiro caractere do título, que todo documento da árvore tem.
    fn edit_one_byte(&self, path: &str) {
        let path = self.0.join(path);
        let mut bytes = std::fs::read(&path).expect("legível");
        let marker = b"\"title\": \"";
        let at =
            bytes.windows(marker.len()).position(|w| w == marker).expect("título") + marker.len();
        bytes[at] = if bytes[at] == b'X' { b'Y' } else { b'X' };
        std::fs::write(&path, bytes).expect("gravável");
    }

    /// Muda o documento e o sela de novo, no arquivo e no manifesto: sobra só o defeito plantado.
    fn reseal(&self, key: &str, change: impl FnOnce(&mut Map<String, Value>)) {
        let mut manifest = self.read("manifest.json");
        let path = manifest["entries"][key]["path"].as_str().expect("entrada").to_owned();
        let mut document = self.read(&path);
        let object = document.as_object_mut().expect("objeto");
        change(object);
        let hash = document_hash(object);
        object.insert(seal_field(object).expect("selo").into(), hash.clone().into());
        manifest["entries"][key]["documentHash"] = hash.into();
        self.write(&path, &document);
        self.write("manifest.json", &manifest);
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().expect("pasta temporária"));
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("pasta temporária");
    for entry in std::fs::read_dir(from).expect("árvore legível") {
        let entry = entry.expect("entrada legível");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("tipo").is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("cópia");
        }
    }
}

#[test]
fn every_entry_hash_matches_its_file_and_manifest_and_every_reference_resolves() {
    assert_eq!(verify_assurance_tree(&tree()), Vec::<String>::new());
}

#[test]
fn one_edited_byte_in_any_kind_of_document_breaks_the_verification() {
    for (key, path) in [
        (
            "method-contract:direct_comparative_linear@1.2.0",
            "contracts/direct_comparative_linear/1.2.0.json",
        ),
        (
            "golden-cases:direct_comparative_linear@1.1.0",
            "golden/direct_comparative_linear/1.1.0.json",
        ),
        (
            "method-invariants:direct_comparative_factors@1.1.0",
            "invariants/direct_comparative_factors/1.1.0.json",
        ),
        ("statistical-policy@1.2.0", "policies/statistical-policy/1.2.0.json"),
    ] {
        let copy = Copy::new();
        copy.edit_one_byte(path);
        let errors = verify_assurance_tree(&copy.0);
        assert!(
            errors.iter().any(|e| e.starts_with(&format!("{key}: hash"))),
            "{path}: {errors:?}"
        );
    }
}

#[test]
fn reference_outside_the_manifest_fails_even_when_resealed() {
    let copy = Copy::new();
    copy.reseal("method-contract:direct_comparative_linear@1.2.0", |document| {
        document["goldenCasesRef"]["ref"] = "golden/direct_comparative_linear/9.9.9.json".into();
    });
    assert_eq!(
        verify_assurance_tree(&copy.0),
        [
            "method-contract:direct_comparative_linear@1.2.0: referência golden/direct_comparative_linear/9.9.9.json não é entrada do manifesto"
        ]
    );
}

#[test]
fn reference_with_a_hash_other_than_the_registered_one_fails() {
    let copy = Copy::new();
    copy.reseal("method-contract:direct_comparative_factors@1.1.0", |document| {
        document["oracleOrInvariantsRef"]["hash"] = "0".repeat(64).into();
    });
    assert_eq!(
        verify_assurance_tree(&copy.0),
        [
            "method-contract:direct_comparative_factors@1.1.0: referência invariants/direct_comparative_factors/1.1.0.json com hash divergente do manifesto"
        ]
    );
}

#[test]
fn referenced_policy_with_a_divergent_hash_fails() {
    let copy = Copy::new();
    copy.reseal("method-contract:direct_comparative_linear@1.1.0", |document| {
        document["policyRef"]["policyHash"] = "0".repeat(64).into();
    });
    assert_eq!(
        verify_assurance_tree(&copy.0),
        [
            "method-contract:direct_comparative_linear@1.1.0: referência statistical-policy@1.1.0 com hash divergente do manifesto"
        ]
    );
}

#[test]
fn supersession_to_a_missing_entry_fails() {
    let copy = Copy::new();
    let mut manifest = copy.read("manifest.json");
    manifest["entries"]["statistical-policy@1.2.0"]["supersededBy"] =
        "statistical-policy@9.9.9".into();
    copy.write("manifest.json", &manifest);
    assert_eq!(
        verify_assurance_tree(&copy.0),
        [
            "statistical-policy@1.2.0: supersededBy statistical-policy@9.9.9 não é entrada do manifesto"
        ]
    );
}

/// O mesmo defeito de uma referência, uma vez por contrato que a sela.
fn defects(keys: &[&str], defect: &str) -> Vec<String> {
    keys.iter().map(|key| format!("{key}: referência {defect}")).collect()
}

#[test]
fn changing_a_file_outside_the_tree_breaks_the_contract_that_seals_it() {
    for (keys, reference, rule) in EXTERNAL {
        let copy = Copy::new();
        let path = copy.external(reference);
        let mut document: Value =
            serde_json::from_slice(&std::fs::read(&path).expect("legível")).expect("JSON");
        document["alterado"] = true.into();
        std::fs::write(&path, serde_json::to_vec_pretty(&document).expect("serializável"))
            .expect("gravável");
        assert_eq!(
            verify_assurance_tree(&copy.0),
            defects(keys, &format!("{reference} com hash divergente do arquivo pela regra {rule}"))
        );
    }
}

#[test]
fn the_bytes_rule_seals_the_text_and_the_canonical_rule_only_the_content() {
    let copy = Copy::new();
    for (_, reference, _) in EXTERNAL {
        let path = copy.external(reference);
        let mut bytes = std::fs::read(&path).expect("legível");
        bytes.push(b'\n');
        std::fs::write(path, bytes).expect("gravável");
    }
    let expected: Vec<_> = EXTERNAL
        .into_iter()
        .filter(|(_, _, rule)| *rule == "bytes")
        .flat_map(|(keys, reference, _)| {
            defects(keys, &format!("{reference} com hash divergente do arquivo pela regra bytes"))
        })
        .collect();
    assert_eq!(verify_assurance_tree(&copy.0), expected);
}

#[test]
fn a_missing_file_outside_the_tree_fails() {
    for (keys, reference, rule) in EXTERNAL {
        let copy = Copy::new();
        std::fs::remove_file(copy.external(reference)).expect("removível");
        assert_eq!(
            verify_assurance_tree(&copy.0),
            defects(keys, &format!("{reference} não recalculável pela regra {rule}"))
        );
    }
}

#[test]
fn a_current_contract_without_a_known_hash_rule_for_an_external_reference_fails() {
    for (rule, hash) in [(None, true), (None, false), (Some("sha1"), true)] {
        let copy = Copy::new();
        copy.reseal(FACTORS, |document| {
            let reference = document["resultSchemaRef"].as_object_mut().expect("referência");
            if !hash {
                reference.remove("hash");
            }
            match rule {
                None => drop(reference.remove("hashRule")),
                Some(rule) => drop(reference.insert("hashRule".into(), rule.into())),
            }
        });
        assert_eq!(
            verify_assurance_tree(&copy.0),
            [format!(
                "{FACTORS}: referência {} sem regra de hash (bytes ou canonical)",
                EXTERNAL[0].1
            )]
        );
    }
}
