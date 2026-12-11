//! Mathematical and statistical distribution routines for factor treatment.
//!
//! Provides high-precision standard normal quantiles (Peter J. Acklam's algorithm
//! with Halley refinement) and Student's t distribution quantiles via robust
//! Newton-Raphson inversion of the regularized incomplete beta function.

use crate::linear::math::{betainc, ln_gamma, standard_normal_cdf};

/// Standard normal distribution quantile function (inverse CDF / probit) $\Phi^{-1}(p)$.
///
/// Implements Peter J. Acklam's rational approximation algorithm followed by
/// one step of Halley's refinement for full 64-bit IEEE floating point precision.
pub fn normal_ppf(p: f64) -> f64 {
    if p <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if p >= 1.0 {
        return f64::INFINITY;
    }
    if p == 0.5 {
        return 0.0;
    }

    const A1: f64 = -3.969_683_028_665_376e1;
    const A2: f64 = 2.209_460_984_245_205e2;
    const A3: f64 = -2.759_285_104_469_687e2;
    const A4: f64 = 1.383_577_518_672_69e2;
    const A5: f64 = -3.066_479_806_614_716e1;
    const A6: f64 = 2.506_628_277_459_239;

    const B1: f64 = -5.447_609_879_822_406e1;
    const B2: f64 = 1.615_858_368_580_409e2;
    const B3: f64 = -1.556_989_798_598_866e2;
    const B4: f64 = 6.680_131_188_771_972e1;
    const B5: f64 = -1.328_068_155_288_572e1;

    const C1: f64 = -7.784_894_002_430_293e-3;
    const C2: f64 = -3.223_964_580_411_365e-1;
    const C3: f64 = -2.400_758_277_161_838;
    const C4: f64 = -2.549_732_539_343_734;
    const C5: f64 = 4.374_664_141_464_968;
    const C6: f64 = 2.938_163_982_698_783;

    const D1: f64 = 7.784_695_709_041_462e-3;
    const D2: f64 = 3.224_671_290_700_398e-1;
    const D3: f64 = 2.445_134_137_142_996;
    const D4: f64 = 3.754_408_661_907_416;

    const P_LOW: f64 = 0.02425;
    const P_HIGH: f64 = 1.0 - P_LOW;

    let mut x = if p < P_LOW {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C1 * q + C2) * q + C3) * q + C4) * q + C5) * q + C6)
            / ((((D1 * q + D2) * q + D3) * q + D4) * q + 1.0)
    } else if p <= P_HIGH {
        let q = p - 0.5;
        let r = q * q;
        (((((A1 * r + A2) * r + A3) * r + A4) * r + A5) * r + A6) * q
            / (((((B1 * r + B2) * r + B3) * r + B4) * r + B5) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C1 * q + C2) * q + C3) * q + C4) * q + C5) * q + C6)
            / ((((D1 * q + D2) * q + D3) * q + D4) * q + 1.0)
    };

    // Halley refinement step
    let e = standard_normal_cdf(x) - p;
    let u = e * (2.0 * std::f64::consts::PI).sqrt() * (0.5 * x * x).exp();
    x -= u / (1.0 + 0.5 * x * u);
    x
}

/// Computes Student's t cumulative distribution function $F(t; \nu)$.
pub fn student_t_cdf(t: f64, df: f64) -> f64 {
    if df <= 0.0 || t.is_nan() {
        return f64::NAN;
    }
    if t == 0.0 {
        return 0.5;
    }
    let x = df / (df + t * t);
    let ibeta = betainc(0.5 * df, 0.5, x);
    if t > 0.0 { 1.0 - 0.5 * ibeta } else { 0.5 * ibeta }
}

/// Computes Student's t probability density function $f(t; \nu)$.
pub fn student_t_pdf(t: f64, df: f64) -> f64 {
    if df <= 0.0 || t.is_nan() {
        return f64::NAN;
    }
    let log_num = ln_gamma(0.5 * (df + 1.0));
    let log_den = ln_gamma(0.5 * df) + 0.5 * (std::f64::consts::PI * df).ln();
    let log_term = -0.5 * (df + 1.0) * (1.0 + (t * t) / df).ln();
    (log_num - log_den + log_term).exp()
}

/// Student's t distribution quantile function $t(p; \nu)$.
///
/// Uses Cornish-Fisher expansion as initial guess followed by Newton-Raphson iterations.
pub fn student_t_ppf(p: f64, df: f64) -> f64 {
    if df <= 0.0 || !(0.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    if p == 0.0 {
        return f64::NEG_INFINITY;
    }
    if p == 1.0 {
        return f64::INFINITY;
    }
    if (p - 0.5).abs() < 1e-15 {
        return 0.0;
    }
    if p < 0.5 {
        return -student_t_ppf(1.0 - p, df);
    }

    // Initial estimate via Cornish-Fisher expansion from normal quantile
    let z = normal_ppf(p);
    let z2 = z * z;
    let z3 = z2 * z;
    let z5 = z3 * z2;
    let term1 = (z3 + z) / (4.0 * df);
    let term2 = (5.0 * z5 + 16.0 * z3 + 3.0 * z) / (96.0 * df * df);
    let mut t = z + term1 + term2;

    // Newton-Raphson refinement
    for _ in 0..12 {
        let diff = student_t_cdf(t, df) - p;
        if diff.abs() < 1e-14 {
            break;
        }
        let pdf = student_t_pdf(t, df);
        if pdf <= 0.0 || !pdf.is_finite() {
            break;
        }
        let step = diff / pdf;
        t -= step;
        if step.abs() < 1e-14 {
            break;
        }
    }
    t
}

/// Computes sample mean and unbiased sample standard deviation (N-1 degrees of freedom).
pub fn mean_and_deviation(values: &[f64]) -> Option<(f64, f64)> {
    let n = values.len();
    if n < 2 {
        return None;
    }
    let mean = values.iter().sum::<f64>() / (n as f64);
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / ((n - 1) as f64);
    Some((mean, variance.sqrt()))
}

/// Calculates the half-width margin of the Student's t confidence interval of the mean:
/// $t_{\alpha/2, n-1} \times \frac{s}{\sqrt{n}}$.
pub fn interval_margin(standard_deviation: f64, count: usize, confidence_level: f64) -> f64 {
    if count < 2 {
        return 0.0;
    }
    let df = (count - 1) as f64;
    let p = (1.0 + confidence_level) / 2.0;
    let t_quantile = student_t_ppf(p, df);
    t_quantile * standard_deviation / (count as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normal_ppf() {
        println!("val = {}", normal_ppf(0.841_344_746_068_542_9));
        assert!((normal_ppf(0.5) - 0.0).abs() < 1e-14);
        assert!((normal_ppf(0.841_344_746_068_542_9) - 1.0).abs() < 1e-6);
        assert!((normal_ppf(0.977_249_868_051_820_8) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn test_student_t_ppf_matches_scipy_golden() {
        // N = 3 -> df = 2, confidence 0.80 -> p = 0.90
        let t = student_t_ppf(0.90, 2.0);
        assert!((t - 1.885_618_083_164_127).abs() < 1e-11);
    }
}
