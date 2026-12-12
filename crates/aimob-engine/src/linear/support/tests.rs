use super::geometry::{Limits, Membership, Method, Unavailable, apply, dot, envelope, standardize};
use super::simplex::{self, Containment};
use super::{Contract, Sealed, contract, validate};

#[test]
fn contrato_e_politica_selados_conferem_com_o_manifesto() {
    let sealed = Sealed::load(Some(&contract())).expect("documentos selados");
    assert_eq!(sealed.contract_hash(), contract().sha256);
    assert_eq!(sealed.contract_reference()["contract_version"], "1.1.0");
    assert_eq!(sealed.leverage_multiplier(), 2.0);
    assert_eq!(sealed.leverage_comparison(), "greater_than");
    assert_eq!(sealed.maximum_neighbor_dimensions(), 5);
    assert_eq!(sealed.policy_reference()["extends"], "statistical-policy");
    let historical = Sealed::load(None).expect("contrato 1.0.0");
    assert_eq!(historical.contract_reference()["contract_version"], "1.0.0");
    for (dimensions, points) in [(1, 400), (2, 400), (3, 150)] {
        for limits in [sealed.limits(dimensions), historical.limits(dimensions)] {
            assert_eq!(limits.maximum_facet_dimensions, 3);
            assert_eq!(limits.maximum_facet_points, points);
            assert_eq!(limits.tolerance, 1e-9);
            assert_eq!(limits.rank_tolerance, 1e-10);
        }
    }
    assert!(historical.limits(4).linear_programming.is_none());
    let programming = sealed.limits(4).linear_programming.expect("programação linear");
    assert_eq!(programming.reduced_cost_tolerance, 1e-12);
    assert_eq!(programming.pivot_tolerance, 1e-11);
    assert_eq!(programming.maximum_pivots, 50_000);
}

#[test]
fn contrato_declarado_com_hash_alheio_e_recusado() {
    assert!(validate(None).is_ok());
    assert!(validate(Some(&contract())).is_ok());
    let forged = Contract { sha256: "a".repeat(64), ..contract() };
    assert!(validate(Some(&forged)).unwrap_err().contains("suporte"));
    assert!(Sealed::load(Some(&forged)).is_err());
}

fn sealed_limits(dimensions: usize) -> Limits {
    Sealed::load(Some(&contract())).expect("documentos selados").limits(dimensions)
}

fn contains(
    points: &[Vec<f64>],
    target: &[f64],
    limits: &Limits,
) -> Result<Containment, Unavailable> {
    let programming = limits.linear_programming.as_ref().expect("programação linear");
    simplex::contains(points, target, limits.tolerance, programming)
}

fn decide(points: &[Vec<f64>], target: &[f64]) -> Containment {
    contains(points, target, &sealed_limits(target.len())).expect("resposta certificada")
}

/// Gerador congruente linear: pontos reprodutíveis sem dependência nova.
struct Sequence(u64);

impl Sequence {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn point(&mut self, dimensions: usize, low: f64, high: f64) -> Vec<f64> {
        (0..dimensions).map(|_| low + (high - low) * self.next()).collect()
    }
}

fn unit(dimensions: usize, axis: usize) -> Vec<f64> {
    (0..dimensions).map(|k| f64::from(u8::from(k == axis))).collect()
}

/// Simplex padrão: a origem, os eixos unitários e um ponto interior. O envoltório é conhecido em
/// forma fechada: x ≥ 0 e Σx ≤ 1.
fn standard_simplex(dimensions: usize) -> Vec<Vec<f64>> {
    let mut points: Vec<_> = (0..dimensions).map(|axis| unit(dimensions, axis)).collect();
    points.push(vec![0.0; dimensions]);
    points.push(vec![0.5 / dimensions as f64; dimensions]);
    points
}

/// Cubo [−1, 1]ᵈ pelos 2ᵈ vértices: faces com muitos pontos coplanares.
fn cube(dimensions: usize) -> Vec<Vec<f64>> {
    (0..1usize << dimensions)
        .map(|code| (0..dimensions).map(|k| if code >> k & 1 == 1 { 1.0 } else { -1.0 }).collect())
        .collect()
}

