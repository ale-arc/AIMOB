//! Numerics of the sealed Chauvenet candidate; historical kernels stay unchanged.
use std::f64::consts::{PI, SQRT_2};

pub(super) fn survival(z: f64) -> Option<f64> {
    if !z.is_finite() || z < 0.0 {
        return None;
    }
    let value = 0.5 * libm::erfc(z / SQRT_2);
    value.is_normal().then_some(value)
}

pub(super) fn critical_z(n: usize) -> Option<f64> {
    if !(3..=20000).contains(&n) {
        return None;
    }
    let p = 0.25 / n as f64;
    // Acklam's lower-tail seed avoids the cancellation in 1 - p.
    let mut z = if p < 0.02425 {
        let q = (-2.0 * p.ln()).sqrt();
        -(((((-7.784_894_002_430_293e-3 * q - 3.223_964_580_411_365e-1) * q
            - 2.400_758_277_161_838)
            * q
            - 2.549_732_539_343_734)
            * q
            + 4.374_664_141_464_968)
            * q
            + 2.938_163_982_698_783)
            / ((((7.784_695_709_041_462e-3 * q + 3.224_671_290_700_398e-1) * q
                + 2.445_134_137_142_996)
                * q
                + 3.754_408_661_907_416)
                * q
                + 1.0)
    } else {
        let q = p - 0.5;
        let r = q * q;
        -(((((-3.969_683_028_665_376e1 * r + 2.209_460_984_245_205e2) * r
            - 2.759_285_104_469_687e2)
            * r
            + 1.383_577_518_672_69e2)
            * r
            - 3.066_479_806_614_716e1)
            * r
            + 2.506_628_277_459_239)
            * q
            / (((((-5.447_609_879_822_406e1 * r + 1.615_858_368_580_409e2) * r
                - 1.556_989_798_598_866e2)
                * r
                + 6.680_131_188_771_972e1)
                * r
                - 1.328_068_155_288_572e1)
                * r
                + 1.0)
    };
    for _ in 0..4 {
        let density = (-0.5 * z * z).exp() / (2.0 * PI).sqrt();
        let u = -(survival(z)? - p) / density;
        let next = z - u / (1.0 + 0.5 * z * u);
        if next == z {
            break;
        }
        z = next;
    }
    z.is_finite().then_some(z)
}

#[derive(Default)]
pub(super) struct Statistics {
    pub mean: Option<f64>,
    pub variance: Option<f64>,
    pub deviation: Option<f64>,
}
fn sum(values: impl Iterator<Item = f64>) -> f64 {
    let (mut sum, mut correction) = (0.0, 0.0);
    for value in values {
        let adjusted = value - correction;
        let next = sum + adjusted;
        correction = (next - sum) - adjusted;
        sum = next;
    }
    sum
}
pub(super) fn statistics(values: &[f64]) -> Statistics {
    if values.is_empty() || values.iter().any(|v| !v.is_finite() || *v <= 0.0) {
        return Statistics::default();
    }
    let scale = values.iter().copied().fold(0.0, f64::max);
    let normalized_mean = sum(values.iter().map(|v| v / scale)) / values.len() as f64;
    let mean = normalized_mean * scale;
    let mut result = Statistics { mean: mean.is_finite().then_some(mean), ..Statistics::default() };
    if values.len() < 2 {
        return result;
    }
    if values.iter().all(|v| *v == values[0]) {
        result.mean = Some(values[0]);
        result.variance = Some(0.0);
        result.deviation = Some(0.0);
        return result;
    }
    let normalized_variance = sum(values.iter().map(|v| (v / scale - normalized_mean).powi(2)))
        / (values.len() - 1) as f64;
    let deviation = normalized_variance.sqrt() * scale;
    let variance = deviation * deviation;
    if normalized_variance > 0.0
        && deviation.is_finite()
        && deviation > 0.0
        && variance.is_finite()
        && variance > 0.0
    {
        result.deviation = Some(deviation);
        result.variance = Some(variance);
    }
    result
}
