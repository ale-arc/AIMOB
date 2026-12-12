//! Pertença ao envoltório convexo fechado por programação linear (#38), em qualquer dimensão.
//!
//! Simplex denso de fase I com a regra de Bland sobre Σλᵢ(xᵢ − x0) + p − q = 0, Σλᵢ = 1 e
//! λ, p, q ≥ 0, minimizando Σ(p + q): o ótimo é a distância L1 de x0 ao envoltório. O quadro só
//! propõe a resposta. Quem decide é um certificado conferido nos pontos originais, para que o erro
//! acumulado nos pivôs nunca vire um "fora" sem prova.
use super::geometry::{Unavailable, distance, dot};

/// Tolerâncias e limite do simplex, selados no contrato.
#[derive(Clone, Debug)]
pub struct PivotLimits {
    pub reduced_cost_tolerance: f64,
    pub pivot_tolerance: f64,
    pub maximum_pivots: usize,
}

/// Decisão sobre o envoltório fechado: a fronteira está dentro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Containment {
    Inside,
    Outside,
}

impl Containment {
    pub fn code(self) -> &'static str {
        match self {
            Self::Inside => "inside",
            Self::Outside => "outside",
        }
    }
}

/// Decide se `target` pertence ao envoltório de `points`, que deve ter ao menos um ponto, na
/// resolução geométrica `tolerance`.
pub fn contains(
    points: &[Vec<f64>],
    target: &[f64],
    tolerance: f64,
    limits: &PivotLimits,
) -> Result<Containment, Unavailable> {
    // Fora da caixa dos pontos, uma coordenada já separa. Dentro dela, o quadro fica na escala
    // dos próprios pontos, por mais longe que o avaliando esteja.
    let outside_box = target.iter().enumerate().any(|(k, &x)| {
        let low = points.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        let high = points.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
        x < low - tolerance || x > high + tolerance
    });
    if outside_box {
        return Ok(Containment::Outside);
    }
    // A regra de Bland vale para qualquer ordem fixa das colunas. Começar pelos pontos mais
    // próximos do avaliando encurta o caminho, e o desempate pelas coordenadas o torna
    // independente da ordem das linhas.
    let mut ranked: Vec<(f64, &Vec<f64>)> =
        points.iter().map(|point| (distance(point, target), point)).collect();
    ranked.sort_by(|(near, a), (far, b)| {
        let mut coordinates = a.iter().zip(*b).map(|(x, y)| x.total_cmp(y));
        near.total_cmp(far)
            .then_with(|| coordinates.find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal))
    });
    let ordered: Vec<&Vec<f64>> = ranked.into_iter().map(|(_, point)| point).collect();
    let mut tableau = Tableau::new(&ordered, target);
    let optimal = tableau.solve(tolerance, limits);
    // Os certificados valem por si: servem mesmo quando os pivôs param antes do ótimo.
    let residual = distance(&combination(&ordered, &tableau.weights()), target);
    if residual <= tolerance {
        return Ok(Containment::Inside);
    }
    let separation = separation(&ordered, target, &tableau.separating_normal());
    if separation > tolerance {
        return Ok(Containment::Outside);
    }
    // O ótimo L1 não é o ponto mais próximo em distância euclidiana: pode ficar até √d vezes mais
    // longe que ele. Sem separação acima da tolerância, o avaliando está na fronteira.
    if optimal && residual <= tolerance * (target.len() as f64).sqrt() {
        return Ok(Containment::Inside);
    }
    Err(Unavailable::NumericalLimit)
}

/// Menor distância com sinal, ao longo da normal, entre o avaliando e os pontos: positiva quando o
/// hiperplano os separa, e então não excede a distância euclidiana ao envoltório.
fn separation(points: &[&Vec<f64>], target: &[f64], normal: &[f64]) -> f64 {
    let offset = dot(normal, target);
    let gap = points.iter().map(|p| dot(normal, p) - offset).fold(f64::INFINITY, f64::min);
    gap / dot(normal, normal).sqrt()
}

/// Combinação convexa Σλᵢxᵢ.
fn combination(points: &[&Vec<f64>], weights: &[f64]) -> Vec<f64> {
    let d = points.first().map_or(0, |p| p.len());
    (0..d).map(|k| points.iter().zip(weights).map(|(p, w)| p[k] * w).sum()).collect()
}