#[test]
fn casos_dourados_em_quatro_e_cinco_dimensoes() {
    use Containment::{Inside, Outside};
    for d in [4, 5] {
        let simplex = standard_simplex(d);
        // Face oblíqua Σx = 1, com normal (1, …, 1)/√d, deslocada de `gap` em distância euclidiana.
        let oblique = |gap: f64| vec![1.0 / d as f64 + gap / (d as f64).sqrt(); d];
        let mut edge = vec![0.0; d];
        (edge[0], edge[1]) = (0.3, 0.7);
        for (name, target, expected) in [
            ("vértice", unit(d, 1), Inside),
            ("vértice na origem", vec![0.0; d], Inside),
            ("aresta", edge, Inside),
            ("faceta", oblique(0.0), Inside),
            ("dentro por pouco", oblique(-1e-7), Inside),
            ("fora por menos que a tolerância", oblique(9e-10), Inside),
            ("fora por pouco", oblique(1e-7), Outside),
            ("fora por pouco mais que a tolerância", oblique(1.1e-9), Outside),
            ("fora dentro das faixas", vec![0.6; d], Outside),
            ("fora das faixas", vec![1e9; d], Outside),
        ] {
            assert_eq!(decide(&simplex, &target), expected, "simplex {d}D: {name}");
        }

        let cube = cube(d);
        let first = |value: f64, others: f64| {
            let mut point = vec![others; d];
            point[0] = value;
            point
        };
        for (name, target, expected) in [
            ("centro", vec![0.0; d], Inside),
            ("vértice", vec![1.0; d], Inside),
            ("aresta", first(0.25, 1.0), Inside),
            ("faceta", first(1.0, 0.25), Inside),
            ("dentro por pouco", first(1.0 - 1e-8, 0.25), Inside),
            ("fora por pouco", first(1.0 + 1e-8, 0.25), Outside),
        ] {
            assert_eq!(decide(&cube, &target), expected, "cubo {d}D: {name}");
        }
    }
}

type Points = Vec<Vec<f64>>;

/// Conjuntos e avaliandos dourados de 1 a 3 dimensões que as facetas já decidem nos testes de
/// `geometry` e de `tests/multivariate_support.rs`.
fn facet_golden_cases() -> Vec<(Points, Points)> {
    let triangle = vec![vec![0.0, 0.0], vec![2.0, 0.0], vec![0.0, 2.0], vec![0.5, 0.5]];
    let with = |extra: &[&[f64]], base: &[Vec<f64>]| -> Vec<Vec<f64>> {
        base.iter().cloned().chain(extra.iter().map(|p| p.to_vec())).collect()
    };
    let triangle_targets = vec![vec![0.5, 0.5], vec![1.0, 1.0], vec![1.5, 1.5]];
    let tetrahedron = vec![vec![0.0; 3], unit(3, 0), unit(3, 1), unit(3, 2), vec![0.1; 3]];
    let tetrahedron_targets = vec![vec![0.6; 3], vec![0.1, 0.2, 0.3], vec![2.0, -1.0, -1.0]];
    vec![
        (vec![vec![1.0], vec![4.0], vec![2.0]], vec![vec![3.0], vec![4.0], vec![6.0]]),
        (with(&[&[0.4, 0.3]], &triangle), triangle_targets.clone()),
        (with(&[&[0.4, 0.3], &[0.3, 0.6], &[1.0, 0.2]], &triangle), triangle_targets),
        (tetrahedron.clone(), tetrahedron_targets.clone()),
        (with(&[&[0.2, 0.1, 0.3], &[0.3, 0.2, 0.1]], &tetrahedron), tetrahedron_targets),
    ]
}

