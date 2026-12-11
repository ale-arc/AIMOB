//! Pure mathematical, linear algebra, and statistical distribution routines.
//!
//! Provides deterministic matrix inversion, linear equation solving, and exact
//! p-value calculations for Student's t, Fisher's F, and Chi-Square distributions
//! without depending on unpinned native C/Fortran libraries.

use std::f64::consts::PI;

/// Rounds to 8 decimals. JSONB removes the sign of zero: seal results with the persisted form.
pub(crate) fn clean_8(v: f64) -> f64 {
    let rounded = (v * 1e8).round() / 1e8;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// D'Agostino skew transformation and Anscombe-Glynn kurtosis transformation.
/// Formulas match scipy.stats.skewtest/kurtosistest; caller requires n >= 8.
pub fn dagostino_pearson(n: f64, skew: f64, kurtosis: f64) -> f64 {
    let y = skew * ((n + 1.0) * (n + 3.0) / (6.0 * (n - 2.0))).sqrt();
    let beta2 = 3.0 * (n * n + 27.0 * n - 70.0) * (n + 1.0) * (n + 3.0)
        / ((n - 2.0) * (n + 5.0) * (n + 7.0) * (n + 9.0));
    let w2 = -1.0 + (2.0 * (beta2 - 1.0)).sqrt();
    let delta = 1.0 / (0.5 * w2.ln()).sqrt();
    let alpha = (2.0 / (w2 - 1.0)).sqrt();
    let z_skew = delta * (y / alpha).asinh();
    let expectation = 3.0 * (n - 1.0) / (n + 1.0);
    let variance = 24.0 * n * (n - 2.0) * (n - 3.0) / ((n + 1.0).powi(2) * (n + 3.0) * (n + 5.0));
    let x = (kurtosis - expectation) / variance.sqrt();
    let root_beta = 6.0 * (n * n - 5.0 * n + 2.0) / ((n + 7.0) * (n + 9.0))
        * (6.0 * (n + 3.0) * (n + 5.0) / (n * (n - 2.0) * (n - 3.0))).sqrt();
    let a = 6.0 + 8.0 / root_beta * (2.0 / root_beta + (1.0 + 4.0 / root_beta.powi(2)).sqrt());
    let denominator = 1.0 + x * (2.0 / (a - 4.0)).sqrt();
    let z_kurt = (1.0
        - 2.0 / (9.0 * a)
        - denominator.signum() * ((1.0 - 2.0 / a) / denominator.abs()).cbrt())
        / (2.0 / (9.0 * a)).sqrt();
    z_skew * z_skew + z_kurt * z_kurt
}

/// Computes the log-gamma function ln(Gamma(x)) using Lanczos approximation (g=7, N=9).
#[allow(clippy::excessive_precision)]
pub fn ln_gamma(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NAN;
    }
    const P: [f64; 9] = [
        0.99999999999980993,
        676.5203681218851,
        -1259.1392167224028,
        771.32342877765313,
        -176.61502916214059,
        12.507343278686905,
        -0.13857109526572012,
        9.9843695780195716e-6,
        1.5056327351493116e-7,
    ];
    let z = x - 1.0;
    let mut a = P[0];
    let t = z + 7.5;
    for (i, &p) in P.iter().enumerate().skip(1) {
        a += p / (z + i as f64);
    }
    0.5 * (2.0 * PI).ln() + (z + 0.5) * t.ln() - t + a.ln()
}

