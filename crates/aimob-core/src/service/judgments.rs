//! Revisão de enquadramento, base de adoção, decisões e estado de conclusão.

use super::*;
use crate::sealed_read::{RawDecision, RawFramingReview};

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Records an immutable professional framing review anchored to a frozen regression execution
    /// or to a frozen factor IC80.
    pub fn record_framing_review(
        &self,
        appraisal_id: Uuid,
        input: framing::ReviewInput,
    ) -> Result<FramingReview> {
        let frozen = self.frozen_calculation(input.execution_id)?;
        let factors = frozen.recognized.factor_mean_interval_profile().is_some();
        if frozen.execution.appraisal_id != appraisal_id
            || !(factors || frozen.execution.method == ExecutionMethod::Regression)
        {
            return Err(CoreError::invalid(
                "Selecione regressão ou IC80 de fatores desta avaliação.",
            ));
        }
        if frozen.execution.result_hash.as_deref() != Some(&input.result_hash)
            || frozen.execution.snapshot_hash != input.snapshot_hash
        {
            return Err(CoreError::conflict("Execução divergente; confira novamente."));
        }
        self.validate_evidence_references(
            appraisal_id,
            frozen.execution.revision,
            &frozen.document,
        )?;
        if let Some(source_id) = input.source_review_id {
            // Só a origem é lida: outro enquadramento divergente do caso não impede a cópia.
            let source = match self.store.get_framing_review(source_id) {
                Ok(raw) => Some(raw.verify()?),
                Err(CoreError::NotFound(_)) => None,
                Err(error) => return Err(error),
            };
            framing::validate_source_review(&input, appraisal_id, factors, source.as_ref())?;
        }
        let local_profile = self.store.get_local_profile()?;
        let recorded_at = crate::calendar::now_rfc3339();
        let (document, hash) = if factors {
            factor_framing::build_review_document(&input, &frozen, &recorded_at, &local_profile)?
        } else {
            let request: aimob_engine::RegressionRequest = serde_json::from_value(frozen.input)?;
            let profile =
                aimob_engine::linear::framing::profile(&request).map_err(CoreError::invalid)?;
            framing::build_review_document(
                &input,
                &frozen.document,
                &frozen.recognized.into_wire(),
                &profile,
                frozen.execution.revision,
                &recorded_at,
                &local_profile,
            )?
        };
        let review = FramingReview {
            id: Uuid::new_v4(),
            appraisal_id,
            execution_id: frozen.execution.id,
            subject_id: input.subject_id,
            hash,
            document,
            created_at: recorded_at,
        };
        self.store.insert_framing_review(&review)?.verify()
    }

    /// Lists the framing reviews of an appraisal: a review that diverges from its seal is listed
    /// as an integrity incident and the others stay available.
    pub fn list_framing_reviews(
        &self,
        appraisal_id: Uuid,
    ) -> Result<Vec<SealedListItem<FramingReview>>> {
        let raws = self.store.list_framing_reviews(appraisal_id)?;
        raws.into_iter().map(RawFramingReview::verify_listed).collect()
    }

    /// Framing reviews as the basis of another act: one divergent review refuses them all.
    fn sealed_framing_reviews(&self, appraisal_id: Uuid) -> Result<Vec<FramingReview>> {
        let raws = self.store.list_framing_reviews(appraisal_id)?;
        raws.into_iter().map(RawFramingReview::verify).collect()
    }

    /// Framing reviews recorded over this exact calculation and subject, newest first.
    pub(crate) fn bound_framing_reviews(
        &self,
        frozen: &FrozenCalculation,
        subject_id: Uuid,
    ) -> Result<Vec<FramingReview>> {
        let appraisal_id = frozen.execution.appraisal_id;
        let mut reviews = self.sealed_framing_reviews(appraisal_id)?;
        reviews.retain(|review| {
            require_review_binding(review, appraisal_id, frozen, subject_id).is_ok()
        });
        Ok(reviews)
    }

    /// Reads the adoption basis of a completed execution for one subject. It only reads: the
    /// adoption itself stays an explicit `record_decision`.
    pub fn adoption_basis(
        &self,
        appraisal_id: Uuid,
        execution_id: Uuid,
        subject_id: Uuid,
    ) -> Result<adoption::AdoptionView> {
        let frozen = self.frozen_calculation(execution_id)?;
        if frozen.execution.appraisal_id != appraisal_id
            || frozen.execution.status != ExecutionStatus::Completed
        {
            return Err(CoreError::invalid("Selecione resultado concluído desta avaliação."));
        }
        adoption::view(&frozen, subject_id)
    }

    /// Records an immutable professional value adoption decision over a frozen calculation.
    pub fn record_decision(
        &self,
        appraisal_id: Uuid,
        input: decisions::DecisionInput,
    ) -> Result<Decision> {
        let frozen = self.frozen_calculation(input.execution_id)?;
        self.require_published_result(appraisal_id, &frozen)?;
        let framing_review = if let Some(review_id) = input.framing_review_id {
            let review = self.store.get_framing_review(review_id)?.verify()?;
            require_review_binding(&review, appraisal_id, &frozen, input.subject_id)?;
            Some(review)
        } else {
            None
        };
        let local_profile = self.store.get_local_profile()?;
        let (document, hash) = decisions::build_decision_document(
            &input,
            &frozen,
            framing_review.as_ref(),
            &local_profile,
        )?;
        let decision = Decision {
            id: Uuid::new_v4(),
            appraisal_id,
            execution_id: frozen.execution.id,
            subject_id: input.subject_id,
            hash,
            document,
            created_at: crate::calendar::now_rfc3339(),
        };
        self.store.insert_decision(&decision)?.verify()
    }

    /// Conclusion state of the appraisal: for every completed execution × subject, whether a value
    /// can be adopted, under which bound professional judgment, and the decisions already
    /// recorded. Derived on each read from the same guards `record_decision` applies; the guards
    /// that depend on the typed value and justification are left to the decision itself.
    pub fn conclusion_state(&self, appraisal_id: Uuid) -> Result<conclusion::ConclusionState> {
        self.get_appraisal(appraisal_id)?;
        let reviews = self.sealed_framing_reviews(appraisal_id)?;
        let decisions = self.sealed_decisions(appraisal_id)?;
        let mut executions = Vec::new();
        for execution in self.sealed_executions(appraisal_id)? {
            if execution.status != ExecutionStatus::Completed {
                continue;
            }
            let frozen = self.named_frozen_calculation(&execution)?;
            let published =
                conclusion::refusal(self.require_published_result(appraisal_id, &frozen))?;
            let subjects = frozen
                .document
                .subjects
                .iter()
                .map(|subject| {
                    conclusion::subject_conclusion(
                        &frozen,
                        subject.id,
                        published.as_deref(),
                        &reviews,
                        &decisions,
                        |review| require_review_binding(review, appraisal_id, &frozen, subject.id),
                    )
                })
                .collect::<Result<_>>()?;
            executions.push(conclusion::ExecutionConclusion {
                execution_id: frozen.execution.id,
                method: frozen.execution.method,
                revision: frozen.execution.revision,
                subjects,
            });
        }
        Ok(conclusion::ConclusionState { executions })
    }

    /// The execution is a completed result of this appraisal whose evidence still resolves.
    fn require_published_result(
        &self,
        appraisal_id: Uuid,
        frozen: &FrozenCalculation,
    ) -> Result<()> {
        if frozen.execution.appraisal_id != appraisal_id
            || frozen.execution.status != ExecutionStatus::Completed
        {
            return Err(CoreError::invalid("Selecione resultado concluído desta avaliação."));
        }
        self.validate_evidence_references(appraisal_id, frozen.execution.revision, &frozen.document)
    }

    /// Lists the decisions of an appraisal: a decision that diverges from its seal is listed as an
    /// integrity incident and the others stay available.
    pub fn list_decisions(&self, appraisal_id: Uuid) -> Result<Vec<SealedListItem<Decision>>> {
        let raws = self.store.list_decisions(appraisal_id)?;
        raws.into_iter().map(RawDecision::verify_listed).collect()
    }

    /// Decisions as the basis of a conclusion: one divergent decision refuses them all.
    pub(crate) fn sealed_decisions(&self, appraisal_id: Uuid) -> Result<Vec<Decision>> {
        let raws = self.store.list_decisions(appraisal_id)?;
        raws.into_iter().map(RawDecision::verify).collect()
    }

    pub(super) fn load_verified_decision(
        &self,
        appraisal_id: Uuid,
        decision_id: Uuid,
    ) -> Result<VerifiedDecision> {
        let decision = self.store.get_decision(decision_id)?.verify()?;
        let frozen = self.frozen_calculation(decision.execution_id)?;
        decisions::verify_decision_against_frozen(decision, appraisal_id, frozen)
    }
}

/// The professional judgment was recorded over this exact result, snapshot, profile and subject.
fn require_review_binding(
    review: &FramingReview,
    appraisal_id: Uuid,
    frozen: &FrozenCalculation,
    subject_id: Uuid,
) -> Result<()> {
    let result_hash = frozen
        .execution
        .result_hash
        .as_deref()
        .ok_or_else(|| CoreError::invalid("Resultado sem selo."))?;
    // The factor IC80 names its profile in the sealed result; the regression, in the input.
    let profile = frozen
        .recognized
        .factor_mean_interval_profile()
        .unwrap_or(&frozen.input["profile_document"]);
    framing::verify_review_binding(
        review,
        appraisal_id,
        frozen.execution.id,
        subject_id,
        result_hash,
        &frozen.execution.snapshot_hash,
        profile["profileHash"].as_str(),
    )
}