/// Compara os dois métodos no mesmo estrato e devolve a pertença das facetas.
fn assert_agreement(points: &[Vec<f64>], target: &[f64]) -> Membership {
    let limits = sealed_limits(target.len());
    let envelope = envelope(points, &limits).expect("estrato admitido");
    let Method::Facets(hull) = &envelope.method else { panic!("esperava facetas") };
    let facets = hull.locate(target, limits.tolerance).membership;
    let expected = match facets {
        Membership::Interior | Membership::Boundary => Containment::Inside,
        Membership::Exterior => Containment::Outside,
    };
    let programmed = contains(&envelope.distinct_points, target, &limits);
    assert_eq!(programmed, Ok(expected), "{target:?} em {points:?}");
    facets
}

#[test]
fn programacao_linear_concorda_com_as_facetas_nos_casos_dourados() {
    for (points, targets) in facet_golden_cases() {
        for target in targets.iter().chain(&points) {
            assert_agreement(&points, target);
        }
    }
}

/// Estratos que o motor publicou com o gráfico das facetas, já padronizados.
#[test]
fn programacao_linear_concorda_com_a_pertenca_publicada_na_fixture() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../test/fixtures/multivariate-support.json"
    ))
    .expect("fixture");
    let coordinates = |value: &serde_json::Value| -> Vec<f64> {
        value.as_array().expect("coordenadas").iter().filter_map(|x| x.as_f64()).collect()
    };
    let hulls = fixture["supports"].as_array().expect("suportes").iter().map(|s| &s["hull"]);
    let mut compared = 0;
    for hull in hulls.filter(|hull| hull["plot"].is_object()) {
        let points: Vec<_> = hull["plot"]["points"]
            .as_array()
            .expect("pontos")
            .iter()
            .map(|point| coordinates(&point["coordinates"]))
            .collect();
        let target = coordinates(&hull["plot"]["subject"]);
        assert_eq!(assert_agreement(&points, &target).code(), hull["membership"]);
        compared += 1;
    }
    assert_eq!(compared, 2);
}

#[test]
fn programacao_linear_concorda_com_as_facetas_em_amostras_sinteticas() {
    let mut sequence = Sequence(38);
    let mut seen = [0usize; 2];
    for d in 1..=3 {
        for _ in 0..20 {
            let points: Vec<_> = (0..d + 12).map(|_| sequence.point(d, -2.0, 2.0)).collect();
            for _ in 0..20 {
                let target = sequence.point(d, -2.0, 2.0);
                seen[usize::from(assert_agreement(&points, &target) == Membership::Exterior)] += 1;
            }
            // Fronteira: ponto médio entre vértices de uma faceta.
            let envelope = envelope(&points, &sealed_limits(d)).expect("estrato admitido");
            let Method::Facets(hull) = &envelope.method else { panic!("esperava facetas") };
            let facet = &hull.facets[0];
            let middle: Vec<f64> = (0..d)
                .map(|k| {
                    let sum: f64 =
                        facet.vertices.iter().map(|&v| envelope.distinct_points[v][k]).sum();
                    sum / d as f64
                })
                .collect();
            assert_eq!(assert_agreement(&points, &middle), Membership::Boundary);
            for gap in [-1e-7, 9e-10, 1e-7] {
                let shifted: Vec<f64> =
                    middle.iter().zip(&facet.normal).map(|(x, n)| x + gap * n).collect();
                assert!((dot(&facet.normal, &shifted) - facet.offset - gap).abs() < 1e-12);
                let expected = match gap {
                    g if g < 0.0 => Membership::Interior,
                    g if g < 1e-9 => Membership::Boundary,
                    _ => Membership::Exterior,
                };
                assert_eq!(assert_agreement(&points, &shifted), expected);
            }
        }
    }
    assert!(seen.iter().all(|&count| count > 100), "amostra desequilibrada: {seen:?}");
}

