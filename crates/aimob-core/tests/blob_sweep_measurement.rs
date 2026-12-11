//! Measures the orphan sweep (ADR 0046) on a large local database: it reads every text column
//! of every table on each appraisal deletion. Ignored by default; run it in release with
//!
//! `cargo test --release -p aimob-core --test integration blob_sweep_measurement -- --ignored --nocapture`
//!
//! `AIMOB_SWEEP_APPRAISALS` (default 1000) and `AIMOB_SWEEP_REVISIONS` (default 10) size it.

use aimob_core::{
    AppraisalService, AttachEvidenceInput, LocalFsBlobStore, SqliteStore, domain::Document,
};
use serde_json::json;
use std::time::{Duration, Instant};
use uuid::Uuid;

const SAMPLE_SIZE: usize = 150;
const EVIDENCE_PER_APPRAISAL: usize = 3;

fn env_count(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn document(subject_id: Uuid, seed: usize) -> Document {
    let sample: Vec<_> = (0..SAMPLE_SIZE)
        .map(|i| {
            json!({
                "id": format!("E-{i}"),
                "values": {
                    "area": 40.0 + ((i * 7 + seed) % 160) as f64,
                    "unit_price": 5000.0 + ((i * 13 + seed) % 4000) as f64
                },
                "excluded": false,
                "justification": "",
                "source": format!("Anúncio do portal, contato do corretor {i}, consulta em campo")
            })
        })
        .collect();
    serde_json::from_value(json!({
        "title": format!("Apartamento {seed}"),
        "purpose": "Determinação de valor de mercado",
        "objective": "Avaliação de imóvel urbano",
        "baseDate": "2026-11-21",
        "dependent": {
            "key": "unit_price",
            "label": "Valor unitário",
            "unit": "R$/m²",
            "representation": "quantitative"
        },
        "variables": [
            { "key": "area", "label": "Área privativa", "unit": "m²", "representation": "quantitative" }
        ],
        "subjects": [
            { "id": subject_id, "designation": "Unidade 302", "values": { "area": 85.0 } }
        ],
        "sample": sample,
        "independentVariables": ["area"],
        "transformations": { "area": "identity" },
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null
    }))
    .expect("valid document")
}

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort();
    samples[samples.len() / 2]
}

#[test]
#[ignore = "medição sob pedido: monta um banco grande e cronometra a varredura"]
fn sweep_on_a_large_database() {
    let appraisals = env_count("AIMOB_SWEEP_APPRAISALS", 1000);
    let revisions = env_count("AIMOB_SWEEP_REVISIONS", 10);
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("aimob.db");
    let service = AppraisalService::new(
        SqliteStore::open(&db_path).expect("sqlite"),
        LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs"),
    );

    let build = Instant::now();
    let mut ids = Vec::with_capacity(appraisals);
    for a in 0..appraisals {
        let subject = Uuid::new_v4();
        let mut current = service.create_appraisal(document(subject, a)).expect("create");
        for e in 0..EVIDENCE_PER_APPRAISAL {
            service
                .attach_evidence(
                    current.id,
                    AttachEvidenceInput {
                        expected_revision: current.revision,
                        subject_ids: vec![subject],
                        origin: "Fotografia de fachada".into(),
                        original_name: format!("foto-{e}.png"),
                        media_type: "image/png".into(),
                        bytes: [&b"\x89PNG\r\n\x1a\n"[..], format!("foto-{a}-{e}").as_bytes()]
                            .concat(),
                    },
                )
                .expect("attach");
            current = service.get_appraisal(current.id).expect("reload");
        }
        for r in 0..revisions.saturating_sub(1 + EVIDENCE_PER_APPRAISAL) {
            let mut next = current.document.clone();
            next.title = format!("Apartamento {a} rev {r}");
            current = service
                .update_appraisal(current.id, current.revision, next, "Ajuste da amostra.")
                .expect("update");
        }
        ids.push(current.id);
    }
    let build = build.elapsed();
    let db_bytes: u64 = ["aimob.db", "aimob.db-wal"]
        .iter()
        .filter_map(|name| std::fs::metadata(dir.path().join(name)).ok())
        .map(|m| m.len())
        .sum();

    let sweeps: Vec<_> = (0..5)
        .map(|_| {
            let start = Instant::now();
            assert_eq!(service.sweep_orphan_blobs().expect("sweep"), 0);
            start.elapsed()
        })
        .collect();
    let deletions: Vec<_> = ids
        .iter()
        .take(5)
        .map(|id| {
            let start = Instant::now();
            service.delete_appraisal(*id).expect("delete");
            service.wait_for_orphan_sweep();
            start.elapsed()
        })
        .collect();

    println!(
        "avaliações={appraisals} revisões/avaliação={revisions} evidências={} \
         banco={:.1} MiB montagem={:.1?}",
        appraisals * EVIDENCE_PER_APPRAISAL,
        db_bytes as f64 / (1024.0 * 1024.0),
        build,
    );
    println!("varredura: mediana={:.1?} todas={sweeps:.1?}", median(sweeps.clone()));
    println!(
        "exclusão com varredura: mediana={:.1?} todas={deletions:.1?}",
        median(deletions.clone())
    );
}
