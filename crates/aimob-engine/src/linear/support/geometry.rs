//! Geometria conjunta das regressoras numéricas admitidas (#676): padronização, vizinhança e
//! pertença ao envoltório convexo fechado, com margem euclidiana com sinal.
//!
//! Tudo aqui opera em coordenadas já transformadas e padronizadas. Nenhuma função remove
//! dimensão, aplica jitter ou regulariza: degeneração vira erro com motivo.

use super::simplex;

/// Parâmetros da padronização de uma dimensão no estrato.
#[derive(Clone, Debug, PartialEq)]
pub struct Scale {
    pub mean: f64,
    pub standard_deviation: f64,
}

/// Motivo tipado de indisponibilidade geométrica.
#[derive(Clone, Debug, PartialEq)]
pub enum Unavailable {
    /// Elementos (não pontos distintos) insuficientes para o desvio-padrão do estrato.
    TooFewElements {
        available: usize,
    },
    InsufficientPoints {
        required: usize,
        available: usize,
    },
    ConstantDimension {
        dimension: usize,
    },
    NonFinite {
        dimension: usize,
    },
    AffineRank {
        rank: usize,
        required: usize,
    },
    /// Além dos limites das facetas, num contrato que só admite facetas (1.0.0).
    BeyondFacets(WithoutFacets),
    /// A programação linear não chegou a uma resposta certificada nos pontos originais.
    NumericalLimit,
}

/// Tolerâncias e limites selados no contrato de que a pertença ao envoltório depende.
#[derive(Clone, Debug)]
pub struct Limits {
    pub tolerance: f64,
    pub rank_tolerance: f64,
    pub maximum_facet_dimensions: usize,
    /// Pontos distintos que a enumeração de facetas aceita na dimensão do estrato.
    pub maximum_facet_points: usize,
    /// Ausente no contrato 1.0.0, que só admite facetas.
    pub linear_programming: Option<simplex::Limits>,
}

/// Média e desvio-padrão amostral (n − 1) por dimensão; exige desvio positivo e representável.
pub fn standardize(columns: &[Vec<f64>], tolerance: f64) -> Result<Vec<Scale>, Unavailable> {
    columns
        .iter()
        .enumerate()
        .map(|(dimension, column)| {
            let n = column.len();
            if n < 2 {
                return Err(Unavailable::TooFewElements { available: n });
            }
            if column.iter().any(|v| !v.is_finite()) {
                return Err(Unavailable::NonFinite { dimension });
            }
            let mean = column.iter().sum::<f64>() / n as f64;
            let variance =
                column.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / (n - 1) as f64;
            let standard_deviation = variance.sqrt();
            if !mean.is_finite() || !standard_deviation.is_finite() {
                return Err(Unavailable::NonFinite { dimension });
            }
            if standard_deviation <= tolerance * mean.abs().max(1.0) {
                return Err(Unavailable::ConstantDimension { dimension });
            }
            Ok(Scale { mean, standard_deviation })
        })
        .collect()
}

/// Aplica a padronização a um ponto; recusa coordenada não finita.
pub fn apply(point: &[f64], scales: &[Scale]) -> Result<Vec<f64>, Unavailable> {
    point
        .iter()
        .zip(scales)
        .enumerate()
        .map(|(dimension, (value, scale))| {
            let z = (value - scale.mean) / scale.standard_deviation;
            if z.is_finite() { Ok(z) } else { Err(Unavailable::NonFinite { dimension }) }
        })
        .collect()
}

pub fn distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f64>().sqrt()
}

/// Até `count` vizinhos por distância euclidiana; empate pela identidade canônica.
pub fn nearest<'a>(
    target: &[f64],
    points: &'a [(String, Vec<f64>)],
    count: usize,
) -> Vec<(&'a str, f64)> {
    let mut ranked: Vec<_> =
        points.iter().map(|(id, point)| (id.as_str(), distance(target, point))).collect();
    ranked.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.as_bytes().cmp(b.0.as_bytes())));
    ranked.truncate(count);
    ranked
}