#[test]
fn combinacao_convexa_e_dentro_e_alem_de_um_vertice_extremo_e_fora_em_seis_dimensoes() {
    let mut sequence = Sequence(6);
    let d = 6;
    let points: Vec<_> = (0..120).map(|_| sequence.point(d, -2.0, 2.0)).collect();
    for _ in 0..25 {
        let weights: Vec<f64> = points.iter().map(|_| sequence.next().powi(8)).collect();
        let total: f64 = weights.iter().sum();
        let inside: Vec<f64> = (0..d)
            .map(|k| points.iter().zip(&weights).map(|(p, w)| p[k] * w / total).sum())
            .collect();
        assert_eq!(decide(&points, &inside), Containment::Inside);

        // O ponto que maximiza uma direção é extremo; logo além dele, a direção separa.
        let direction = sequence.point(d, -1.0, 1.0);
        let extreme = points
            .iter()
            .max_by(|a, b| dot(&direction, a).total_cmp(&dot(&direction, b)))
            .expect("pontos");
        assert_eq!(decide(&points, extreme), Containment::Inside);
        let beyond: Vec<f64> = extreme.iter().zip(&direction).map(|(x, n)| x + 1e-6 * n).collect();
        assert_eq!(decide(&points, &beyond), Containment::Outside);
    }
}

/// Contagens (dormitórios, vagas) repetem valores e deixam muitos pontos na mesma face: o simplex
/// passa por pivôs degenerados, e toda resposta continua certificada.
#[test]
fn amostra_de_valores_inteiros_repetidos_tem_resposta_certificada() {
    let mut sequence = Sequence(2026);
    for d in [4, 5, 8] {
        let lattice = |sequence: &mut Sequence| -> Vec<f64> {
            sequence.point(d, 0.0, 4.0).iter().map(|x| x.floor()).collect()
        };
        let sample: Vec<_> = (0..300).map(|_| lattice(&mut sequence)).collect();
        let columns: Vec<Vec<f64>> =
            (0..d).map(|k| sample.iter().map(|p| p[k]).collect()).collect();
        let limits = sealed_limits(d);
        let scales = standardize(&columns, limits.tolerance).expect("padronização");
        let points: Vec<_> =
            sample.iter().map(|p| apply(p, &scales).expect("ponto padronizado")).collect();
        let envelope = envelope(&points, &limits).expect("estrato admitido");
        for point in points.iter().take(60) {
            assert_eq!(decide(&envelope.distinct_points, point), Containment::Inside);
        }
        let mut seen = [0usize; 2];
        for _ in 0..60 {
            let target = apply(&lattice(&mut sequence), &scales).expect("avaliando padronizado");
            let decision = decide(&envelope.distinct_points, &target);
            seen[usize::from(decision == Containment::Outside)] += 1;
        }
        assert!(seen.iter().all(|&count| count > 0), "{d}D desequilibrado: {seen:?}");
    }
}

/// Cauda pesada: poucos elementos concentram a escala e o resto da amostra fica quase num ponto.
#[test]
fn amostra_de_cauda_pesada_tem_resposta_certificada() {
    let mut sequence = Sequence(15);
    for (n, d) in [(300, 4), (300, 8), (1_000, 15)] {
        let sample: Vec<Vec<f64>> =
            (0..n).map(|_| (0..d).map(|_| (sequence.next() + 1e-3).powi(-3)).collect()).collect();
        let columns: Vec<Vec<f64>> =
            (0..d).map(|k| sample.iter().map(|p| p[k]).collect()).collect();
        let scales = standardize(&columns, 1e-9).expect("padronização");
        let points: Vec<_> =
            sample.iter().map(|p| apply(p, &scales).expect("ponto padronizado")).collect();
        for (index, point) in points.iter().take(40).enumerate() {
            assert_eq!(decide(&points, point), Containment::Inside, "{n} × {d}, elemento {index}");
            let next = &points[index + 1];
            let middle: Vec<f64> = point.iter().zip(next).map(|(x, y)| (x + y) / 2.0).collect();
            assert_eq!(decide(&points, &middle), Containment::Inside, "{n} × {d}, meio {index}");
        }
    }
}

