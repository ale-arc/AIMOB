//! Paridade numérica com o modelo de referência de terreno urbano (34 dados).
//!
//! O fixture `test/fixtures/terreno-referencia.json` é a fonte única do exemplo aberto pela
//! bancada e do oráculo de referência. Paridade delimitada não é claim de conformidade.

use aimob_core::models::ExecutionMethod;
use aimob_core::models::ExecutionStatus;
use aimob_core::{AppraisalService, LocalFsBlobStore, SqliteStore, domain::Document};
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

const FIXTURE: &str = include_str!("../../../test/fixtures/terreno-referencia.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture JSON válido")
}

fn document(subject_id: Uuid) -> Document {
    let mut document = fixture()["document"].clone();
    document["baseDate"] = json!("2026-12-10");
    document["subjects"][0]["id"] = json!(subject_id);
    serde_json::from_value(document).expect("documento do exemplo válido")
}

fn number(value: &Value, pointer: &str) -> f64 {
    value.pointer(pointer).and_then(Value::as_f64).unwrap_or_else(|| panic!("{pointer} ausente"))
}

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: AIMOB {actual} × referência {expected} (tolerância {tolerance})"
    );
}

fn regression_result() -> Value {
    let dir = tempdir().expect("tempdir");
    let service = AppraisalService::new(
        SqliteStore::open_in_memory().expect("sqlite"),
        LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs"),
    );
    let appraisal = service.create_appraisal(document(Uuid::new_v4())).expect("criar exemplo");
    let execution = service
        .run_method(appraisal.id, ExecutionMethod::Regression, 1)
        .expect("executar regressão");
    assert_eq!(execution.status, ExecutionStatus::Completed);
    execution.result.expect("resultado")
}

#[test]
fn terreno_referencia_contribuicao_por_elemento_soma_as_variacoes_da_anova() {
    let result = regression_result();
    let observations = result["observations"].as_array().expect("observações");
    let column = |name: &str| -> f64 {
        observations.iter().map(|row| number(row, &format!("/variation/{name}"))).sum()
    };
    let percent = |name: &str| -> f64 {
        observations.iter().map(|row| number(row, &format!("/variation/{name}_percent"))).sum()
    };
    // Referência: variação total 7.637.895,30 e residual 698.187,10 na escala da regressão.
    close(column("initial"), 7_637_895.30, 0.05, "variação inicial");
    close(column("residual"), 698_187.10, 0.05, "variação residual");
    close(column("initial"), number(&result, "/anova/total/sum_squares"), 1e-3, "SQtot da ANOVA");
    close(
        column("residual"),
        number(&result, "/anova/residual/sum_squares"),
        1e-3,
        "SQres da ANOVA",
    );
    close(
        column("explained"),
        number(&result, "/anova/regression/sum_squares"),
        1e-3,
        "SQreg da ANOVA",
    );
    for name in ["initial", "residual", "explained"] {
        close(percent(name), 100.0, 1e-4, &format!("percentuais de {name}"));
    }
    for row in observations {
        assert!(row["element_id"].as_str().is_some_and(|id| !id.is_empty()));
    }
}

#[test]
fn terreno_referencia_reproduz_o_modelo_e_a_projecao_de_referencia() {
    let result = regression_result();
    let oracle = fixture()["reference"].clone();

    // O oráculo traz coeficientes com seis casas e estatísticas t com duas.
    for (name, expected) in oracle["coefficients"].as_object().expect("coeficientes") {
        let base = format!("/coefficient_statistics/{name}");
        let estimate = number(&result, &format!("{base}/estimate"));
        close(estimate, expected.as_f64().unwrap(), 5e-6, &format!("coeficiente de {name}"));
        let t = number(&result, &format!("{base}/t_statistic"));
        close(t, number(&oracle, &format!("/tStatistics/{name}")), 0.005, &format!("t de {name}"));
    }
    close(number(&result, "/r_squared"), number(&oracle, "/determination"), 5e-5, "R²");
    close(
        number(&result, "/adjusted_r_squared"),
        number(&oracle, "/adjustedDetermination"),
        5e-5,
        "R² ajustado",
    );
    close(number(&result, "/f_statistic"), number(&oracle, "/fStatistic"), 0.005, "F");
    close(
        number(&result, "/fit_statistics/residual_standard_error"),
        number(&oracle, "/residualStandardError"),
        0.005,
        "desvio-padrão",
    );

    // Diagnóstico complementar (#725): faixas de normalidade e ajuste em R$ do quadro de referência.
    let bands: Vec<u64> = result["complementary_diagnostics"]["normality_bands"]["bands"]
        .as_array()
        .expect("faixas")
        .iter()
        .map(|band| band["count"].as_u64().expect("contagem"))
        .collect();
    assert_eq!(bands, [24, 30, 33], "resíduos padronizados em ±1, ±1,64 e ±1,96");
    let fit = "/complementary_diagnostics/estimate_scale_fit";
    close(number(&result, &format!("{fit}/r_squared")), 0.8986, 5e-5, "R² em R$");
    close(number(&result, &format!("{fit}/correlation")), 0.9479, 5e-5, "correlação em R$");
    close(number(&result, &format!("{fit}/standard_deviation")), 637_885.23, 0.01, "DP em R$");
    close(
        number(&result, "/partial_correlation_matrix/valor_total/area_terreno"),
        0.9426,
        5e-5,
        "parcial da área",
    );

    // Projeção: moda (ŷ² na escala original), IC e intervalo de predição a 80 %, ao centavo.
    let projection = &result["projections"][0];
    close(
        number(projection, "/point_estimate"),
        number(&oracle, "/projection/total"),
        0.01,
        "estimativa",
    );
    for (key, name) in
        [("confidence_interval", "confidence80"), ("prediction_interval", "prediction80")]
    {
        for (bound, index) in [("low", 0), ("high", 1)] {
            close(
                number(projection, &format!("/{key}/{bound}")),
                number(&oracle, &format!("/projection/{name}/{index}")),
                0.01,
                &format!("{name} {bound}"),
            );
        }
    }
    assert_eq!(
        result.pointer("/compliance/subjects/0/precision/grade").and_then(Value::as_str),
        oracle.pointer("/projection/precisionGrade").and_then(Value::as_str),
        "grau de precisão"
    );
}
