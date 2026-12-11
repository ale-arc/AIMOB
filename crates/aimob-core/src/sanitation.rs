//! Invariante de atualidade da exclusão assistida.
//!
//! Uma exclusão que declara origem em sugestão de saneamento só é aceita se a execução de
//! origem pertence ao caso, examinou aquele elemento e viu exatamente a amostra ativa da
//! revisão que está sendo alterada. Sugestão obsoleta é inaplicável, com ou sem confirmação.

use crate::models::{ExecutionMethod, ExecutionStatus};
use crate::{
    CoreError, Result,
    domain::{Comparable, Document, SanitationOrigin},
    models::Execution,
};
use uuid::Uuid;

/// Valida cada origem nova ou alterada contra a revisão anterior e a execução declarada.
pub fn validate_new_origins(
    appraisal_id: Uuid,
    previous: &Document,
    next: &Document,
    execution: impl Fn(Uuid) -> Result<Execution>,
) -> Result<()> {
    let current_hash = previous.active_sample_hash();
    for comparable in &next.sample {
        let Some(origin) = &comparable.sanitation else { continue };
        let unchanged = previous
            .sample
            .iter()
            .find(|before| before.id == comparable.id)
            .is_some_and(|before| before.sanitation.as_ref() == Some(origin));
        if unchanged {
            continue;
        }
        if origin.sample_hash != current_hash {
            return Err(CoreError::invalid(format!(
                "Sugestão obsoleta para o elemento {}: a amostra mudou desde a execução que a produziu. Reexecute a regressão.",
                comparable.id
            )));
        }
        validate_against_execution(
            appraisal_id,
            comparable,
            origin,
            &execution(origin.execution_id)?,
        )?;
    }
    Ok(())
}

fn validate_against_execution(
    appraisal_id: Uuid,
    comparable: &Comparable,
    origin: &SanitationOrigin,
    execution: &Execution,
) -> Result<()> {
    let result = execution.result.as_ref().filter(|_| {
        execution.appraisal_id == appraisal_id
            && execution.method == ExecutionMethod::Regression
            && execution.status == ExecutionStatus::Completed
    });
    let examined = result.is_some_and(|result| {
        result["sanitation_suggestions"]["sample_hash"] == origin.sample_hash.as_str()
            && result["observations"].as_array().is_some_and(|rows| {
                rows.iter().any(|row| row["element_id"] == comparable.id.as_str())
            })
    });
    if !examined {
        return Err(CoreError::invalid(format!(
            "A execução de origem não examinou o elemento {} nesta amostra.",
            comparable.id
        )));
    }
    Ok(())
}
