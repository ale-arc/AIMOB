//! Contract verification for factor treatment inputs.

use crate::EngineError;

const FACTORS_METHOD_ID: &str = "direct_comparative_factors";

const SEALED_CONTRACT_HASH_V1_0_0: &str =
    "9781e70cf1934270a9f2023c72fa9b3630918dd54fa30cbf9b8c8f0966aea1ce";
const SEALED_CONTRACT_HASH_V1_1_0: &str =
    "e2779a143f9d6d1125e64998f35c911cf30eff54cb017304608172324c381e12";
const SEALED_CONTRACT_HASH_V1_2_0: &str =
    "e0bb87ff76a838380d674151f63bd95cb323b8f9214eb852751ee5c857c84eb0";

pub fn verify_method_envelope(
    envelope: &serde_json::Value,
) -> Result<serde_json::Value, EngineError> {
    if let Some(method_id) = envelope.get("method_id") {
        let method_str = method_id.as_str().ok_or_else(|| {
            EngineError::Domain("O campo method_id deve ser uma string.".to_string())
        })?;
        if method_str != FACTORS_METHOD_ID {
            return Err(EngineError::Domain(format!(
                "O trabalho declara o método {method_str}, e este despacho é do {FACTORS_METHOD_ID}."
            )));
        }

        let version = envelope.get("method_version").and_then(|v| v.as_str()).ok_or_else(|| {
            EngineError::Domain(
                "O envelope do método não declara a versão do seu contrato.".to_string(),
            )
        })?;

        let snapshot = envelope.get("method_contract_snapshot").ok_or_else(|| {
            EngineError::Domain("O envelope do método não carrega o contrato por hash.".to_string())
        })?;

        let declared_hash = snapshot.get("sha256").and_then(|v| v.as_str()).ok_or_else(|| {
            EngineError::Domain("O snapshot do contrato não possui hash sha256.".to_string())
        })?;

        let expected_hash = match version {
            "1.0.0" => SEALED_CONTRACT_HASH_V1_0_0,
            "1.1.0" => SEALED_CONTRACT_HASH_V1_1_0,
            "1.2.0" => SEALED_CONTRACT_HASH_V1_2_0,
            _ => {
                return Err(EngineError::Domain(format!(
                    "Versão de contrato de assurance não reconhecida: {version}."
                )));
            }
        };

        if declared_hash != expected_hash {
            return Err(EngineError::Domain(format!(
                "O contrato declarado no trabalho ({declared_hash}) não é o contrato registrado de {FACTORS_METHOD_ID}@{version} ({expected_hash})."
            )));
        }

        let payload = envelope.get("method_payload").ok_or_else(|| {
            EngineError::Domain("O envelope do método não carrega o payload do método.".to_string())
        })?;

        return Ok(payload.clone());
    }

    Ok(envelope.clone())
}
