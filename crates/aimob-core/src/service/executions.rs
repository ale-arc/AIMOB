//! Execução, selagem e leitura dos cálculos (métodos e fatores).

use super::*;
use crate::model_search::SearchObserver;
use crate::sealed_read::{RawExecution, naming_execution, seal, sealed_basis};
use std::ops::ControlFlow;

/// Explicit factor starts over the canonical preparation; each one is still sealed as `factors`.
enum FactorStart {
    Homogenization,
    SanitationPreview(crate::factor_sanitation_preview::Selection),
    MeanInterval(crate::factor_mean_interval::Selection),
}

impl<S: AppraisalStore, B: BlobStore> AppraisalService<S, B> {
    /// Projects the sealed dossier state for an exact revision and subject property.
    pub fn dossier_projection(&self, id: Uuid, revision: i32, subject_id: Uuid) -> Result<Value> {
        let document = self.load_sealed_document(id, revision)?;
        dossier::projection(&document, subject_id)
    }

    /// Projects the income schedule declared in an exact sealed revision; nothing is stored.
    pub fn income_schedule(
        &self,
        id: Uuid,
        revision: i32,
    ) -> Result<aimob_engine::financial::income::schedule::Projection> {
        let document = self.load_sealed_document(id, revision)?;
        crate::income_schedule::projection(&document)
    }

    /// Capitalizes the stabilized income declared in an exact sealed revision; nothing is stored.
    pub fn income_capitalization(
        &self,
        id: Uuid,
        revision: i32,
    ) -> Result<crate::income_capitalization::Valuation> {
        let document = self.load_sealed_document(id, revision)?;
        crate::income_capitalization::valuation(&document)
    }

    /// Discounts the income schedule and residual declared in an exact sealed revision; nothing
    /// is stored.
    pub fn income_dcf(&self, id: Uuid, revision: i32) -> Result<crate::income_dcf::Valuation> {
        let document = self.load_sealed_document(id, revision)?;
        crate::income_dcf::valuation(&document)
    }

    /// Solves the land value of the involutive method declared in an exact sealed revision;
    /// nothing is stored.
    pub fn involutive(&self, id: Uuid, revision: i32) -> Result<crate::involutive::Valuation> {
        let document = self.load_sealed_document(id, revision)?;
        crate::involutive::valuation(&document)
    }

    /// Compares the income scenarios declared in an exact sealed revision and assesses the
    /// choice, with the seals the scenario report transcribes; nothing is stored.
    pub fn income_scenarios(
        &self,
        id: Uuid,
        revision: i32,
    ) -> Result<crate::income_scenarios::ScenarioReport> {
        crate::income_scenarios::report(&self.sealed_revision(id, revision)?)
    }

    /// Renders the deterministic scenario report DOCX of an exact sealed revision.
    pub fn income_scenarios_docx(&self, id: Uuid, revision: i32) -> Result<Vec<u8>> {
        crate::income_scenarios::docx(&self.sealed_revision(id, revision)?)
    }

    /// Composes the improvement reproduction cost declared in an exact sealed revision; nothing
    /// is stored.
    pub fn cost_reproduction(
        &self,
        id: Uuid,
        revision: i32,
    ) -> Result<crate::cost_composition::Reproduction> {
        let document = self.load_sealed_document(id, revision)?;
        crate::cost_composition::reproduction(&document)
    }

    /// Deducts the improvement depreciation declared in an exact sealed revision and composes the
    /// reedition cost; nothing is stored.
    pub fn cost_reedition(
        &self,
        id: Uuid,
        revision: i32,
    ) -> Result<crate::cost_depreciation::Reedition> {
        let document = self.load_sealed_document(id, revision)?;
        crate::cost_depreciation::reedition(&document)
    }

    /// Renders the deterministic reedition cost memory DOCX of an exact sealed revision.
    pub fn cost_reedition_docx(&self, id: Uuid, revision: i32) -> Result<Vec<u8>> {
        crate::cost_depreciation::docx(&self.sealed_revision(id, revision)?)
    }