#[test]
fn ordem_dos_pontos_nao_muda_a_pertenca() {
    let mut sequence = Sequence(14);
    let mut points: Vec<_> = (0..40).map(|_| sequence.point(5, -1.0, 1.0)).collect();
    let targets: Vec<_> = (0..20).map(|_| sequence.point(5, -0.8, 0.8)).collect();
    let decisions = |points: &[Vec<f64>]| -> Vec<Containment> {
        targets.iter().map(|target| decide(points, target)).collect()
    };
    let original = decisions(&points);
    assert!(original.contains(&Containment::Inside) && original.contains(&Containment::Outside));
    points.reverse();
    assert_eq!(decisions(&points), original);
    points.rotate_left(17);
    assert_eq!(decisions(&points), original);
}

#[test]
fn estrato_degenerado_em_quatro_dimensoes_e_indisponivel() {
    let limits = sealed_limits(4);
    // Quarta coordenada igual à soma das outras: posto afim 3.
    let mut sequence = Sequence(4);
    let flat: Vec<Vec<f64>> = (0..20)
        .map(|_| {
            let mut point = sequence.point(3, -1.0, 1.0);
            point.push(point.iter().sum());
            point
        })
        .collect();
    assert!(matches!(
        envelope(&flat, &limits),
        Err(Unavailable::AffineRank { rank: 3, required: 4 })
    ));
    let repeated: Vec<Vec<f64>> = (0..20).map(|i| unit(4, i % 4)).collect();
    assert!(matches!(
        envelope(&repeated, &limits),
        Err(Unavailable::InsufficientPoints { required: 5, available: 4 })
    ));
}

#[test]
fn pivos_esgotados_sao_indisponibilidade_salvo_com_certificado() {
    let simplex = standard_simplex(4);
    let mut limits = sealed_limits(4);
    limits.linear_programming.as_mut().expect("programação linear").maximum_pivots = 1;
    // Dentro, mas sem a combinação que o prova: nunca sai "fora".
    assert_eq!(contains(&simplex, &[0.2; 4], &limits), Err(Unavailable::NumericalLimit));
    // Os certificados já disponíveis bastam: o próprio elemento e um hiperplano que separa.
    assert_eq!(contains(&simplex, &unit(4, 2), &limits), Ok(Containment::Inside));
    assert_eq!(contains(&simplex, &[0.6; 4], &limits), Ok(Containment::Outside));
}

/// Medição de `docs/benchmarks/support-hull-linear-programming-2026-12-12.md`:
/// `cargo test --release -p aimob-engine --lib mede_a_programacao_linear -- --ignored --nocapture`.
#[test]
#[ignore = "medição sob pedido: cronometra a pertença em estratos grandes"]
fn mede_a_programacao_linear() {
    for (n, d) in [(400, 6), (1_000, 10), (6_400, 10), (6_400, 50)] {
        let mut sequence = Sequence(14_653);
        let points: Vec<_> = (0..n).map(|_| sequence.point(d, -1.7, 1.7)).collect();
        let limits = sealed_limits(d);
        let start = std::time::Instant::now();
        let envelope = envelope(&points, &limits).expect("estrato admitido");
        let admission = start.elapsed();
        for (name, spread) in [("centro", 0.1), ("meio", 0.8), ("borda", 1.6)] {
            let mut elapsed = Vec::new();
            let mut counts = [0usize; 3];
            for _ in 0..20 {
                let target = sequence.point(d, -spread, spread);
                let start = std::time::Instant::now();
                let decision = contains(&envelope.distinct_points, &target, &limits);
                elapsed.push(start.elapsed());
                counts[match decision {
                    Ok(Containment::Inside) => 0,
                    Ok(Containment::Outside) => 1,
                    Err(_) => 2,
                }] += 1;
            }
            elapsed.sort();
            println!(
                "{n} × {d} {name}: admissão {admission:?}, mediana {:?}, máximo {:?}, dentro/fora/indisponível {counts:?}",
                elapsed[elapsed.len() / 2],
                elapsed[elapsed.len() - 1],
            );
        }
    }
}
