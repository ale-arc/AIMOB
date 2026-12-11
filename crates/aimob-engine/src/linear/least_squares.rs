//! Numerical ownership shared by fitting and candidate evaluation. No domain or queue state.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumericalContract {
    pub version: String,
    pub sha256: String,
}
pub fn numerical_contract() -> NumericalContract {
    NumericalContract {
        version: "1.0.0".into(),
        sha256: crate::canonical::sha256_hex(include_bytes!(
            "../../../../protocols/linear-numerics/1.0.0.json"
        )),
    }
}
pub fn validate(reference: Option<&NumericalContract>) -> Result<(), String> {
    if reference.is_some_and(|reference| *reference != numerical_contract()) {
        return Err("Versão ou hash do contrato numérico divergente.".into());
    }
    Ok(())
}
pub fn correlation(left: &[f64], right: &[f64]) -> Result<f64, Failure> {
    if left.is_empty() || left.len() != right.len() {
        return Err(Failure::Shape);
    }
    let center = |values: &[f64]| -> Result<Vec<f64>, Failure> {
        let average = mean(values)?;
        let values: Vec<_> = values.iter().map(|value| value - average).collect();
        let scale = values.iter().copied().map(f64::abs).fold(0., f64::max);
        if !scale.is_finite() {
            return Err(Failure::Instability);
        }
        if scale == 0. {
            return Err(Failure::Singular);
        }
        let normalized: Vec<_> = values.iter().map(|value| value / scale).collect();
        let length = norm(normalized.iter().copied());
        Ok(normalized.iter().map(|value| value / length).collect())
    };
    let value = dot(&center(left)?, &center(right)?);
    if !value.is_finite() {
        return Err(Failure::Instability);
    }
    Ok(value.clamp(-1., 1.))
}
pub fn descriptive_moments(values: &[f64]) -> Result<(f64, f64), Failure> {
    if values.len() < 2 || values.iter().any(|value| !value.is_finite()) {
        return Err(Failure::Shape);
    }
    let average = mean(values)?;
    let divisor = ((values.len() - 1) as f64).sqrt();
    let deviation = norm(values.iter().map(|value| (value - average) / divisor));
    if !deviation.is_finite() {
        return Err(Failure::Instability);
    }
    Ok((average, deviation))
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Shape,
    ConstantY,
    Singular,
    Instability,
}
impl Failure {
    pub fn code(self) -> &'static str {
        match self {
            Self::Shape => "invalid_matrix",
            Self::ConstantY => "constant_y",
            Self::Singular => "singular",
            Self::Instability => "instability",
        }
    }
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self { Self::Shape => "Dimensões ou valores inválidos da matriz.", Self::ConstantY => "A variável dependente não apresenta variação na amostra.", Self::Singular => "Matriz singular: regressoras sem posto independente.", Self::Instability => "Instabilidade: condicionamento ou operação excede a resolução numérica nas unidades declaradas." })
    }
}
/// Compensated sum; callers check the physical scale before publishing.
pub fn sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let (mut total, mut correction) = (0., 0.);
    for value in values {
        let next = total + value;
        correction += if total.abs() >= value.abs() {
            (total - next) + value
        } else {
            (value - next) + total
        };
        total = next;
    }
    total + correction
}
pub fn mean(values: &[f64]) -> Result<f64, Failure> {
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        return Err(Failure::Shape);
    }
    let anchor = values[0];
    let count = values.len() as f64;
    let differences: Vec<_> = values.iter().map(|value| (value - anchor) / count).collect();
    if differences.iter().any(|value| !value.is_finite()) {
        return Err(Failure::Instability);
    }
    let average = anchor + sum(differences);
    if !average.is_finite() {
        return Err(Failure::Instability);
    }
    Ok(average)
}
fn norm(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(0., f64::hypot)
}
fn products(values: impl Iterator<Item = (f64, f64)>) -> f64 {
    sum(values.flat_map(|(a, b)| {
        let product = a * b;
        [product, a.mul_add(b, -product)]
    }))
}
fn dot(left: &[f64], right: &[f64]) -> f64 {
    products(left.iter().copied().zip(right.iter().copied()))
}
fn physical_square(normalized: f64, scale: f64) -> Result<f64, Failure> {
    let length = normalized.sqrt() * scale;
    let squared = length * length;
    if !squared.is_finite() || (normalized > 0. && squared == 0.) {
        return Err(Failure::Instability);
    }
    Ok(squared)
}
/// Preserve calculated magnitude where decimal rounding would erase or overflow it.
pub fn publish(value: f64, digits: i32) -> f64 {
    let factor = 10f64.powi(digits);
    if value != 0. && (value.abs() < 1. / factor || value.abs() >= 1e300) {
        value
    } else {
        let rounded = (value * factor).round() / factor;
        if rounded == 0. { 0. } else { rounded }
    }
}
pub struct Fit {
    pub coefficients: Vec<f64>,
    pub inverse: Vec<Vec<f64>>,
    pub normalized_inverse: Vec<Vec<f64>>,
    pub normalized_columns: Vec<Vec<f64>>,
    pub restoration: Vec<Vec<f64>>,
    pub fitted: Vec<f64>,
    pub residuals: Vec<f64>,
    pub leverage: Vec<f64>,
    pub sse: f64,
    pub tss: f64,
    pub reciprocal_condition: f64,
    pub has_residual_variance: bool,
    normalized_precision: Vec<Vec<f64>>,
    predictor: Predictor,
}
/// Scalar prediction state; no rows, residuals, leverage or covariance retained.
#[derive(Clone)]
pub struct Predictor {
    means: Vec<f64>,
    scales: Vec<f64>,
    normalized_beta: Vec<f64>,
    y_mean: f64,
    y_scale: f64,
    coefficients: Vec<f64>,
}
impl Predictor {
    fn normalized_point(&self, transformed: &[f64]) -> Result<Vec<f64>, Failure> {
        if transformed.len() != self.means.len() {
            return Err(Failure::Shape);
        }
        let mut point = vec![1.];
        point.extend(
            transformed
                .iter()
                .zip(&self.means)
                .zip(&self.scales)
                .map(|((value, mean), scale)| (value - mean) / scale),
        );
        if point.iter().any(|value| !value.is_finite()) {
            return Err(Failure::Instability);
        }
        Ok(point)
    }
    fn estimate_normalized(&self, point: &[f64]) -> Result<f64, Failure> {
        let value = self.y_mean + self.y_scale * dot(point, &self.normalized_beta);
        if !value.is_finite() {
            return Err(Failure::Instability);
        }
        Ok(value)
    }
    pub fn estimate(&self, transformed: &[f64]) -> Result<f64, Failure> {
        self.estimate_normalized(&self.normalized_point(transformed)?)
    }
    pub fn coefficients(&self) -> &[f64] {
        &self.coefficients
    }
}
impl Fit {
    pub fn predictor(&self) -> &Predictor {
        &self.predictor
    }
    pub fn estimate(&self, transformed: &[f64]) -> Result<f64, Failure> {
        self.predictor.estimate(transformed)
    }
    pub fn project(&self, transformed: &[f64]) -> Result<(f64, f64), Failure> {
        let point = self.predictor.normalized_point(transformed)?;
        let estimate = self.predictor.estimate_normalized(&point)?;
        let variance = sum((0..point.len()).map(|column| {
            products(
                point
                    .iter()
                    .enumerate()
                    .map(|(row, x)| (*x, self.normalized_precision[row][column])),
            )
            .powi(2)
        }));
        if !estimate.is_finite() || !variance.is_finite() || variance < 0. {
            return Err(Failure::Instability);
        }
        Ok((estimate, variance))
    }
}
pub fn restore_covariance(
    matrix: &[Vec<f64>],
    transform: &[Vec<f64>],
) -> Result<Vec<Vec<f64>>, Failure> {
    let p = transform.len();
    let mut intermediate = vec![vec![0.; p]; p];
    let mut restored = intermediate.clone();
    for i in 0..p {
        for j in 0..p {
            intermediate[i][j] = sum((0..p).map(|k| transform[i][k] * matrix[k][j]));
        }
    }
    for i in 0..p {
        for j in 0..p {
            restored[i][j] = sum((0..p).map(|k| intermediate[i][k] * transform[j][k]));
        }
    }
    if restored.iter().flatten().any(|value| !value.is_finite())
        || (0..p).any(|i| restored[i][i] <= 0.)
    {
        return Err(Failure::Instability);
    }
    Ok(restored)
}
#[allow(clippy::needless_range_loop)]
pub fn fit(columns: &[Vec<f64>], dependent: &[f64]) -> Result<Fit, Failure> {
    let n = dependent.len();
    let p = columns.len() + 1;
    if columns.is_empty()
        || n <= p
        || columns.iter().any(|column| column.len() != n)
        || dependent.iter().chain(columns.iter().flatten()).any(|value| !value.is_finite())
    {
        return Err(Failure::Shape);
    }
    let y_mean = mean(dependent)?;
    let centered_y: Vec<_> = dependent.iter().map(|value| value - y_mean).collect();
    let y_scale = centered_y.iter().copied().map(f64::abs).fold(0., f64::max);
    if y_scale == 0. {
        return Err(Failure::ConstantY);
    }
    if !y_scale.is_finite() {
        return Err(Failure::Instability);
    }
    let normalized_y: Vec<_> = centered_y.iter().map(|value| value / y_scale).collect();
    let tss_scaled = sum(normalized_y.iter().map(|value| value * value));
    let tss = physical_square(tss_scaled, y_scale)?;
    let mut means = Vec::new();
    let mut scales = Vec::new();
    let mut normalized_columns = vec![vec![1.; n]];
    for column in columns {
        let average = mean(column)?;
        let centered: Vec<_> = column.iter().map(|value| value - average).collect();
        let scale = centered.iter().copied().map(f64::abs).fold(0., f64::max);
        if scale == 0. {
            return Err(Failure::Singular);
        }
        if !scale.is_finite() {
            return Err(Failure::Instability);
        }
        let normalized: Vec<_> = centered.iter().map(|value| value / scale).collect();
        physical_square(sum(normalized.iter().map(|value| value * value)), scale)?;
        means.push(average);
        scales.push(scale);
        normalized_columns.push(normalized);
    }
    let mut matrix = normalized_columns.clone();
    let mut rhs = normalized_y;
    let mut permutation: Vec<_> = (0..p).collect();
    let mut reflectors = Vec::new();
    let initial_norm = matrix.iter().map(|column| norm(column.iter().copied())).fold(0., f64::max);
    let rank_tolerance = f64::EPSILON * n.max(p) as f64 * initial_norm;
    for k in 0..p {
        let mut pivot = k;
        let mut largest = norm(matrix[k][k..].iter().copied());
        for j in k + 1..p {
            let length = norm(matrix[j][k..].iter().copied());
            if length > largest {
                largest = length;
                pivot = j;
            }
        }
        if !largest.is_finite() {
            return Err(Failure::Instability);
        }
        if largest <= rank_tolerance {
            return Err(Failure::Singular);
        }
        matrix.swap(k, pivot);
        permutation.swap(k, pivot);
        let alpha = if matrix[k][k] >= 0. { -largest } else { largest };
        let mut reflector = matrix[k][k..].to_vec();
        reflector[0] -= alpha;
        let length = norm(reflector.iter().copied());
        for value in &mut reflector {
            *value /= length;
        }
        for j in k..p {
            let projection = 2. * sum(reflector.iter().zip(&matrix[j][k..]).map(|(v, x)| v * x));
            for (offset, value) in reflector.iter().enumerate() {
                matrix[j][k + offset] -= projection * value;
            }
        }
        let projection = 2. * sum(reflector.iter().zip(&rhs[k..]).map(|(v, y)| v * y));
        for (offset, value) in reflector.iter().enumerate() {
            rhs[k + offset] -= projection * value;
        }
        matrix[k][k] = alpha;
        for value in &mut matrix[k][k + 1..] {
            *value = 0.;
        }
        reflectors.push((k, reflector));
    }
    let solve = |right: &[f64]| {
        let mut solution = vec![0.; p];
        for i in (0..p).rev() {
            solution[i] =
                (right[i] - sum((i + 1..p).map(|j| matrix[j][i] * solution[j]))) / matrix[i][i];
        }
        solution
    };
    let permuted_beta = solve(&rhs[..p]);
    let mut normalized_beta = vec![0.; p];
    for i in 0..p {
        normalized_beta[permutation[i]] = permuted_beta[i];
    }
    let mut triangular_inverse = vec![vec![0.; p]; p];
    for j in 0..p {
        let mut unit = vec![0.; p];
        unit[j] = 1.;
        let solution = solve(&unit);
        for i in 0..p {
            triangular_inverse[i][j] = solution[i];
        }
    }
    let matrix_norm = (0..p).map(|i| sum((i..p).map(|j| matrix[j][i].abs()))).fold(0., f64::max);
    let inverse_norm = triangular_inverse
        .iter()
        .map(|row| sum(row.iter().map(|value| value.abs())))
        .fold(0., f64::max);
    let reciprocal_condition = 1. / (matrix_norm * inverse_norm);
    if !reciprocal_condition.is_finite()
        || reciprocal_condition < 1e-10
        || normalized_beta.iter().any(|value| !value.is_finite())
    {
        return Err(Failure::Instability);
    }
    let mut normalized_inverse = vec![vec![0.; p]; p];
    let mut normalized_precision = vec![vec![0.; p]; p];
    for i in 0..p {
        for j in 0..p {
            normalized_precision[permutation[i]][j] = triangular_inverse[i][j];
        }
        for j in 0..p {
            normalized_inverse[permutation[i]][permutation[j]] =
                sum((0..p).map(|k| triangular_inverse[i][k] * triangular_inverse[j][k]));
        }
    }
    // Refine against the original normalized matrix, using accurate products in
    // A' residual; QR supplies the preconditioner, without forming A' A.
    let original_rhs: Vec<_> = centered_y.iter().map(|value| value / y_scale).collect();
    for _ in 0..4 {
        let residual: Vec<_> = (0..n)
            .map(|row| {
                let predicted =
                    products((0..p).map(|j| (normalized_columns[j][row], normalized_beta[j])));
                original_rhs[row] - predicted
            })
            .collect();
        let gradient: Vec<_> =
            normalized_columns.iter().map(|column| dot(column, &residual)).collect();
        let mut transformed_gradient = vec![0.; p];
        for i in 0..p {
            transformed_gradient[i] = (gradient[permutation[i]]
                - sum((0..i).map(|j| matrix[i][j] * transformed_gradient[j])))
                / matrix[i][i];
        }
        let correction = solve(&transformed_gradient);
        if correction.iter().any(|value| !value.is_finite()) {
            return Err(Failure::Instability);
        }
        for i in 0..p {
            normalized_beta[permutation[i]] += correction[i];
        }
    }
    let mut restoration = vec![vec![0.; p]; p];
    restoration[0][0] = 1.;
    let mut coefficients = vec![0.; p];
    for j in 1..p {
        restoration[j][j] = 1. / scales[j - 1];
        restoration[0][j] = -means[j - 1] / scales[j - 1];
        coefficients[j] = y_scale * normalized_beta[j] / scales[j - 1];
    }
    coefficients[0] =
        y_mean + y_scale * normalized_beta[0] - sum((1..p).map(|j| coefficients[j] * means[j - 1]));
    if coefficients.iter().any(|value| !value.is_finite()) {
        return Err(Failure::Instability);
    }
    let inverse = restore_covariance(&normalized_inverse, &restoration)?;
    let fitted: Vec<_> = (0..n)
        .map(|row| {
            y_mean
                + y_scale
                    * products((0..p).map(|j| (normalized_columns[j][row], normalized_beta[j])))
        })
        .collect();
    let residuals: Vec<_> =
        dependent.iter().zip(&fitted).map(|(observed, estimated)| observed - estimated).collect();
    if fitted.iter().chain(&residuals).any(|value| !value.is_finite()) {
        return Err(Failure::Instability);
    }
    let sse_scaled = sum(residuals.iter().map(|value| (value / y_scale).powi(2)));
    let sse = physical_square(sse_scaled, y_scale)?;
    let has_residual_variance = sse_scaled > 1e-20 * tss_scaled;
    if has_residual_variance && sse / (n - p) as f64 == 0. {
        return Err(Failure::Instability);
    }
    let mut leverage = vec![0.; n];
    for column in 0..p {
        let mut q = vec![0.; n];
        q[column] = 1.;
        for (offset, reflector) in reflectors.iter().rev() {
            let projection = 2. * sum(reflector.iter().zip(&q[*offset..]).map(|(v, x)| v * x));
            for (i, value) in reflector.iter().enumerate() {
                q[offset + i] -= projection * value;
            }
        }
        for row in 0..n {
            leverage[row] += q[row] * q[row];
        }
    }
    if leverage.iter().any(|value| !value.is_finite()) {
        return Err(Failure::Instability);
    }
    let predictor = Predictor {
        means,
        scales,
        normalized_beta,
        y_mean,
        y_scale,
        coefficients: coefficients.clone(),
    };
    Ok(Fit {
        coefficients,
        inverse,
        normalized_inverse,
        normalized_columns,
        restoration,
        fitted,
        residuals,
        leverage,
        sse,
        tss,
        reciprocal_condition,
        has_residual_variance,
        normalized_precision,
        predictor,
    })
}
