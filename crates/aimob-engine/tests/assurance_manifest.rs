//! Recálculo da árvore de assurance em Rust, o primeiro runtime do `assurance/README.md`. O segundo é
//! o TypeScript (`packages/contracts/test/assurance-manifest.ts`); os dois aplicam as mesmas regras e
//! devolvem as mesmas mensagens, para uma divergência entre eles aparecer como diferença de texto e
//! não de semântica.
use aimob_engine::canonical::sha256_hex;
use serde_json::{Map, Number, Value};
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

/// Número na forma do `Number.prototype.toString` do ECMAScript, a mesma do RFC 8785: `5000.0` vira
/// `5000` e `1e-09` vira `1e-9`. É a forma com que a árvore foi selada. O `canonical_json` do motor
/// escreve o `f64` como o serde (`5000.0`), e com ele os goldens não fecham o hash.
fn ecmascript_number(number: &Number) -> String {
    let Some(value) = number.as_f64().filter(|_| number.is_f64()) else {
        return number.to_string();
    };
    assert!(value.is_finite(), "JSON canônico aceita só números finitos");
    if value == 0.0 {
        return "0".into();
    }
    // `{:e}` dá os dígitos mais curtos que voltam ao mesmo f64, como o algoritmo do ECMAScript.
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').expect("forma científica");
    let digits = mantissa.replace('.', "");
    let k = i32::try_from(digits.len()).expect("poucos dígitos");
    let n = exponent.parse::<i32>().expect("expoente") + 1;
    let sign = if value < 0.0 { "-" } else { "" };
    let zeros = |count: i32| "0".repeat(usize::try_from(count).expect("contagem não negativa"));
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", zeros(n - k))
    } else if 0 < n && n <= 21 {
        let (int, frac) = digits.split_at(usize::try_from(n).expect("positivo"));
        format!("{int}.{frac}")
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", zeros(-n))
    } else {
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() { String::new() } else { format!(".{rest}") };
        let e = n - 1;
        format!("{first}{point}e{}{e}", if e > 0 { "+" } else { "" })
    };
    format!("{sign}{body}")
}

/// JSON canônico da árvore: compacto, chaves em ordem de bytes UTF-8, números na forma ECMAScript.
fn canonical_json(value: &Value, output: &mut String) {
    match value {
        Value::Number(number) => output.push_str(&ecmascript_number(number)),
        Value::Array(values) => {
            output.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                canonical_json(value, output);
            }
            output.push(']');
        }
        Value::Object(object) => {
            let mut keys: Vec<_> = object.keys().collect();
            keys.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
            output.push('{');
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                output.push_str(&serde_json::to_string(key).expect("chave serializável"));
                output.push(':');
                canonical_json(&object[key], output);
            }
            output.push('}');
        }
        scalar => output.push_str(&serde_json::to_string(scalar).expect("escalar serializável")),
    }
}

fn document_hash(document: &Map<String, Value>) -> String {
    let mut canonical = String::new();
    canonical_json(&unsealed(document), &mut canonical);
    sha256_hex(canonical.as_bytes())
}

#[test]
fn numbers_take_the_ecmascript_form() {
    let cases = [
        ("5000.0", "5000"),
        ("-12.0", "-12"),
        ("1e-09", "1e-9"),
        ("1.5e-07", "1.5e-7"),
        ("0.000001", "0.000001"),
        ("123.456", "123.456"),
        ("1e21", "1e+21"),
        ("1.25e22", "1.25e+22"),
        ("123456789012345680000", "123456789012345680000"),
        ("0.0", "0"),
        ("42", "42"),
    ];
    for (literal, expected) in cases {
        let Value::Number(number) = serde_json::from_str(literal).expect("número") else {
            unreachable!()
        };
        assert_eq!(ecmascript_number(&number), expected, "{literal}");
    }
}

fn references(document: &Value, entries: &Map<String, Value>, errors: &mut Vec<String>, key: &str) {
    let check =
        |target: &str, entry: Option<&Value>, hash: &Value, errors: &mut Vec<String>| match entry {
            None => errors.push(format!("{key}: referência {target} não é entrada do manifesto")),
            Some(entry) if entry["documentHash"] != *hash => {
                errors.push(format!("{key}: referência {target} com hash divergente do manifesto"));
            }
            Some(_) => {}
        };
    match document {
        Value::Array(values) => values.iter().for_each(|v| references(v, entries, errors, key)),
        Value::Object(object) => {
            if let Some(reference) = object.get("ref").and_then(Value::as_str)
                && ENTRY_FOLDERS.iter().any(|folder| reference.starts_with(folder))
            {
                let entry = entries.values().find(|entry| entry["path"] == reference);
                check(reference, entry, object.get("hash").unwrap_or(&Value::Null), errors);
            }
            if let (Some(id), Some(version), Some(hash)) = (
                object.get("policyId").and_then(Value::as_str),
                object.get("policyVersion").and_then(Value::as_str),
                object.get("policyHash"),
            ) {
                let target = format!("{id}@{version}");
                check(&target, entries.get(&target), hash, errors);
            }
            object.values().for_each(|v| references(v, entries, errors, key));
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
/// registro, e confere as referências entre entradas e a supersessão. Devolve os defeitos; vazio é
/// árvore íntegra.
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
        references(&unsealed(&document), entries, &mut errors, key);
        if let Some(parent) = document.get("extends").and_then(Value::as_str)
            && !entries.keys().any(|other| other.starts_with(&format!("{parent}@")))
        {
            errors.push(format!("{key}: extends {parent} não é entrada do manifesto"));
        }
    }
    errors
}

/// Cópia da árvore numa pasta temporária, apagada ao sair do escopo.
struct Copy(PathBuf);

impl Copy {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "aimob-assurance-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        copy_dir(&tree(), &root);
        Self(root)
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
        let _ = std::fs::remove_dir_all(&self.0);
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
