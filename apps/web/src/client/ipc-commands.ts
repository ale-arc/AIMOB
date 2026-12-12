import { Schema } from 'effect';
import {
  costImportRequestSchema,
  factorAdoptionIntentSchema,
  factorMeanIntervalSelection,
  factorSampleJudgmentCommandSchema,
  factorSanitationPreviewSelection,
  factorSourceDocumentSchema,
  runtimeDocumentSchema,
  runtimeSampleImportDecisionSchema,
  runtimeSampleImportInputSchema,
} from '@aimob/contracts';
import {
  type clientSchemas,
  createFactorSourceInputSchema,
  decisionInputSchema,
  executionMethodSchema,
  framingReviewInputSchema,
  localProfileInputSchema,
  pdfConverterKindSchema,
  reportKindSchema,
  periodicBackupPreferencesSchema,
  updatePreferencesSchema,
  uploadEvidenceInputSchema,
} from './types';

/**
 * Every Tauri command the client calls: the arguments it sends to `invoke` and the `clientSchemas`
 * key that decodes the answer. The `TauriClient` takes both from here, and the wire contract test
 * (`wire-fixtures.test.ts`) decodes the core's fixtures of each command with them, so a parameter
 * or field renamed on one side only fails before it reaches the webview.
 */

const uuid = Schema.String.check(Schema.isUUID());
const revision = Schema.Int;
const optionalPath = Schema.NullOr(Schema.String);

/** Canonical JSON with sorted keys: equal values print equal. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value && typeof value === 'object') {
    const entries = Object.entries(value).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
    return `{${entries.map(([key, item]) => `${JSON.stringify(key)}:${canonical(item)}`).join(',')}}`;
  }
  return JSON.stringify(value);
}

/** A protocol constant the client sends as is; anything else, even one extra field, is drift. */
function exactly<const T>(constant: T) {
  const expected = canonical(constant);
  return Schema.declare((input: unknown): input is T => canonical(input) === expected);
}

/** The webview serializes a `Channel` argument as `__CHANNEL__:<id>`; the client passes the object. */
const channel = Schema.declare(
  (input: unknown): input is unknown =>
    typeof input !== 'string' || /^__CHANNEL__:\d+$/.test(input),
);

const none = Schema.Struct({});
const byAppraisal = Schema.Struct({ appraisalId: uuid });
const byExecution = Schema.Struct({ executionId: uuid });
const byReport = Schema.Struct({ reportId: uuid });
const reportRequest = Schema.Struct({
  appraisalId: uuid,
  decisionId: uuid,
  reportKind: reportKindSchema,
});
const sampleImport = {
  appraisalId: uuid,
  expectedRevision: revision,
  input: runtimeSampleImportInputSchema,
  decisions: Schema.Array(runtimeSampleImportDecisionSchema),
  justification: Schema.String,
};

type ResponseKey = keyof typeof clientSchemas;

function command<const A extends Schema.Top, const R extends ResponseKey>(args: A, response: R) {
  return { args, response };
}