    /// Computes the evolutive scenarios declared in an exact sealed revision and assesses the
    /// choice, with the seals its report transcribes; nothing is stored.
    pub fn cost_evolutive(
        &self,
        id: Uuid,
        revision: i32,
    ) -> Result<crate::cost_evolutive::EvolutiveReport> {
        crate::cost_evolutive::report(&self.sealed_revision(id, revision)?)
    }

    /// Renders the deterministic evolutive report DOCX of an exact sealed revision.
    pub fn cost_evolutive_docx(&self, id: Uuid, revision: i32) -> Result<Vec<u8>> {
        crate::cost_evolutive::docx(&self.sealed_revision(id, revision)?)
    }

    /// Adopted decisions of every local appraisal that can be the internal land source of an
    /// evolutive case. A decision whose record diverges from its seal, or whose value is not a
    /// total in BRL, is not a land source and stays out; the source case keeps reporting it.
    ///
    /// The store selects by category before any seal is checked. That hides no incident: a
    /// decision altered to leave the selection diverges from its seal, so it would stay out anyway.
    pub fn land_decisions(&self) -> Result<Vec<crate::cost_evolutive::AdoptedDecision>> {
        let mut lands = Vec::new();
        for item in self.list_appraisals()? {
            let appraisal_id = item.appraisal_id();
            let category = crate::cost_evolutive::LAND_CATEGORY;
            for raw in self.store.list_decisions_of_category(appraisal_id, category)? {
                let land = raw
                    .verify()
                    .and_then(|decision| self.load_verified_decision(appraisal_id, decision.id))
                    .and_then(|verified| crate::cost_evolutive::adopted_land(&verified));
                lands.extend(land.ok());
            }
        }
        Ok(lands)
    }

    /// Compiles, executes directly against `aimob-engine`, and seals a local calculation run.
    pub fn run_method(
        &self,
        appraisal_id: Uuid,
        method: ExecutionMethod,
        expected_revision: i32,
    ) -> Result<Execution> {
        self.run(appraisal_id, method, expected_revision, None, &|_| ControlFlow::Continue(()))
    }

    /// Runs the model search under an observer that sees each candidate and may stop the run.
    /// A stopped search returns `CoreError::Cancelled` and writes nothing: no execution, no
    /// seal, and the appraisal revision is untouched.
    pub fn run_model_search(
        &self,
        appraisal_id: Uuid,
        expected_revision: i32,
        observer: SearchObserver<'_>,
    ) -> Result<Execution> {
        self.run(appraisal_id, ExecutionMethod::ModelSearch, expected_revision, None, observer)
    }

    /// Runs the limited additive homogenization (F2) over the canonical factor preparation.
    /// It is an explicit start: the plain factors run keeps producing the preparation alone.
    pub fn run_factor_homogenization(
        &self,
        appraisal_id: Uuid,
        expected_revision: i32,
    ) -> Result<Execution> {
        self.run(
            appraisal_id,
            ExecutionMethod::Factors,
            expected_revision,
            Some(FactorStart::Homogenization),
            &|_| ControlFlow::Continue(()),
        )
    }

    /// Runs the read-only Chauvenet preview (F3) over the current homogenization, under the
    /// contract and criterion the professional names. The sample is never changed.
    pub fn run_factor_sanitation_preview(
        &self,
        appraisal_id: Uuid,
        expected_revision: i32,
        selection: crate::factor_sanitation_preview::Selection,
    ) -> Result<Execution> {
        self.run(
            appraisal_id,
            ExecutionMethod::Factors,
            expected_revision,
            Some(FactorStart::SanitationPreview(selection)),
            &|_| ControlFlow::Continue(()),
        )
    }

    /// Explicitly starts the IC80 candidate under the named contract and family. The interval
    /// is mathematical evidence over the current homogenization; it is never adoptable.
    pub fn run_factor_mean_interval(
        &self,
        appraisal_id: Uuid,
        expected_revision: i32,
        selection: crate::factor_mean_interval::Selection,
    ) -> Result<Execution> {
        self.run(
            appraisal_id,
            ExecutionMethod::Factors,
            expected_revision,
            Some(FactorStart::MeanInterval(selection)),
            &|_| ControlFlow::Continue(()),
        )
    }

