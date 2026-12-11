//! Medidas de influência por observação: alavancagem, resíduo studentizado interno e externo,
//! distância de Cook e DFFITS.
//!
//! Quando a grandeza deixa de existir numericamente, a observação sai indisponível com motivo,
//! nunca com um valor saturado por piso no denominador (#54).

/// Distância mínima entre a alavancagem e 1 para o resíduo da observação ser identificável.
/// É a mesma regra que tira HC2 e HC3 de execução.
pub const UNIT_LEVERAGE_TOLERANCE: f64 = 1e-12;

/// Fração mínima do quadrado médio residual que a variância sem a observação precisa manter
/// para o resíduo studentizado externo e o DFFITS serem representáveis.
pub const DELETED_VARIANCE_TOLERANCE: f64 = 1e-12;

const UNIT_LEVERAGE: &str = "Alavancagem unitária ou numericamente unitária: o resíduo da observação não é identificável e o resíduo studentizado, a distância de Cook e o DFFITS ficam indefinidos.";
const NO_DELETED_VARIANCE: &str = "Variância residual sem a observação nula ou abaixo da resolução numérica: o resíduo studentizado externo e o DFFITS ficam indefinidos.";
const NO_DELETED_DEGREES: &str = "Graus de liberdade residuais insuficientes sem a observação: o resíduo studentizado externo e o DFFITS ficam indefinidos.";

/// A alavancagem está à distância de 1 que torna o resíduo não identificável.
pub fn unit_leverage(h: f64) -> bool {
    h >= 1.0 - UNIT_LEVERAGE_TOLERANCE
}

/// Medidas por observação; `None` com o motivo em `unavailable_reason` quando indefinida.
pub struct Influence {
    pub leverage: Vec<f64>,
    pub studentized_internal: Vec<Option<f64>>,
    pub studentized_external: Vec<Option<f64>>,
    pub cooks_distance: Vec<Option<f64>>,
    pub dffits: Vec<Option<f64>>,
    pub unavailable_reason: Vec<Option<&'static str>>,
}

/// Entradas do ajuste já calculadas na escala da regressão.
pub struct Fit<'a> {
    pub columns: &'a [Vec<f64>],
    pub inverse: &'a [Vec<f64>],
    pub residuals: &'a [f64],
    pub degrees_of_freedom: f64,
    pub mean_square_error: f64,
    pub has_residual_variance: bool,
}

#[allow(clippy::needless_range_loop)]
pub fn measure(fit: Fit<'_>) -> Influence {
    let nobs = fit.residuals.len();
    let p = fit.columns.len();
    let leverage: Vec<f64> = (0..nobs)
        .map(|row| {
            let mut h = 0.0;
            for i in 0..p {
                for j in 0..p {
                    h += fit.columns[i][row] * fit.inverse[i][j] * fit.columns[j][row];
                }
            }
            h.clamp(0.0, 1.0)
        })
        .collect();
    let mut influence = Influence {
        studentized_internal: vec![None; nobs],
        studentized_external: vec![None; nobs],
        cooks_distance: vec![None; nobs],
        dffits: vec![None; nobs],
        unavailable_reason: vec![None; nobs],
        leverage,
    };
    // Sem variância residual o resultado declara o motivo uma vez, em `numeric_availability`.
    if !fit.has_residual_variance {
        return influence;
    }
    let df = fit.degrees_of_freedom;
    let mse = fit.mean_square_error;
    let s = mse.sqrt();
    for i in 0..nobs {
        let h = influence.leverage[i];
        if unit_leverage(h) {
            influence.unavailable_reason[i] = Some(UNIT_LEVERAGE);
            continue;
        }
        let e = fit.residuals[i];
        let complement = 1.0 - h;
        let internal = e / (s * complement.sqrt());
        influence.studentized_internal[i] = Some(internal);
        influence.cooks_distance[i] = Some(internal * internal / p as f64 * (h / complement));
        if df <= 1.0 {
            influence.unavailable_reason[i] = Some(NO_DELETED_DEGREES);
            continue;
        }
        let deleted_variance = (df * mse - e * e / complement) / (df - 1.0);
        if deleted_variance <= DELETED_VARIANCE_TOLERANCE * mse {
            influence.unavailable_reason[i] = Some(NO_DELETED_VARIANCE);
            continue;
        }
        let external = e / (deleted_variance.sqrt() * complement.sqrt());
        influence.studentized_external[i] = Some(external);
        influence.dffits[i] = Some(external * (h / complement).sqrt());
    }
    influence
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_leverage_is_the_hc2_hc3_rule() {
        assert!(unit_leverage(1.0));
        assert!(unit_leverage(1.0 - UNIT_LEVERAGE_TOLERANCE));
        assert!(!unit_leverage(1.0 - 2.0 * UNIT_LEVERAGE_TOLERANCE));
    }
}