export const ipcCommands = {
  get_app_info: command(none, 'appInfo'),
  get_local_profile: command(none, 'localProfile'),
  save_local_profile: command(Schema.Struct({ input: localProfileInputSchema }), 'localProfile'),

  list_appraisals: command(none, 'appraisals'),
  get_appraisal: command(byAppraisal, 'appraisal'),
  create_appraisal: command(Schema.Struct({ document: runtimeDocumentSchema }), 'appraisal'),
  update_appraisal: command(
    Schema.Struct({
      appraisalId: uuid,
      expectedRevision: revision,
      document: runtimeDocumentSchema,
      justification: Schema.String,
    }),
    'appraisal',
  ),
  appraisal_deletion_impact: command(byAppraisal, 'appraisalDeletionImpact'),
  delete_appraisal: command(byAppraisal, 'unit'),
  list_appraisal_history: command(byAppraisal, 'history'),

  preview_sample_import: command(Schema.Struct(sampleImport), 'sampleImportPreview'),
  confirm_sample_import: command(
    Schema.Struct({ ...sampleImport, previewHash: Schema.String }),
    'appraisal',
  ),
  read_workbook: command(Schema.Struct({ bytes: Schema.Array(Schema.Int) }), 'workbook'),
  find_import_mapping: command(
    Schema.Struct({ headers: Schema.Array(Schema.String) }),
    'importMapping',
  ),
  delete_import_mapping: command(Schema.Struct({ signature: Schema.String }), 'unit'),

  list_factor_sources: command(none, 'factorSources'),
  create_factor_source: command(
    Schema.Struct({ input: createFactorSourceInputSchema }),
    'factorSource',
  ),
  add_factor_source_version: command(
    Schema.Struct({
      id: uuid,
      input: Schema.Struct({ expectedVersion: Schema.Int, document: factorSourceDocumentSchema }),
    }),
    'factorSourceVersion',
  ),
  withdraw_factor_source: command(
    Schema.Struct({ id: uuid, justification: Schema.String }),
    'factorSourceWithdrawal',
  ),

  upload_evidence: command(Schema.Struct({ input: uploadEvidenceInputSchema }), 'evidence'),
  open_evidence: command(
    Schema.Struct({ appraisalId: uuid, revision, subjectId: uuid, evidenceId: uuid }),
    'openedFile',
  ),

  run_method: command(
    Schema.Struct({ appraisalId: uuid, method: executionMethodSchema, expectedRevision: revision }),
    'execution',
  ),
  run_model_search: command(
    Schema.Struct({ appraisalId: uuid, expectedRevision: revision, onProgress: channel }),
    'execution',
  ),
  cancel_execution: command(byAppraisal, 'cancelled'),
  run_factor_homogenization: command(
    Schema.Struct({ appraisalId: uuid, expectedRevision: revision }),
    'execution',
  ),
  run_factor_sanitation_preview: command(
    Schema.Struct({
      appraisalId: uuid,
      expectedRevision: revision,
      selection: exactly(factorSanitationPreviewSelection),
    }),
    'execution',
  ),
  run_factor_mean_interval: command(
    Schema.Struct({
      appraisalId: uuid,
      expectedRevision: revision,
      selection: exactly(factorMeanIntervalSelection),
    }),
    'execution',
  ),
  factor_professional_declaration: command(none, 'factorProfessionalDeclaration'),
  confirm_factor_sample_judgments: command(
    Schema.Struct({ appraisalId: uuid, command: factorSampleJudgmentCommandSchema }),
    'factorSampleOutcome',
  ),
  list_factor_sample_acts: command(byAppraisal, 'factorSampleActs'),
  list_executions: command(byAppraisal, 'executions'),
  response_curve: command(
    Schema.Struct({ executionId: uuid, subjectId: uuid, variable: Schema.String }),
    'responseCurve',
  ),
  factor_documentary_framing: command(byExecution, 'factorDocumentaryFraming'),
  factor_value_conversion: command(byExecution, 'factorValueConversion'),
  income_schedule: command(
    Schema.Struct({ appraisalId: uuid, revision }),
    'incomeSchedule',
  ),
  income_capitalization: command(
    Schema.Struct({ appraisalId: uuid, revision }),
    'incomeCapitalization',
  ),
  income_dcf: command(Schema.Struct({ appraisalId: uuid, revision }), 'incomeDcf'),
  involutive: command(Schema.Struct({ appraisalId: uuid, revision }), 'involutive'),
  income_scenarios: command(Schema.Struct({ appraisalId: uuid, revision }), 'incomeScenarios'),
  export_income_scenarios_docx: command(
    Schema.Struct({ appraisalId: uuid, revision, destinationPath: optionalPath }),
    'exportReportResult',
  ),
  cost_reproduction: command(Schema.Struct({ appraisalId: uuid, revision }), 'costReproduction'),
  cost_reedition: command(Schema.Struct({ appraisalId: uuid, revision }), 'costReedition'),
  export_cost_reedition_docx: command(
    Schema.Struct({ appraisalId: uuid, revision, destinationPath: optionalPath }),
    'exportReportResult',
  ),
  cost_evolutive: command(Schema.Struct({ appraisalId: uuid, revision }), 'costEvolutive'),
  export_cost_evolutive_docx: command(
    Schema.Struct({ appraisalId: uuid, revision, destinationPath: optionalPath }),
    'exportReportResult',
  ),
  list_land_decisions: command(none, 'landDecisions'),
  preview_cost_source_import: command(
    Schema.Struct({ request: costImportRequestSchema }),
    'costImportPreview',
  ),

  generate_factor_document: command(
    Schema.Struct({ executionId: uuid, subjectId: uuid, idempotencyKey: Schema.String }),
    'factorDocument',
  ),
  list_factor_documents: command(byAppraisal, 'factorDocuments'),
  factor_document_readiness: command(
    Schema.Struct({ documentId: uuid }),
    'factorDocumentReadiness',
  ),
  export_factor_document_docx: command(
    Schema.Struct({ documentId: uuid, destinationPath: optionalPath }),
    'exportReportResult',
  ),
  factor_adoption_domain: command(
    Schema.Struct({ appraisalId: uuid, intent: factorAdoptionIntentSchema }),
    'factorAdoptionDomain',
  ),

  list_framing_reviews: command(byAppraisal, 'framingReviews'),
  record_framing_review: command(
    Schema.Struct({ appraisalId: uuid, input: framingReviewInputSchema }),
    'framingReview',
  ),
  list_decisions: command(byAppraisal, 'decisions'),
  adoption_basis: command(
    Schema.Struct({ appraisalId: uuid, executionId: uuid, subjectId: uuid }),
    'adoptionBasis',
  ),
  conclusion_state: command(byAppraisal, 'conclusionState'),
  record_decision: command(
    Schema.Struct({ appraisalId: uuid, input: decisionInputSchema }),
    'decision',
  ),

  list_reports: command(byAppraisal, 'reports'),
  report_readiness: command(reportRequest, 'reportReadiness'),
  generate_report_docx: command(reportRequest, 'report'),
  export_report_docx: command(
    Schema.Struct({ reportId: uuid, destinationPath: optionalPath }),
    'exportReportResult',
  ),
  open_report_docx: command(byReport, 'openedFile'),
  report_pdf_converters: command(none, 'reportPdfConverters'),
  generate_report_pdf: command(
    Schema.Struct({ reportId: uuid, converter: Schema.NullOr(pdfConverterKindSchema) }),
    'reportPdf',
  ),
  list_report_pdfs: command(byReport, 'reportPdfs'),
  open_report_pdf: command(Schema.Struct({ reportPdfId: uuid }), 'openedFile'),

  export_backup: command(Schema.Struct({ destinationPath: optionalPath }), 'exportBackupResult'),
  inspect_backup: command(Schema.Struct({ sourcePath: optionalPath }), 'inspectBackupResult'),
  restore_backup: command(Schema.Struct({ sourcePath: Schema.String }), 'restoreBackupResult'),
  get_periodic_backup: command(none, 'periodicBackup'),
  save_periodic_backup_preferences: command(
    Schema.Struct({ preferences: periodicBackupPreferencesSchema }),
    'periodicBackup',
  ),
  pick_periodic_backup_folder: command(Schema.Struct({ folderPath: optionalPath }), 'pickedFolder'),
  export_diagnostic: command(
    Schema.Struct({ destinationPath: optionalPath }),
    'exportDiagnosticResult',
  ),

  check_for_update: command(none, 'updateCheck'),
  install_update: command(Schema.Struct({ version: Schema.String }), 'installUpdateResult'),
  get_update_preferences: command(none, 'updatePreferences'),
  save_update_preferences: command(
    Schema.Struct({ preferences: updatePreferencesSchema }),
    'updatePreferences',
  ),
} as const;

export type IpcCommand = keyof typeof ipcCommands;

/** What the client passes to `invoke` for `C`; nothing for a command without parameters. */
export type IpcArgs<C extends IpcCommand> = (typeof ipcCommands)[C]['args']['Type'];

/** The rest parameters of a typed call: none for a command without parameters, else its arguments. */
export type IpcCallArgs<C extends IpcCommand> = keyof IpcArgs<C> extends never ? [] : [args: IpcArgs<C>];

export type IpcResponse<C extends IpcCommand> =
  (typeof clientSchemas)[(typeof ipcCommands)[C]['response']]['Type'];