    fn run(
        &self,
        appraisal_id: Uuid,
        method: ExecutionMethod,
        expected_revision: i32,
        factor_start: Option<FactorStart>,
        observer: SearchObserver<'_>,
    ) -> Result<Execution> {
        let appraisal = self.get_appraisal(appraisal_id)?;
        if appraisal.revision != expected_revision {
            return Err(CoreError::conflict("Confirme a revisão atual antes de executar."));
        }
        self.validate_evidence_references(appraisal_id, appraisal.revision, &appraisal.document)?;

        let searched =
            method == ExecutionMethod::Regression && self.searched_same_sample(&appraisal)?;
        let command = if let Some(start) = factor_start {
            if appraisal.document.factor_preparation.is_none() {
                return Err(CoreError::invalid(
                    "A homogeneização exige a preparação de fatores sobre a amostra auditada.",
                ));
            }
            let sources = self.resolved_factor_sources(appraisal_id, &appraisal.document)?;
            match start {
                FactorStart::Homogenization => {
                    crate::factor_homogenization::prepare(&appraisal.document, &sources)?
                }
                FactorStart::SanitationPreview(selection) => {
                    crate::factor_sanitation_preview::prepare(
                        &appraisal.document,
                        &sources,
                        &selection,
                    )?
                }
                FactorStart::MeanInterval(selection) => {
                    let facts = self.sealed_factor_facts(appraisal_id)?;
                    let sanitation =
                        crate::factor_mean_interval::sanitation(&appraisal, &facts, |revision| {
                            self.load_sealed_document(appraisal_id, revision)
                        })?;
                    crate::factor_mean_interval::prepare(
                        &appraisal, &sources, &facts, sanitation, &selection,
                    )?
                }
            }
        } else if method == ExecutionMethod::Factors
            && appraisal.document.factor_preparation.is_some()
        {
            let sources = self.resolved_factor_sources(appraisal_id, &appraisal.document)?;
            crate::factor_preparation::prepare(&appraisal.document, &sources)?
        } else {
            crate::methods::prepare_with_history(&appraisal.document, method, searched)?
        };
        let input_wire = command.clone().into_wire();
        let document_wire = serde_json::to_value(&appraisal.document)?;
        let mut snapshot = json!({
            "appraisalId": appraisal_id,
            "revision": appraisal.revision,
            "document": document_wire,
        });
        if let Some(derived) = variables::derived_columns(&appraisal.document) {
            snapshot["derivedColumns"] = derived;
        }
        let input_hash =
            seal(&input_wire).map_err(|_| CoreError::invalid("Entrada não canonicalizável."))?;
        let snapshot_hash =
            seal(&snapshot).map_err(|_| CoreError::invalid("Snapshot não canonicalizável."))?;
        let created_at = crate::calendar::now_rfc3339();

        let (status, result, result_hash, error) = match command.execute_observed(observer) {
            Ok(recognized) => {
                let wire = recognized.into_wire();
                let hash = seal(&wire)?;
                (ExecutionStatus::Completed, Some(wire), Some(hash), None)
            }
            Err(aimob_engine::EngineError::Cancelled) => return Err(CoreError::Cancelled),
            Err(err) => (ExecutionStatus::Failed, None, None, Some(err.to_string())),
        };
        let completed_at = Some(crate::calendar::now_rfc3339());
        let record = NewExecutionRecord {
            id: Uuid::new_v4(),
            appraisal_id,
            revision: appraisal.revision,
            method,
            input: input_wire,
            snapshot,
            input_hash,
            snapshot_hash,
            engine_version: ENGINE_VERSION.to_string(),
            status,
            result,
            result_hash,
            error,
            created_at,
            completed_at,
        };
        let execution = self.store.insert_execution(&record)?.verify()?;
        Ok(variables::annotate(execution, &appraisal.document))
    }