/// Regularized incomplete beta function I_x(a, b) = B(x; a, b) / B(a, b).
/// Uses continued fractions (modified Lentz's method) and symmetry.
pub fn betainc(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }

    // Symmetry transform if needed
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - betainc(b, a, 1.0 - x);
    }

    let factor =
        (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp() / a;

    // Continued fraction evaluation
    let max_iter = 200;
    let eps = 1e-15;
    let mut c = 1.0;
    let mut d = 1.0 - (a + b) * x / (a + 1.0);
    if d.abs() < eps {
        d = eps;
    }
    d = 1.0 / d;
    let mut f = d;

    for m in 1..=max_iter {
        let m_f = m as f64;
        // Even step 2m
        let numerator_even = m_f * (b - m_f) * x / ((a + 2.0 * m_f - 1.0) * (a + 2.0 * m_f));
        d = 1.0 + numerator_even * d;
        if d.abs() < eps {
            d = eps;
        }
        c = 1.0 + numerator_even / c;
        if c.abs() < eps {
            c = eps;
        }
        d = 1.0 / d;
        f *= c * d;

        // Odd step 2m + 1
        let numerator_odd =
            -((a + m_f) * (a + b + m_f) * x) / ((a + 2.0 * m_f) * (a + 2.0 * m_f + 1.0));
        d = 1.0 + numerator_odd * d;
        if d.abs() < eps {
            d = eps;
        }
        c = 1.0 + numerator_odd / c;
        if c.abs() < eps {
            c = eps;
        }
        d = 1.0 / d;
        let delta = c * d;
        f *= delta;

        if (delta - 1.0).abs() < eps {
            break;
        }
    }

    (factor * f).clamp(0.0, 1.0)
}

/// Regularized upper incomplete gamma function Q(a, x) = Gamma(a, x) / Gamma(a).
/// Survival function for Chi-Square distribution: chi2_sf(s, df) = Q(df/2, s/2).
pub fn gammainc_upper(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if a <= 0.0 {
        return 0.0;
    }

    // For x < a + 1, use series expansion for lower gamma then 1 - P
    if x < a + 1.0 {
        let mut ap = a;
        let mut sum = 1.0 / a;
        let mut del = sum;
        for _ in 1..=200 {
            ap += 1.0;
            del *= x / ap;
            sum += del;
            if del.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        let lower = sum * (-x + a * x.ln() - ln_gamma(a)).exp();
        return (1.0 - lower).clamp(0.0, 1.0);
    }

    // Continued fraction for upper gamma
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / 1e-30;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..=200 {
        let i_f = i as f64;
        let an = -i_f * (i_f - a);
        b += 2.0;
        d = an * d + b;
        if d.abs() < 1e-30 {
            d = 1e-30;
        }
        c = b + an / c;
        if c.abs() < 1e-30 {
            c = 1e-30;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1e-15 {
            break;
        }
    }
    ((-x + a * x.ln() - ln_gamma(a)).exp() * h).clamp(0.0, 1.0)
}

/// Two-tailed p-value for Student's t distribution with df degrees of freedom.
pub fn student_t_pvalue(t: f64, df: f64) -> f64 {
    if df <= 0.0 || !t.is_finite() {
        return f64::NAN;
    }
    let t_sq = t * t;
    betainc(0.5 * df, 0.5, df / (df + t_sq))
}

/// p-value for Fisher's F-distribution F(df1, df2).
pub fn f_test_pvalue(f: f64, df1: f64, df2: f64) -> f64 {
    if df1 <= 0.0 || df2 <= 0.0 || !f.is_finite() || f < 0.0 {
        return f64::NAN;
    }
    betainc(0.5 * df2, 0.5 * df1, df2 / (df2 + df1 * f))
}

/// Survival function (p-value) for Chi-Square distribution with df degrees of freedom.
pub fn chi2_pvalue(stat: f64, df: f64) -> f64 {
    if df <= 0.0 || !stat.is_finite() || stat < 0.0 {
        return f64::NAN;
    }
    gammainc_upper(0.5 * df, 0.5 * stat)
}

/// Coefficients of t^1..t^9 in the exponent of the erfc approximation used by [`erf`], from the
/// outermost to the innermost term. The t^0 term (-1.26551223) stays in `erf` itself, so the sum
/// keeps the original evaluation order.
const ERFC_EXPONENT_TAIL: [f64; 9] = [
    1.00002368,
    0.37409196,
    0.09678418,
    -0.18628806,
    0.27886807,
    -1.13520398,
    1.48851587,
    -0.82215223,
    0.17087277,
];

/// Error function erf(x).
pub fn erf(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    // Chebyshev approximation of erfc (Numerical Recipes `erfcc`), maximum error 1.2e-7. The
    // polynomial is evaluated with Horner's scheme as a fold, innermost coefficient first: written
    // as nine nested parentheses it was bit-identical but made rustfmt take ~10 s on this file.
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    let tail = ERFC_EXPONENT_TAIL.iter().rev().fold(0.0, |acc, &c| c + t * acc);
    let ans = t * (-z * z - 1.26551223 + t * tail).exp();
    if x >= 0.0 { 1.0 - ans } else { ans - 1.0 }
}

/// Standard normal cumulative distribution function Phi(z).
pub fn standard_normal_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf(z / std::f64::consts::SQRT_2))
}

