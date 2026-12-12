//! Selagem da política estatística nos testes que mudam um limiar dela.

use aimob_engine::assurance::assurance_hash;
use serde_json::{Value, json};

/// Sela de novo a política alterada: o hash cobre o documento inteiro menos o próprio `policyHash`.
pub fn seal_policy(policy: &mut Value) {
    policy.as_object_mut().unwrap().remove("policyHash");
    policy["policyHash"] = json!(assurance_hash(policy).unwrap());
}