/// Pertença ao envoltório fechado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Membership {
    Interior,
    Boundary,
    Exterior,
}

impl Membership {
    pub fn code(self) -> &'static str {
        match self {
            Self::Interior => "interior",
            Self::Boundary => "boundary",
            Self::Exterior => "exterior",
        }
    }
}

/// Faceta de suporte: hiperplano com normal unitária externa e o simplex que a gera.
#[derive(Clone, Debug)]
pub struct Facet {
    pub normal: Vec<f64>,
    pub offset: f64,
    pub vertices: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Hull {
    pub facets: Vec<Facet>,
}

/// Por que o estrato fica sem facetas e, com isso, sem margem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WithoutFacets {
    Dimension { dimensions: usize, limit: usize },
    Points { points: usize, limit: usize },
}

/// Como a pertença de um estrato é decidida.
#[derive(Clone, Debug)]
pub enum Method {
    Facets(Hull),
    LinearProgramming { limits: simplex::Limits, reason: WithoutFacets },
}

/// Envoltório de um estrato admitido: pontos distintos com posto afim pleno e o método aplicável.
#[derive(Clone, Debug)]
pub struct Envelope {
    pub distinct_points: Vec<Vec<f64>>,
    pub method: Method,
}

/// Resultado da pertença: estado e margem (positiva dentro, zero na fronteira, negativa fora).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub membership: Membership,
    pub margin: f64,
}

/// Pontos distintos (duplicatas exatas preservadas na amostra, mas não como vértices).
fn distinct(points: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let mut unique: Vec<Vec<f64>> = Vec::new();
    for point in points {
        if !unique.iter().any(|p| p == point) {
            unique.push(point.clone());
        }
    }
    unique
}

/// Posto afim por Gram-Schmidt sobre os pontos centrados, com tolerância relativa à escala.
pub fn affine_rank(points: &[Vec<f64>], relative_tolerance: f64) -> usize {
    let Some(first) = points.first() else { return 0 };
    let d = first.len();
    let mean: Vec<f64> =
        (0..d).map(|k| points.iter().map(|p| p[k]).sum::<f64>() / points.len() as f64).collect();
    let centered: Vec<Vec<f64>> =
        points.iter().map(|p| p.iter().zip(&mean).map(|(x, m)| x - m).collect()).collect();
    let scale = centered.iter().map(|v| norm(v)).fold(0.0, f64::max);
    if scale == 0.0 {
        return 0;
    }
    let mut basis: Vec<Vec<f64>> = Vec::new();
    for vector in &centered {
        let mut residual = vector.clone();
        for _ in 0..2 {
            for b in &basis {
                let projection = dot(&residual, b);
                for (r, x) in residual.iter_mut().zip(b) {
                    *r -= projection * x;
                }
            }
        }
        let length = norm(&residual);
        if length > relative_tolerance * scale {
            basis.push(residual.iter().map(|x| x / length).collect());
            if basis.len() == d {
                break;
            }
        }
    }
    basis.len()
}

pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn norm(a: &[f64]) -> f64 {
    dot(a, a).sqrt()
}

fn sub(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x - y).collect()
}