    /// Whether a completed model search of this appraisal already explored the current sample,
    /// read from the frozen calculation of each search so the sealed snapshot decides it.
    fn searched_same_sample(&self, appraisal: &Appraisal) -> Result<bool> {
        let mut searched = Vec::new();
        for execution in self.sealed_executions(appraisal.id)? {
            if execution.method == ExecutionMethod::ModelSearch
                && execution.status == ExecutionStatus::Completed
            {
                let frozen = self.named_frozen_calculation(&execution)?;
                searched.push(frozen.snapshot["document"].clone());
            }
        }
        Ok(crate::inference::searched_same_sample(&appraisal.document, &searched))
    }

    /// The executions of an appraisal through the sealed read, without the derived annotations:
    /// any tampered result refuses them all, naming the divergent execution, because what reads
    /// them derives a rule from the set.
    pub(crate) fn sealed_executions(&self, appraisal_id: Uuid) -> Result<Vec<Execution>> {
        let raws = self.store.list_executions(appraisal_id)?;
        raws.into_iter().map(RawExecution::verify_named).collect()
    }

    /// Lists executions for an appraisal. An execution `get_execution` would refuse, for its own
    /// result or for the revision it ran over, is listed as an integrity incident; the others stay
    /// available.
    pub fn list_executions(&self, appraisal_id: Uuid) -> Result<Vec<SealedListItem<Execution>>> {
        let mut documents = BTreeMap::new();
        self.store
            .list_executions(appraisal_id)?
            .into_iter()
            .map(|raw| raw.verify_listed(|execution| self.annotated(execution, &mut documents)))
            .collect()
    }

    /// Loads a single execution record and verifies its sealed result hash if completed.
    pub fn get_execution(&self, execution_id: Uuid) -> Result<Execution> {
        let execution = self.store.get_execution(execution_id)?.verify()?;
        self.annotated(execution, &mut BTreeMap::new())
    }

    /// The execution with the annotations derived from the sealed revision it ran over.
    /// `documents` keeps the revisions already read, so a list confers each one once.
    fn annotated(
        &self,
        execution: Execution,
        documents: &mut BTreeMap<i32, Document>,
    ) -> Result<Execution> {
        if !variables::estimates_subjects(&execution) {
            return Ok(execution);
        }
        let document = match documents.entry(execution.revision) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let revision =
                    self.load_sealed_document(execution.appraisal_id, execution.revision);
                let divergent = "A revisão da execução não confere com o registro.";
                entry.insert(sealed_basis(divergent, revision)?)
            }
        };
        Ok(variables::annotate(execution, document))
    }

    /// Published frozen read: the sealed read of the execution with its input, snapshot and
    /// result checked against their seals. The only way the service reaches a stored payload.
    pub fn frozen_calculation(&self, execution_id: Uuid) -> Result<FrozenCalculation> {
        self.store.get_execution_with_payload(execution_id)?.verify()
    }

    /// The frozen calculation of one execution of a set: a refusal names the divergent one.
    pub(super) fn named_frozen_calculation(
        &self,
        execution: &Execution,
    ) -> Result<FrozenCalculation> {
        naming_execution(execution.id, execution.method, self.frozen_calculation(execution.id))
    }

    /// Read-only documentary plan of a sealed IC80 execution; never stored, never adoptable.
    pub fn factor_documentary_framing(&self, execution_id: Uuid) -> Result<Value> {
        crate::factor_documentary_framing::project(&self.frozen_calculation(execution_id)?)
    }

    /// Read-only candidate magnitudes of a sealed IC80 execution in its frozen reference.
    pub fn factor_value_conversion(&self, execution_id: Uuid) -> Result<Value> {
        crate::factor_value_conversion::project(&self.frozen_calculation(execution_id)?)
    }

    /// Computes the on-demand response curve of a sealed regression for one subject and variable.
    /// The curve is a reading of the frozen input: it neither changes nor enters the result hash.
    pub fn response_curve(
        &self,
        execution_id: Uuid,
        subject_id: Uuid,
        variable: &str,
    ) -> Result<Value> {
        let frozen = self.frozen_calculation(execution_id)?;
        model_behavior::response_curve(&frozen, subject_id, variable)
    }
}
