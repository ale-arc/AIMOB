//! Numerics of the new IC80 candidate only; historical kernels remain unchanged.
#[derive(Default)]
pub(super) struct Statistics {
    pub mean: Option<f64>,
    pub variance: Option<f64>,
    pub deviation: Option<f64>,
}
fn sum(values: impl Iterator<Item = f64>) -> f64 {
    let (mut total, mut correction) = (0.0, 0.0);
    for value in values {
        let adjusted = value - correction;
        let next = total + adjusted;
        correction = (next - total) - adjusted;
        total = next;
    }
    total
}
pub(super) fn statistics(values: &[f64]) -> Statistics {
    if values.is_empty() || values.iter().any(|value| !value.is_finite() || *value <= 0.0) {
        return Statistics::default();
    }
    let scale = values.iter().copied().fold(0.0, f64::max);
    let normalized_mean = sum(values.iter().map(|value| value / scale)) / values.len() as f64;
    let mean = normalized_mean * scale;
    let mut result = Statistics {
        mean: (mean.is_finite() && mean > 0.0).then_some(mean),
        ..Statistics::default()
    };
    if values.len() < 2 {
        return result;
    }
    if values.iter().all(|value| *value == values[0]) {
        result.mean = Some(values[0]);
        result.variance = Some(0.0);
        result.deviation = Some(0.0);
        return result;
    }
    let normalized_variance =
        sum(values.iter().map(|value| (value / scale - normalized_mean).powi(2)))
            / (values.len() - 1) as f64;
    let deviation = normalized_variance.sqrt() * scale;
    if normalized_variance > 0.0 && deviation.is_finite() && deviation > 0.0 {
        result.deviation = Some(deviation);
        let variance = deviation * deviation;
        result.variance = (variance.is_finite() && variance > 0.0).then_some(variance);
    }
    result
}
fn cdf(t: f64, df: usize) -> Option<f64> {
    if !(2..=19999).contains(&df) || !t.is_finite() || !(0.0..=4.0).contains(&t) {
        return None;
    }
    let ratio = t / (df as f64).sqrt();
    let square_radius = 1.0 + ratio * ratio;
    let radius = square_radius.sqrt();
    let sine = ratio / radius;
    let cosine = 1.0 / radius;
    let cosine_square = 1.0 / square_radius;
    let (mut normalized, mut complete, mut power, first) = if df % 2 == 1 {
        let complete = std::f64::consts::FRAC_PI_2;
        (libm::atan(ratio) / complete, complete, cosine, 2)
    } else {
        (sine, 1.0, cosine_square, 3)
    };
    let mut correction = 0.0;
    for degree in (first..df).step_by(2) {
        let degree = degree as f64;
        complete *= (degree - 1.0) / degree;
        if complete <= 0.0 || !complete.is_finite() {
            return None;
        }
        let term = sine * power / (degree * complete);
        let adjusted = term - correction;
        let next = normalized + adjusted;
        correction = (next - normalized) - adjusted;
        normalized = next;
        power *= cosine_square;
    }
    let value = 0.5 + 0.5 * normalized;
    (value.is_finite() && (0.5..=1.0).contains(&value)).then_some(value)
}
pub(super) fn quantile(n: usize) -> Option<f64> {
    if !(3..=20000).contains(&n) {
        return None;
    }
    let df = n - 1;
    let (mut lower, mut upper) = (0.0, 4.0);
    if cdf(lower, df)? >= 0.90 || cdf(upper, df)? <= 0.90 {
        return None;
    }
    for _ in 0..80 {
        let middle = (lower + upper) * 0.5;
        if middle == lower || middle == upper {
            break;
        }
        if cdf(middle, df)? < 0.90 {
            lower = middle;
        } else {
            upper = middle;
        }
    }
    if cdf(lower, df)? > 0.90 || cdf(upper, df)? < 0.90 {
        return None;
    }
    Some((lower + upper) * 0.5)
}
