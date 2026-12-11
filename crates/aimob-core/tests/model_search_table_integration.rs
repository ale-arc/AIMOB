//! Mesa da busca (#717, fatia 3) e coerência de sinais lida pela amostra (#799) no núcleo.

use aimob_core::models::ExecutionMethod;
use aimob_core::models::ExecutionStatus;
use aimob_core::variables::sign_checks;
use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use aimob_engine::linear::search_table;
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

const SUBJECT: Uuid = Uuid::from_u128(717);

fn terreno_referencia() -> Value {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../test/fixtures/terreno-referencia.json"))
            .unwrap();
    let mut document = fixture["document"].clone();
    document["baseDate"] = json!("2026-12-11");
    document["subjects"][0]["id"] = json!(SUBJECT);
    document
}

fn document(wire: Value) -> Document {
    serde_json::from_value(wire).expect("documento válido")
}

#[test]
fn a_busca_nova_publica_sinais_e_projecao_do_avaliando_em_cada_candidato() {
    let dir = tempdir().unwrap();
    let service = AppraisalService::new(
        SqliteStore::open_in_memory().unwrap(),
        LocalFsBlobStore::new(dir.path().join("blobs")).unwrap(),
    );
    let mut wire = terreno_referencia();
    wire["variables"][0]["expectedSign"] = json!("positive");
    wire["variables"][0]["signJustification"] = json!("Área maior, valor total maior.");
    let appraisal = service.create_appraisal(document(wire)).unwrap();
    let execution = service.run_method(appraisal.id, ExecutionMethod::ModelSearch, 1).unwrap();
    assert_eq!(execution.status, ExecutionStatus::Completed);
    let result = execution.result.unwrap();
    assert_eq!(result["engine_version"], search_table::PRODUCER);
    assert_eq!(result["table_contract"], json!(search_table::contract()));
    let candidates = result["candidates"].as_array().unwrap();
    assert!(!candidates.is_empty());
    for candidate in candidates {
        let projection = &candidate["projections"][0];
        assert_eq!(projection["subject_property_id"], json!(SUBJECT.to_string()));
        assert!(projection["point_estimate"].as_f64().unwrap() > 0.0, "{projection}");
        assert!(projection["confidence_interval"]["low"].is_number(), "{projection}");
        for variable in candidate["variables"].as_array().unwrap() {
            let reading = &candidate["original_scale_signs"][variable["key"].as_str().unwrap()];
            assert!(reading["sign"].is_string(), "{reading}");
        }
        if let Some(area) = candidate["original_scale_signs"].get("area_terreno") {
            assert_eq!(
                area["contrary_to_expected"], false,
                "recusados por sinal não entram na mesa"
            );
        }
    }
}

fn regression(minimum: f64, maximum: f64, statistics: bool) -> Value {
    let mut result = json!({
        "dependent_transformation": "identity",
        "coefficients": {"area_terreno": -2.0},
        "transformations": {"area_terreno": "square"},
    });
    if statistics {
        result["descriptive_statistics"] = json!({
            "area_terreno": {"minimum": minimum, "maximum": maximum},
            "valor_total": {"minimum": 10.0, "maximum": 50.0},
        });
    }
    result
}

#[test]
fn coerencia_de_sinal_le_a_regiao_da_amostra_e_declara_o_indefinido() {
    let mut wire = terreno_referencia();
    wire["variables"][0]["expectedSign"] = json!("positive");
    wire["variables"][0]["signJustification"] = json!("Área maior, valor total maior.");
    let document = document(wire);
    // x < 0 sob x²: coeficiente negativo é efeito positivo na escala original.
    let negative = sign_checks(&document, &regression(-10.0, -1.0, true));
    assert!(negative[0].agrees);
    assert!(negative[0].unavailable_reason.is_none());
    // Amostra positiva: a regra de sempre.
    assert!(!sign_checks(&document, &regression(1.0, 10.0, true))[0].agrees);
    // Sinais mistos sob x²: indefinido, com a razão.
    let mixed = sign_checks(&document, &regression(-5.0, 5.0, true));
    assert!(!mixed[0].agrees);
    assert!(mixed[0].unavailable_reason.as_deref().unwrap().contains("monótona"));
    // Resultado sem estatísticas descritivas conserva a regra histórica.
    assert!(!sign_checks(&document, &regression(-10.0, -1.0, false))[0].agrees);
}