/// Quadro denso: colunas λ (uma por ponto), p e q (uma por dimensão) e o lado direito.
struct Tableau {
    rows: Vec<Vec<f64>>,
    reduced: Vec<f64>,
    basis: Vec<usize>,
    points: usize,
    dimensions: usize,
}

impl Tableau {
    /// Base inicial viável: λ₀ = 1 e, em cada dimensão, a artificial do sinal do resíduo.
    fn new(points: &[&Vec<f64>], target: &[f64]) -> Self {
        let (n, d) = (points.len(), target.len());
        let rhs = n + 2 * d;
        let mut convexity = vec![0.0; rhs + 1];
        convexity[..n].fill(1.0);
        convexity[rhs] = 1.0;
        let (mut rows, mut basis) = (vec![convexity], vec![0]);
        for k in 0..d {
            let gap = target[k] - points[0][k];
            let sign = if gap < 0.0 { -1.0 } else { 1.0 };
            let mut row = vec![0.0; rhs + 1];
            for (cell, point) in row.iter_mut().zip(points) {
                *cell = sign * (point[k] - points[0][k]);
            }
            row[n + k] = sign;
            row[n + d + k] = -sign;
            row[rhs] = gap.abs();
            rows.push(row);
            basis.push(if sign > 0.0 { n + k } else { n + d + k });
        }
        let mut reduced = vec![0.0; rhs + 1];
        reduced[n..rhs].fill(1.0);
        for row in &rows[1..] {
            for (cost, cell) in reduced.iter_mut().zip(row) {
                *cost -= cell;
            }
        }
        Self { rows, reduced, basis, points: n, dimensions: d }
    }

    /// Itera até o ótimo, ou até a distância L1 caber na tolerância, o que já decide "dentro": a
    /// euclidiana nunca é maior. Falso quando os pivôs se esgotam ou nenhuma linha limita a coluna, o que
    /// só o erro de arredondamento produz: o objetivo é limitado por zero e Bland não cicla.
    fn solve(&mut self, tolerance: f64, limits: &PivotLimits) -> bool {
        let rhs = self.reduced.len() - 1;
        for _ in 0..limits.maximum_pivots {
            if -self.reduced[rhs] <= tolerance {
                return true;
            }
            let entering =
                self.reduced[..rhs].iter().position(|&cost| cost < -limits.reduced_cost_tolerance);
            let Some(entering) = entering else { return true };
            let leaving = self
                .rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row[entering] > limits.pivot_tolerance)
                .map(|(i, row)| (i, row[rhs] / row[entering]))
                .min_by(|a, b| {
                    a.1.total_cmp(&b.1).then_with(|| self.basis[a.0].cmp(&self.basis[b.0]))
                });
            let Some((leaving, _)) = leaving else { return false };
            self.pivot(leaving, entering);
        }
        false
    }

    fn pivot(&mut self, leaving: usize, entering: usize) {
        let mut row = std::mem::take(&mut self.rows[leaving]);
        let pivot = row[entering];
        row.iter_mut().for_each(|cell| *cell /= pivot);
        for other in self.rows.iter_mut().chain([&mut self.reduced]).filter(|r| !r.is_empty()) {
            let factor = other[entering];
            if factor != 0.0 {
                for (cell, value) in other.iter_mut().zip(&row) {
                    *cell -= factor * value;
                }
                other[entering] = 0.0;
            }
        }
        self.rows[leaving] = row;
        self.basis[leaving] = entering;
    }

    /// Pesos λ da base, não negativos e com soma 1 apesar do arredondamento.
    fn weights(&self) -> Vec<f64> {
        let rhs = self.reduced.len() - 1;
        let mut weights = vec![0.0; self.points];
        for (row, &column) in self.rows.iter().zip(&self.basis) {
            if column < self.points {
                weights[column] = row[rhs].max(0.0);
            }
        }
        let total: f64 = weights.iter().sum();
        weights.iter_mut().for_each(|w| *w /= total);
        weights
    }

    /// Normal do hiperplano que separa x0 dos pontos quando o ótimo é positivo: os multiplicadores
    /// das dimensões, lidos no custo reduzido das artificiais p.
    fn separating_normal(&self) -> Vec<f64> {
        (0..self.dimensions).map(|k| self.reduced[self.points + k] - 1.0).collect()
    }
}