/// Solves linear system A x = b and inverts A (n x n) using Gauss-Jordan elimination with partial pivoting.
/// Returns (solution x, inverse A^{-1}). If singular, returns None.
#[allow(clippy::needless_range_loop)]
pub fn solve_and_invert(a: &[Vec<f64>], b: &[f64]) -> Option<(Vec<f64>, Vec<Vec<f64>>)> {
    let n = a.len();
    if n == 0 || a[0].len() != n || b.len() != n {
        return None;
    }

    // Augmented matrix [A | I | b]
    let mut aug = vec![vec![0.0; 2 * n + 1]; n];
    for i in 0..n {
        for j in 0..n {
            aug[i][j] = a[i][j];
        }
        aug[i][n + i] = 1.0;
        aug[i][2 * n] = b[i];
    }

    for col in 0..n {
        // Pivot selection
        let mut max_row = col;
        let mut max_val = aug[col][col].abs();
        for row in (col + 1)..n {
            let val = aug[row][col].abs();
            if val > max_val {
                max_val = val;
                max_row = row;
            }
        }

        if max_val < 1e-14 {
            return None; // Singular matrix
        }

        if max_row != col {
            aug.swap(col, max_row);
        }

        let pivot = aug[col][col];
        for j in 0..=(2 * n) {
            aug[col][j] /= pivot;
        }

        for row in 0..n {
            if row != col {
                let factor = aug[row][col];
                if factor != 0.0 {
                    for j in 0..=(2 * n) {
                        aug[row][j] -= factor * aug[col][j];
                    }
                }
            }
        }
    }

    let mut inv = vec![vec![0.0; n]; n];
    let mut x = vec![0.0; n];
    for i in 0..n {
        for j in 0..n {
            inv[i][j] = aug[i][n + j];
        }
        x[i] = aug[i][2 * n];
    }

    Some((x, inv))
}

/// Inverts a square matrix A (n x n) using Gauss-Jordan elimination with partial pivoting.
pub fn invert_matrix(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let b = vec![0.0; n];
    solve_and_invert(a, &b).map(|(_, inv)| inv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_solve_and_invert_identity() {
        let a = vec![vec![2.0, 1.0], vec![1.0, 2.0]];
        let b = vec![3.0, 3.0];
        let (x, inv) = solve_and_invert(&a, &b).unwrap();
        assert!((x[0] - 1.0).abs() < 1e-10);
        assert!((x[1] - 1.0).abs() < 1e-10);

        // Check inv * a == I
        assert!((inv[0][0] * 2.0 + inv[0][1] * 1.0 - 1.0).abs() < 1e-10);
        assert!((inv[0][0] * 1.0 + inv[0][1] * 2.0).abs() < 1e-10);
    }

    #[test]
    fn test_statistical_pvalues() {
        // t-distribution with df=10, t=2.22813885 (p ~ 0.05)
        let p_t = student_t_pvalue(2.22813885, 10.0);
        assert!((p_t - 0.05).abs() < 1e-4);

        // F-distribution with df1=2, df2=10, F=4.1028 (p ~ 0.05)
        let p_f = f_test_pvalue(4.102821, 2.0, 10.0);
        assert!((p_f - 0.05).abs() < 1e-4);

        // Chi2-distribution with df=2, stat=5.991 (p ~ 0.05)
        let p_chi2 = chi2_pvalue(5.99146, 2.0);
        assert!((p_chi2 - 0.05).abs() < 1e-4);
    }
}