/// Normal (não normalizada) do hiperplano que passa pelos `d` pontos dados.
fn hyperplane_normal(simplex: &[&Vec<f64>]) -> Vec<f64> {
    match simplex.len() {
        1 => vec![1.0],
        2 => {
            let e = sub(simplex[1], simplex[0]);
            vec![-e[1], e[0]]
        }
        _ => {
            let (u, v) = (sub(simplex[1], simplex[0]), sub(simplex[2], simplex[0]));
            vec![u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        }
    }
}

fn combinations(n: usize, k: usize, mut visit: impl FnMut(&[usize])) {
    let mut index: Vec<usize> = (0..k).collect();
    if k == 0 || k > n {
        return;
    }
    loop {
        visit(&index);
        let mut i = k;
        while i > 0 && index[i - 1] == n - k + i - 1 {
            i -= 1;
        }
        if i == 0 {
            return;
        }
        index[i - 1] += 1;
        for j in i..k {
            index[j] = index[j - 1] + 1;
        }
    }
}

/// Admite o estrato e escolhe o método: facetas dentro dos limites do contrato, programação
/// linear além deles. Estrato degenerado é indisponibilidade nos dois.
pub fn envelope(points: &[Vec<f64>], limits: &Limits) -> Result<Envelope, Unavailable> {
    let d = points.first().map_or(0, Vec::len);
    let distinct_points = distinct(points);
    let count = distinct_points.len();
    let without_facets = if d > limits.maximum_facet_dimensions {
        Some(WithoutFacets::Dimension { dimensions: d, limit: limits.maximum_facet_dimensions })
    } else if count > limits.maximum_facet_points {
        Some(WithoutFacets::Points { points: count, limit: limits.maximum_facet_points })
    } else {
        None
    };
    let programming = match (without_facets, &limits.linear_programming) {
        (Some(reason), None) => return Err(Unavailable::BeyondFacets(reason)),
        (Some(reason), Some(limits)) => Some((limits.clone(), reason)),
        (None, _) => None,
    };
    if count < d + 1 {
        return Err(Unavailable::InsufficientPoints { required: d + 1, available: count });
    }
    let rank = affine_rank(&distinct_points, limits.rank_tolerance);
    if rank < d {
        return Err(Unavailable::AffineRank { rank, required: d });
    }
    let method = match programming {
        Some((limits, reason)) => Method::LinearProgramming { limits, reason },
        None => Method::Facets(hull(&distinct_points, limits.tolerance, limits.rank_tolerance)),
    };
    Ok(Envelope { distinct_points, method })
}

/// Envoltório convexo de 1 a 3 dimensões por enumeração das facetas de suporte, sobre pontos
/// distintos com posto afim pleno.
///
/// Toda combinação de `d` pontos distintos cujo hiperplano deixa os demais de um só lado
/// (dentro da tolerância) é faceta. Com pontos coplanares há facetas sobrepostas, cuja união
/// cobre exatamente a face; isso basta para pertença e distância à fronteira.
fn hull(distinct_points: &[Vec<f64>], tolerance: f64, rank_tolerance: f64) -> Hull {
    let d = distinct_points.first().map_or(0, Vec::len);
    let spread = distinct_points.iter().map(|p| norm(p)).fold(1.0, f64::max);
    let mut facets = Vec::new();
    combinations(distinct_points.len(), d, |chosen| {
        let simplex: Vec<&Vec<f64>> = chosen.iter().map(|&i| &distinct_points[i]).collect();
        let raw = hyperplane_normal(&simplex);
        let length = norm(&raw);
        if length <= rank_tolerance * spread.powi(d as i32 - 1) {
            return;
        }
        let normal: Vec<f64> = raw.iter().map(|x| x / length).collect();
        let offset = dot(&normal, simplex[0]);
        let (mut above, mut below) = (false, false);
        for point in distinct_points {
            let side = dot(&normal, point) - offset;
            above |= side > tolerance;
            below |= side < -tolerance;
            if above && below {
                return;
            }
        }
        let sign = if above { -1.0 } else { 1.0 };
        facets.push(Facet {
            normal: normal.iter().map(|x| sign * x).collect(),
            offset: sign * offset,
            vertices: chosen.to_vec(),
        });
    });
    Hull { facets }
}

impl Hull {
    /// Estado e margem do ponto; a resolução `tolerance` decide a fronteira. `distinct_points` são
    /// os pontos de que as facetas saíram.
    pub fn locate(&self, distinct_points: &[Vec<f64>], point: &[f64], tolerance: f64) -> Position {
        let outside = self
            .facets
            .iter()
            .map(|facet| dot(&facet.normal, point) - facet.offset)
            .fold(f64::NEG_INFINITY, f64::max);
        if outside <= tolerance {
            let margin = -outside;
            return if margin.abs() <= tolerance {
                Position { membership: Membership::Boundary, margin: 0.0 }
            } else {
                Position { membership: Membership::Interior, margin }
            };
        }
        let gap = self
            .facets
            .iter()
            .map(|facet| {
                let simplex: Vec<&[f64]> =
                    facet.vertices.iter().map(|&i| distinct_points[i].as_slice()).collect();
                distance_to_simplex(point, &simplex)
            })
            .fold(f64::INFINITY, f64::min);
        if gap <= tolerance {
            Position { membership: Membership::Boundary, margin: 0.0 }
        } else {
            Position { membership: Membership::Exterior, margin: -gap }
        }
    }
}

/// Distância euclidiana do ponto a um ponto, segmento ou triângulo fechado.
fn distance_to_simplex(p: &[f64], simplex: &[&[f64]]) -> f64 {
    match simplex.len() {
        1 => distance(p, simplex[0]),
        2 => distance_to_segment(p, simplex[0], simplex[1]),
        _ => distance_to_triangle(p, simplex[0], simplex[1], simplex[2]),
    }
}

fn distance_to_segment(p: &[f64], a: &[f64], b: &[f64]) -> f64 {
    let ab = sub(b, a);
    let length = dot(&ab, &ab);
    let t = if length > 0.0 { (dot(&sub(p, a), &ab) / length).clamp(0.0, 1.0) } else { 0.0 };
    let closest: Vec<f64> = a.iter().zip(&ab).map(|(x, e)| x + t * e).collect();
    distance(p, &closest)
}

/// Ponto mais próximo no triângulo por regiões de Voronoi (Ericson, Real-Time Collision
/// Detection, 5.1.5).
fn distance_to_triangle(p: &[f64], a: &[f64], b: &[f64], c: &[f64]) -> f64 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(&ab, &ap), dot(&ac, &ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return distance(p, a);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(&ab, &bp), dot(&ac, &bp));
    if d3 >= 0.0 && d4 <= d3 {
        return distance(p, b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return distance_to_segment(p, a, b);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(&ab, &cp), dot(&ac, &cp));
    if d6 >= 0.0 && d5 <= d6 {
        return distance(p, c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return distance_to_segment(p, a, c);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return distance_to_segment(p, b, c);
    }
    let denominator = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denominator, vc * denominator);
    let closest: Vec<f64> = (0..3).map(|k| a[k] + ab[k] * v + ac[k] * w).collect();
    distance(p, &closest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f64 = 1e-9;

    /// Estrato admitido no caminho das facetas.
    struct Located {
        points: Vec<Vec<f64>>,
        hull: Hull,
    }

    impl Located {
        fn new(points: &[Vec<f64>]) -> Self {
            let envelope = envelope(points, &limits(400)).expect("envoltório");
            let Method::Facets(hull) = envelope.method else { panic!("esperava facetas") };
            Self { points: envelope.distinct_points, hull }
        }

        fn locate(&self, point: &[f64]) -> Position {
            self.hull.locate(&self.points, point, TOL)
        }
    }

    fn limits(maximum_facet_points: usize) -> Limits {
        Limits {
            tolerance: TOL,
            rank_tolerance: 1e-10,
            maximum_facet_dimensions: 3,
            maximum_facet_points,
            linear_programming: Some(simplex::Limits {
                reduced_cost_tolerance: 1e-12,
                pivot_tolerance: 1e-11,
                maximum_pivots: 1000,
            }),
        }
    }

    fn triangle() -> Vec<Vec<f64>> {
        vec![vec![0.0, 0.0], vec![2.0, 0.0], vec![0.0, 2.0], vec![0.5, 0.5], vec![0.4, 0.3]]
    }

    #[test]
    fn triangulo_distingue_interior_fronteira_e_exterior_dentro_das_faixas() {
        let hull = Located::new(&triangle());
        let inside = hull.locate(&[0.5, 0.5]);
        assert_eq!(inside.membership, Membership::Interior);
        // Distância à hipotenusa x + y = 2: (2 - 1) / √2; aos catetos: 0,5.
        assert!((inside.margin - 0.5).abs() < 1e-12);
        assert_eq!(hull.locate(&[1.0, 1.0]).membership, Membership::Boundary);
        let outside = hull.locate(&[1.5, 1.5]);
        assert_eq!(outside.membership, Membership::Exterior);
        assert!((outside.margin + 1.0 / 2f64.sqrt()).abs() < 1e-12);
    }

    #[test]
    fn tetraedro_tem_exterior_com_coordenadas_entre_zero_e_um() {
        let points = vec![
            vec![0.0, 0.0, 0.0],
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![0.0, 0.0, 1.0],
            vec![0.1, 0.1, 0.1],
        ];
        let hull = Located::new(&points);
        let outside = hull.locate(&[0.6, 0.6, 0.6]);
        assert_eq!(outside.membership, Membership::Exterior);
        // Distância ao plano x + y + z = 1, cuja projeção cai dentro da face.
        assert!((outside.margin + 0.8 / 3f64.sqrt()).abs() < 1e-12);
        let inside = hull.locate(&[0.1, 0.2, 0.3]);
        assert_eq!(inside.membership, Membership::Interior);
        assert!((inside.margin - 0.1).abs() < 1e-12);
        // Exterior cuja projeção cai fora da face: o ponto mais próximo é o vértice (1,0,0).
        let corner = hull.locate(&[2.0, -1.0, -1.0]);
        assert!((corner.margin + 3f64.sqrt()).abs() < 1e-12);
    }

    #[test]
    fn degeneracao_e_insuficiencia_viram_indisponibilidade() {
        let collinear = vec![vec![0.0, 0.0], vec![1.0, 1.0], vec![2.0, 2.0], vec![3.0, 3.0]];
        assert!(matches!(
            envelope(&collinear, &limits(400)),
            Err(Unavailable::AffineRank { rank: 1, required: 2 })
        ));
        let duplicated = vec![vec![0.0, 0.0], vec![0.0, 0.0], vec![1.0, 0.0], vec![1.0, 0.0]];
        assert!(matches!(
            envelope(&duplicated, &limits(400)),
            Err(Unavailable::InsufficientPoints { required: 3, available: 2 })
        ));
        // Muitos pontos não são indisponibilidade: só as facetas param.
        assert!(matches!(
            envelope(&triangle(), &limits(3)).expect("envoltório").method,
            Method::LinearProgramming { reason: WithoutFacets::Points { points: 5, limit: 3 }, .. }
        ));
        // Sem programação linear, como no contrato 1.0.0, o limite continua indisponibilidade.
        let historical = Limits { linear_programming: None, ..limits(3) };
        assert!(matches!(
            envelope(&triangle(), &historical),
            Err(Unavailable::BeyondFacets(WithoutFacets::Points { points: 5, limit: 3 }))
        ));
        assert!(matches!(
            standardize(&[vec![2.0, 2.0, 2.0]], TOL),
            Err(Unavailable::ConstantDimension { dimension: 0 })
        ));
    }

    #[test]
    fn uma_dimensao_usa_o_intervalo_fechado() {
        let hull = Located::new(&[vec![1.0], vec![4.0], vec![2.0]]);
        assert_eq!(hull.locate(&[3.0]), Position { membership: Membership::Interior, margin: 1.0 });
        assert_eq!(hull.locate(&[4.0]).membership, Membership::Boundary);
        assert_eq!(
            hull.locate(&[6.0]),
            Position { membership: Membership::Exterior, margin: -2.0 }
        );
    }

    #[test]
    fn vizinhos_desempatam_pela_identidade() {
        let points = vec![
            ("b".to_string(), vec![1.0, 0.0]),
            ("a".to_string(), vec![0.0, 1.0]),
            ("c".to_string(), vec![3.0, 0.0]),
        ];
        let ranked = nearest(&[0.0, 0.0], &points, 2);
        assert_eq!(ranked.iter().map(|(id, _)| *id).collect::<Vec<_>>(), ["a", "b"]);
    }
}
