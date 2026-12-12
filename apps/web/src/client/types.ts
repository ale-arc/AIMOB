import { Schema } from 'effect';
import {
  factorAdoptionDomainSchema,
  type FactorAdoptionDomain,
  type FactorAdoptionIntent,
  factorDocumentReadinessSchema,
  type FactorDocumentReadiness,
  factorDocumentSchema,
  type FactorDocument,
  factorDocumentaryFramingSchema,
  type FactorDocumentaryFraming,
  factorValueConversionSchema,
  incomeScheduleProjectionSchema,
  incomeCapitalizationValuationSchema,
  incomeDcfValuationSchema,
  involutiveValuationSchema,
  type InvolutiveValuation,
  incomeScenarioReportSchema,
  type IncomeScenarioReport,
  type IncomeCapitalizationValuation,
  type IncomeDcfValuation,
  costImportPreviewSchema,
  costReproductionSchema,
  costReeditionSchema,
  type CostReedition,
  evolutiveAdoptedDecisionSchema,
  evolutiveReportSchema,
  type EvolutiveAdoptedDecision,
  type EvolutiveReport,
  type CostImportPreview,
  type CostImportRequest,
  type CostReproduction,
  type IncomeScheduleProjection,
  type FactorValueConversion,
  responseCurveSchema,
  runtimeAppraisalSchema,
  runtimeAppraisalListItemSchema,
  runtimeDocumentSchema,
  runtimeEvidenceSchema,
  runtimeExecutionSchema,
  runtimeFramingReviewSchema,
  runtimeSampleImportPreviewSchema,
  runtimeImportMappingProfileSchema,
  runtimeWorkbookSchema,
  factorSourceRecordSchema,
  factorSourceVersionSchema,
  factorSourceWithdrawalSchema,
  factorProfessionalDeclarationSchema,
  factorSampleActFactSchema,
  factorSampleJudgmentOutcomeSchema,
  type FactorProfessionalDeclaration,
  type FactorSampleActFact,
  type FactorSampleJudgmentCommand,
  type FactorSampleJudgmentOutcome,
  factorSourceDocumentSchema,
  type FactorSourceDocument,
  type FactorSourceRecord,
  type FactorSourceVersion,
  type FactorSourceWithdrawal,
  type RuntimeImportMappingProfile,
  type RuntimeWorkbook,
  type FramingReview,
  type ResponseCurve,
  type RuntimeAppraisal,
  type RuntimeAppraisalListItem,
  type RuntimeDocument,
  type RuntimeEvidence,
  type FactorSanitationPreviewSelection,
  type FactorMeanIntervalSelection,
  type RuntimeExecution,
  type RuntimeSampleImportDecision,
  type RuntimeSampleImportInput,
  type RuntimeSampleImportPreview,
} from '@aimob/contracts';

const uuid = Schema.String.check(Schema.isUUID());

export class AimobClientError extends Error {
  readonly code: string;

  constructor(message: string, code = 'unknown') {
    super(message);
    this.name = 'AimobClientError';
    this.code = code;
  }
}

export function toAimobClientError(
  cause: unknown,
  fallbackMessage = 'A operação não pôde ser concluída.',
): AimobClientError {
  if (cause instanceof AimobClientError) {
    return cause;
  }
  if (cause && typeof cause === 'object' && 'message' in cause && typeof cause.message === 'string') {
    const code = 'code' in cause && typeof cause.code === 'string' ? cause.code : 'ipc_error';
    return new AimobClientError(cause.message || fallbackMessage, code);
  }
  if (typeof cause === 'string' && cause.trim()) {
    return new AimobClientError(cause, 'ipc_error');
  }
  if (cause instanceof Error) {
    return new AimobClientError(cause.message || fallbackMessage, 'internal');
  }
  return new AimobClientError(fallbackMessage, 'unknown');
}

export const localProfileSchema = Schema.Struct({
  evaluatorName: Schema.String,
  professionalRegistration: Schema.String,
  officeName: Schema.String,
  city: Schema.String,
  updatedAt: Schema.String,
});

export type LocalProfile = typeof localProfileSchema.Type;

export const localProfileInputSchema = Schema.Struct({
  evaluatorName: Schema.String,
  professionalRegistration: Schema.String,
  officeName: Schema.String,
  city: Schema.String,
});

export type LocalProfileInput = typeof localProfileInputSchema.Type;

export const appraisalRevisionSchema = Schema.Struct({
  appraisalId: uuid,
  revision: Schema.Int,
  document: runtimeDocumentSchema,
  documentHash: Schema.String,
  justification: Schema.String,
  createdAt: Schema.String,
});

export type AppraisalRevision = typeof appraisalRevisionSchema.Type;

/**
 * Item do histórico de revisões: a revisão conferida contra o selo, com o tipo ao lado dos campos
 * dela, ou o incidente de integridade da que diverge dele. O incidente leva só o número da revisão
 * e o motivo; o conteúdo lido nunca sai do núcleo (ADR 0049).
 */
export const appraisalHistoryItemSchema = Schema.Union([
  Schema.Struct({ kind: Schema.Literal('verified'), ...appraisalRevisionSchema.fields }),
  Schema.Struct({
    kind: Schema.Literal('integrityIncident'),
    revision: Schema.Int,
    reason: Schema.String,
  }),
]);

export type AppraisalHistoryItem = typeof appraisalHistoryItemSchema.Type;
export type VerifiedAppraisalRevision = Extract<AppraisalHistoryItem, { kind: 'verified' }>;

/**
 * Item de lista de um registro selado: o registro conferido, ou o incidente de integridade do que
 * diverge do selo. O incidente leva só a identidade e o motivo; o conteúdo lido nunca sai do
 * núcleo (ADR 0049).
 */
function sealedListItemSchema<const R extends Schema.Top>(record: R) {
  return Schema.Union([
    Schema.Struct({ kind: Schema.Literal('verified'), record }),
    Schema.Struct({ kind: Schema.Literal('integrityIncident'), id: uuid, reason: Schema.String }),
  ]);
}

/** Incidente de integridade de um registro listado pelo `id`. */
export interface IntegrityIncident {
  readonly kind: 'integrityIncident';
  readonly id: string;
  readonly reason: string;
}
export type SealedListItem<T, I extends IntegrityIncident = IntegrityIncident> =
  | { readonly kind: 'verified'; readonly record: T }
  | I;

/** Os registros conferidos da lista, na ordem dela; o incidente não tem conteúdo a oferecer. */
export function verifiedRecords<T, I extends IntegrityIncident>(
  items: readonly SealedListItem<T, I>[],
): T[] {
  return items.flatMap(item => (item.kind === 'verified' ? [item.record] : []));
}

/** Os incidentes de integridade da lista, na ordem dela. */
export function integrityIncidents<T, I extends IntegrityIncident>(
  items: readonly SealedListItem<T, I>[],
): I[] {
  return items.flatMap(item => (item.kind === 'verified' ? [] : [item]));
}

/** Fonte de fator na listagem; o incidente diz também o número da última versão publicada. */
export const factorSourceListItemSchema = Schema.Union([
  Schema.Struct({ kind: Schema.Literal('verified'), record: factorSourceRecordSchema }),
  Schema.Struct({
    kind: Schema.Literal('integrityIncident'),
    id: uuid,
    version: Schema.Int,
    reason: Schema.String,
  }),
]);
export type FactorSourceListItem = typeof factorSourceListItemSchema.Type;

export const uploadEvidenceInputSchema = Schema.Struct({
  appraisalId: uuid,
  expectedRevision: Schema.Int,
  subjectIds: Schema.Array(uuid),
  origin: Schema.String,
  originalName: Schema.String,
  mediaType: Schema.String,
  bytes: Schema.optionalKey(Schema.NullOr(Schema.Array(Schema.Int))),
  filePath: Schema.optionalKey(Schema.NullOr(Schema.String)),
});

export type UploadEvidenceInput = typeof uploadEvidenceInputSchema.Type;

export const openedFileSchema = Schema.Struct({
  path: Schema.String,
  fileName: Schema.String,
  mediaType: Schema.String,
  sha256: Schema.String,
  sizeBytes: Schema.Int,
});

export type OpenedFile = typeof openedFileSchema.Type;

export const executionMethodSchema = Schema.Literals(['regression', 'model-search', 'factors']);

export type ExecutionMethod = typeof executionMethodSchema.Type;

/** Progresso da busca de modelos: candidatos iniciados de quantos o orçamento alcança. */
export const searchProgressSchema = Schema.Struct({
  evaluated: Schema.Int,
  planned: Schema.Int,
});

export type SearchProgress = typeof searchProgressSchema.Type;

/** O enquadramento é montado pela tela campo a campo; o núcleo valida o documento inteiro. */
export const framingReviewInputSchema = Schema.Record(Schema.String, Schema.Unknown);

export type FramingReviewInput = typeof framingReviewInputSchema.Type;

export const decisionInputSchema = Schema.Struct({
  executionId: uuid,
  subjectId: uuid,
  value: Schema.String,
  justification: Schema.String,
  professionalName: Schema.optionalKey(Schema.String),
  professionalRegistration: Schema.optionalKey(Schema.String),
  framingReviewId: Schema.optionalKey(Schema.NullOr(uuid)),
  /** 8.2.1.5.3: única forma de selar valor fora do campo de arbítrio. */
  arbitrationInsufficiency: Schema.optionalKey(Schema.NullOr(Schema.Struct({ justification: Schema.String }))),
});

export type DecisionInput = typeof decisionInputSchema.Type;

/** Decimal canônico do núcleo (ponto, sem milhar): é o texto que a guarda de adoção compara. */
const canonicalDecimal = Schema.String.check(Schema.isPattern(/^-?\d+(\.\d+)?$/));
const decimalIntervalSchema = Schema.Struct({ low: canonicalDecimal, high: canonicalDecimal });

/** Base para adoção de um par execução/avaliando, lida do núcleo sem recalcular nada. */
export const adoptionBasisSchema = Schema.Struct({
  executionId: uuid,
  subjectId: uuid,
  method: Schema.String,
  unit: Schema.String,
  pointEstimate: canonicalDecimal,
  confidenceInterval: Schema.NullOr(decimalIntervalSchema),
  predictionInterval: Schema.NullOr(decimalIntervalSchema),
  arbitrationInterval: Schema.NullOr(decimalIntervalSchema),
  admissibleValueInterval: Schema.Struct({
    marketValue: Schema.NullOr(decimalIntervalSchema),
    price: Schema.NullOr(decimalIntervalSchema),
  }),
  maximumDeviationPercent: Schema.NullOr(Schema.Finite),
  unavailableReasons: Schema.Record(Schema.String, Schema.String),
});

export type AdoptionBasis = typeof adoptionBasisSchema.Type;
export type DecimalInterval = typeof decimalIntervalSchema.Type;

/**
 * Estado de conclusão da avaliação, projetado pelo núcleo a cada leitura com as mesmas guardas da
 * decisão: para cada execução concluída × avaliando, se há valor adotável (`refusal` nulo), sob
 * quais julgamentos vinculados e quais decisões já existem. A UI só lê; não recalcula regra.
 */
const boundReviewSchema = Schema.Struct({
  framingReviewId: uuid,
  finalGrade: Schema.NullOr(Schema.String),
  refusal: Schema.NullOr(Schema.String),
  requiresPointEstimate: Schema.Boolean,
});
const subjectConclusionSchema = Schema.Struct({
  subjectId: uuid,
  refusal: Schema.NullOr(Schema.String),
  withoutReviewRefusal: Schema.NullOr(Schema.String),
  reviews: Schema.Array(boundReviewSchema).pipe(Schema.mutable),
  decisionIds: Schema.Array(uuid).pipe(Schema.mutable),
});
export const conclusionStateSchema = Schema.Struct({
  executions: Schema.Array(
    Schema.Struct({
      executionId: uuid,
      method: Schema.Literals(['regression', 'model-search', 'factors']),
      revision: Schema.Int,
      subjects: Schema.Array(subjectConclusionSchema).pipe(Schema.mutable),
    }),
  ).pipe(Schema.mutable),
});
export type ConclusionState = typeof conclusionStateSchema.Type;
export type SubjectConclusion = typeof subjectConclusionSchema.Type;

export const decisionRecordSchema = Schema.Struct({
  id: uuid,
  appraisalId: Schema.optionalKey(uuid),
  executionId: Schema.optionalKey(uuid),
  subjectId: Schema.optionalKey(uuid),
  hash: Schema.String,
  document: Schema.Record(Schema.String, Schema.Unknown),
  createdAt: Schema.optionalKey(Schema.String),
});

export type DecisionRecord = typeof decisionRecordSchema.Type;

export const reportArtifactSchema = Schema.Struct({
  path: Schema.String,
  sha256: Schema.String,
  mediaType: Schema.String,
  sizeBytes: Schema.Int,
});

export type ReportArtifact = typeof reportArtifactSchema.Type;

/** Modalidade do laudo (NBR 14653-2:2011, 10.1 e 10.2). */
export const reportKindSchema = Schema.Literals(['full', 'simplified']);

export type ReportKind = typeof reportKindSchema.Type;

/** Versão da montagem e modalidade com que o selo do laudo conferiu; sem modalidade é anterior. */
export const reportSealSchema = Schema.Struct({
  assemblyVersion: Schema.Int,
  modality: Schema.optionalKey(reportKindSchema),
});

export const reportRecordSchema = Schema.Struct({
  id: uuid,
  appraisalId: Schema.optionalKey(uuid),
  decisionId: uuid,
  executionId: uuid,
  assemblyHash: Schema.String,
  status: Schema.Literals(['generating', 'ready', 'failed']),
  artifact: Schema.NullOr(reportArtifactSchema),
  error: Schema.optionalKey(Schema.NullOr(Schema.String)),
  createdAt: Schema.optionalKey(Schema.String),
  seal: Schema.optionalKey(reportSealSchema),
});

export type ReportRecord = typeof reportRecordSchema.Type;

/** Onde uma pendência do laudo se resolve: campo do caso, avaliando, enquadramento ou decisão. */
export const reportTargetSchema = Schema.Struct({
  kind: Schema.Literals(['field', 'subject', 'framing', 'decision']),
  field: Schema.optionalKey(Schema.String),
  subjectId: Schema.optionalKey(uuid),
});

export type ReportTarget = typeof reportTargetSchema.Type;

export const reportRequirementSchema = Schema.Struct({
  id: Schema.String,
  label: Schema.String,
  references: Schema.Array(
    Schema.Struct({
      profileId: Schema.String,
      referenceId: Schema.String,
      itemId: Schema.String,
      key: Schema.String,
      clause: Schema.String,
    }),
  ),
  evidence: Schema.optionalKey(Schema.String),
  state: Schema.Literals(['met', 'pending', 'professional']),
  reason: Schema.String,
  target: Schema.optionalKey(reportTargetSchema),
});

export type ReportRequirement = typeof reportRequirementSchema.Type;

/** Contrato de prontidão do laudo: lista derivada do perfil efetivo, com estado e razão. */
export const reportReadinessSchema = Schema.Struct({
  modality: reportKindSchema,
  profiles: Schema.Array(
    Schema.Struct({
      profileId: Schema.String,
      profileVersion: Schema.String,
      profileHash: Schema.String,
      validationStatus: Schema.String,
    }),
  ),
  requirements: Schema.Array(reportRequirementSchema),
  refusals: Schema.Array(
    Schema.Struct({ clause: Schema.String, reason: Schema.String, target: reportTargetSchema }),
  ),
  canGenerate: Schema.Boolean,
});

export type ReportReadiness = typeof reportReadinessSchema.Type;

export const exportReportResultSchema = Schema.Struct({
  exported: Schema.Boolean,
  path: Schema.NullOr(Schema.String),
  sha256: Schema.String,
  sizeBytes: Schema.Int,
});

export type ExportReportResult = typeof exportReportResultSchema.Type;

/** Conversor de PDF já instalado no computador (o AIMOB não embute nenhum). */
export const pdfConverterKindSchema = Schema.Literals(['word', 'libreoffice']);

export type PdfConverterKind = typeof pdfConverterKindSchema.Type;

export const reportPdfConvertersSchema = Schema.Struct({
  converters: Schema.Array(
    Schema.Struct({ kind: pdfConverterKindSchema, label: Schema.String, version: Schema.String }),
  ),
  /** Presente exatamente quando não há conversor: o laudo fica só em DOCX. */
  unavailableReason: Schema.NullOr(Schema.String),
});

export type ReportPdfConverters = typeof reportPdfConvertersSchema.Type;

/** PDF derivado do DOCX selado do laudo, vinculado pelo hash do DOCX. */
export const reportPdfSchema = Schema.Struct({
  id: uuid,
  reportId: uuid,
  docxSha256: Schema.String,
  artifact: reportArtifactSchema,
  converter: pdfConverterKindSchema,
  converterVersion: Schema.String,
  createdAt: Schema.String,
});

export type ReportPdf = typeof reportPdfSchema.Type;

export const backupEntryKindSchema = Schema.Literals(['database', 'blob']);

export const backupFileEntrySchema = Schema.Struct({
  path: Schema.String,
  kind: backupEntryKindSchema,
  sha256: Schema.String,
  sizeBytes: Schema.Int,
});

export const backupCountsSchema = Schema.Struct({
  appraisals: Schema.Int,
  revisions: Schema.Int,
  executions: Schema.Int,
  framingReviews: Schema.Int,
  decisions: Schema.Int,
  reports: Schema.Int,
  blobs: Schema.Int,
});

export const backupManifestSchema = Schema.Struct({
  formatVersion: Schema.Int,
  appVersion: Schema.String,
  /** Schema version of the packaged database; absent in packages written before #742. */
  schemaVersion: Schema.optional(Schema.Int),
  createdAt: Schema.String,
  files: Schema.Array(backupFileEntrySchema).pipe(Schema.mutable),
  counts: backupCountsSchema,
});

export type BackupManifest = typeof backupManifestSchema.Type;

export const exportBackupResultSchema = Schema.Struct({
  exported: Schema.Boolean,
  path: Schema.NullOr(Schema.String),
  sha256: Schema.String,
  sizeBytes: Schema.Int,
  manifest: Schema.NullOr(backupManifestSchema),
});

export type ExportBackupResult = typeof exportBackupResultSchema.Type;

export const inspectBackupResultSchema = Schema.Struct({
  selected: Schema.Boolean,
  sourcePath: Schema.NullOr(Schema.String),
  manifest: Schema.NullOr(backupManifestSchema),
});

export type InspectBackupResult = typeof inspectBackupResultSchema.Type;

/** `diagnostico.json`: versions, environment and record counts; never appraisal content. */
export const diagnosticManifestSchema = Schema.Struct({
  formatVersion: Schema.Int,
  appVersion: Schema.String,
  engineVersion: Schema.String,
  /** Null when the local database could not be read; `databaseError` then says why. */
  schemaVersion: Schema.NullOr(Schema.Int),
  supportedSchemaVersion: Schema.Int,
  os: Schema.String,
  arch: Schema.String,
  createdAt: Schema.String,
  counts: Schema.NullOr(backupCountsSchema),
  databaseError: Schema.NullOr(Schema.String),
  logFiles: Schema.Array(Schema.String).pipe(Schema.mutable),
});

export type DiagnosticManifest = typeof diagnosticManifestSchema.Type;

/** Versões do binário em execução, mostradas na área "Sobre". */
export const appInfoSchema = Schema.Struct({
  appVersion: Schema.String,
  engineVersion: Schema.String,
  schemaVersion: Schema.Int,
});

export type AppInfo = typeof appInfoSchema.Type;

/** Versão nova anunciada pelo manifesto de atualização, mostrada antes de qualquer instalação. */
export const availableUpdateSchema = Schema.Struct({
  version: Schema.String,
  notes: Schema.NullOr(Schema.String),
  publishedAt: Schema.NullOr(Schema.String),
});

export type AvailableUpdate = typeof availableUpdateSchema.Type;

/**
 * Resultado de uma consulta ao canal de atualização. `disabled`: este build não tem canal;
 * `unavailable`: sem rede ou manifesto ilegível, e o aplicativo segue normalmente.
 */
export const updateCheckSchema = Schema.Struct({
  status: Schema.Literals(['disabled', 'upToDate', 'available', 'unavailable']),
  currentVersion: Schema.String,
  available: Schema.NullOr(availableUpdateSchema),
});

export type UpdateCheck = typeof updateCheckSchema.Type;

/** Backup automático gravado e instalador iniciado; no Windows o instalador fecha o aplicativo. */
export const installUpdateResultSchema = Schema.Struct({
  version: Schema.String,
  backupPath: Schema.String,
});

export type InstallUpdateResult = typeof installUpdateResultSchema.Type;

/** Preferência desta máquina: procurar atualizações ao abrir o aplicativo. */
export const updatePreferencesSchema = Schema.Struct({
  checkOnStartup: Schema.Boolean,
});

export type UpdatePreferences = typeof updatePreferencesSchema.Type;

export const periodicBackupIntervalSchema = Schema.Literals(['daily', 'weekly']);

export type PeriodicBackupInterval = typeof periodicBackupIntervalSchema.Type;

/** Preferência do backup periódico desta máquina; `folder` nulo é a pasta padrão do aplicativo. */
export const periodicBackupPreferencesSchema = Schema.Struct({
  enabled: Schema.Boolean,
  interval: periodicBackupIntervalSchema,
  folder: Schema.NullOr(Schema.String),
  keep: Schema.Int,
});

export type PeriodicBackupPreferences = typeof periodicBackupPreferencesSchema.Type;

/**
 * Situação do backup periódico. `settled` falso: a conferência desta abertura ainda corre, e um
 * backup novo ou uma falha ainda pode aparecer. `warning` é o aviso do núcleo, pronto para a tela.
 */
export const periodicBackupStatusSchema = Schema.Struct({
  preferences: periodicBackupPreferencesSchema,
  defaultFolder: Schema.String,
  lastBackupAt: Schema.NullOr(Schema.String),
  settled: Schema.Boolean,
  warning: Schema.NullOr(Schema.String),
});

export type PeriodicBackupStatus = typeof periodicBackupStatusSchema.Type;

export const exportDiagnosticResultSchema = Schema.Struct({
  exported: Schema.Boolean,
  path: Schema.NullOr(Schema.String),
  sizeBytes: Schema.Int,
  manifest: Schema.NullOr(diagnosticManifestSchema),
});

export type ExportDiagnosticResult = typeof exportDiagnosticResultSchema.Type;

export const appraisalDeletionImpactSchema = Schema.Struct({
  revisions: Schema.Int,
  executions: Schema.Int,
  framingReviews: Schema.Int,
  decisions: Schema.Int,
  reports: Schema.Int,
  reportPdfs: Schema.Int,
});

export type AppraisalDeletionImpact = typeof appraisalDeletionImpactSchema.Type;

export const restoreBackupResultSchema = Schema.Struct({
  restored: Schema.Boolean,
  sourcePath: Schema.NullOr(Schema.String),
  safetyBackupPath: Schema.NullOr(Schema.String),
  manifest: Schema.NullOr(backupManifestSchema),
});

export type RestoreBackupResult = typeof restoreBackupResultSchema.Type;

export const clientSchemas = {
  localProfile: localProfileSchema,
  searchProgress: searchProgressSchema,
  cancelled: Schema.Boolean,
  appraisal: runtimeAppraisalSchema,
  appraisals: Schema.Array(runtimeAppraisalListItemSchema).pipe(Schema.mutable),
  history: Schema.Array(appraisalHistoryItemSchema).pipe(Schema.mutable),
  sampleImportPreview: runtimeSampleImportPreviewSchema,
  workbook: runtimeWorkbookSchema,
  importMapping: Schema.NullOr(runtimeImportMappingProfileSchema),
  factorSource: factorSourceRecordSchema,
  factorSources: Schema.Array(factorSourceListItemSchema).pipe(Schema.mutable),
  factorSourceVersion: factorSourceVersionSchema,
  factorSourceWithdrawal: factorSourceWithdrawalSchema,
  evidence: runtimeEvidenceSchema,
  openedFile: openedFileSchema,
  execution: runtimeExecutionSchema,
  executions: Schema.Array(sealedListItemSchema(runtimeExecutionSchema)).pipe(Schema.mutable),
  factorProfessionalDeclaration: factorProfessionalDeclarationSchema,
  factorSampleOutcome: factorSampleJudgmentOutcomeSchema,
  factorSampleActs: Schema.Array(factorSampleActFactSchema).pipe(Schema.mutable),
  responseCurve: responseCurveSchema,
  factorDocumentaryFraming: factorDocumentaryFramingSchema,
  factorValueConversion: factorValueConversionSchema,
  incomeSchedule: incomeScheduleProjectionSchema,
  incomeCapitalization: incomeCapitalizationValuationSchema,
  incomeDcf: incomeDcfValuationSchema,
  involutive: involutiveValuationSchema,
  incomeScenarios: incomeScenarioReportSchema,
  costReproduction: costReproductionSchema,
  costReedition: costReeditionSchema,
  costEvolutive: evolutiveReportSchema,
  landDecisions: Schema.Array(evolutiveAdoptedDecisionSchema).pipe(Schema.mutable),
  costImportPreview: costImportPreviewSchema,
  factorDocument: factorDocumentSchema,
  factorDocuments: Schema.Array(sealedListItemSchema(factorDocumentSchema)).pipe(Schema.mutable),
  factorDocumentReadiness: factorDocumentReadinessSchema,
  factorAdoptionDomain: factorAdoptionDomainSchema,
  adoptionBasis: adoptionBasisSchema,
  conclusionState: conclusionStateSchema,
  framingReview: runtimeFramingReviewSchema,
  framingReviews: Schema.Array(sealedListItemSchema(runtimeFramingReviewSchema)).pipe(Schema.mutable),
  decision: decisionRecordSchema,
  decisions: Schema.Array(sealedListItemSchema(decisionRecordSchema)).pipe(Schema.mutable),
  report: reportRecordSchema,
  reports: Schema.Array(sealedListItemSchema(reportRecordSchema)).pipe(Schema.mutable),
  reportReadiness: reportReadinessSchema,
  exportReportResult: exportReportResultSchema,
  reportPdfConverters: reportPdfConvertersSchema,
  reportPdf: reportPdfSchema,
  reportPdfs: Schema.Array(reportPdfSchema).pipe(Schema.mutable),
  exportBackupResult: exportBackupResultSchema,
  inspectBackupResult: inspectBackupResultSchema,
  restoreBackupResult: restoreBackupResultSchema,
  periodicBackup: periodicBackupStatusSchema,
  pickedFolder: Schema.NullOr(Schema.String),
  exportDiagnosticResult: exportDiagnosticResultSchema,
  appInfo: appInfoSchema,
  updateCheck: updateCheckSchema,
  installUpdateResult: installUpdateResultSchema,
  updatePreferences: updatePreferencesSchema,
  /** Comandos sem corpo de resposta (`()` no Rust, `null` no fio). */
  unit: Schema.Null,
  appraisalDeletionImpact: appraisalDeletionImpactSchema,
} as const;

export async function fileToUploadEvidenceInput(
  appraisalId: string,
  expectedRevision: number,
  subjectIds: readonly string[],
  origin: string,
  file: File,
): Promise<UploadEvidenceInput> {
  const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
  return {
    appraisalId,
    expectedRevision,
    subjectIds,
    origin,
    originalName: file.name,
    mediaType: file.type || 'application/octet-stream',
    bytes,
  };
}

export const createFactorSourceInputSchema = Schema.Struct({
  scope: Schema.Literals(['organization', 'case']),
  appraisalId: Schema.NullOr(uuid),
  document: factorSourceDocumentSchema,
});

export type CreateFactorSourceInput = typeof createFactorSourceInputSchema.Type;

export interface AimobClient {
  /** Versões do app, do motor e do esquema do banco; só lê. */
  getAppInfo(): Promise<AppInfo>;
  getLocalProfile(): Promise<LocalProfile>;
  saveLocalProfile(input: LocalProfileInput): Promise<LocalProfile>;

  /** Cada avaliação conferida, ou o incidente de integridade da que diverge do selo. */
  listAppraisals(): Promise<RuntimeAppraisalListItem[]>;
  getAppraisal(appraisalId: string): Promise<RuntimeAppraisal>;
  createAppraisal(document: RuntimeDocument): Promise<RuntimeAppraisal>;
  updateAppraisal(
    appraisalId: string,
    expectedRevision: number,
    document: RuntimeDocument,
    justification: string,
  ): Promise<RuntimeAppraisal>;
  /** Counts what `deleteAppraisal` would remove in cascade, without deleting anything. */
  appraisalDeletionImpact(appraisalId: string): Promise<AppraisalDeletionImpact>;
  deleteAppraisal(appraisalId: string): Promise<void>;
  listAppraisalHistory(appraisalId: string): Promise<AppraisalHistoryItem[]>;
  /** Cronograma de renda conferido de uma revisão selada (R1); nada é gravado. */
  incomeSchedule(appraisalId: string, revision: number): Promise<IncomeScheduleProjection>;
  /** Capitalização da renda estabilizada de uma revisão selada (R2); nada é gravado. */
  incomeCapitalization(
    appraisalId: string,
    revision: number,
  ): Promise<IncomeCapitalizationValuation>;
  /** Fluxo de caixa descontado e residual de uma revisão selada (R3); nada é gravado. */
  incomeDcf(appraisalId: string, revision: number): Promise<IncomeDcfValuation>;
  /** Valor do terreno pelo involutivo com aquisição linear de uma revisão selada (R4). */
  involutive(appraisalId: string, revision: number): Promise<InvolutiveValuation>;
  /** Cenários, sensibilidades e escolha de uma revisão selada, com os selos do laudo (R5). */
  incomeScenarios(appraisalId: string, revision: number): Promise<IncomeScenarioReport>;
  /** Exporta o laudo de cenários (DOCX) de uma revisão selada; nada é gravado no caso. */
  exportIncomeScenariosDocx(
    appraisalId: string,
    revision: number,
    destinationPath?: string | null,
  ): Promise<ExportReportResult>;
  /** Reprodução das benfeitorias composta de uma revisão selada (C1); nada é gravado. */
  costReproduction(appraisalId: string, revision: number): Promise<CostReproduction>;
  /** Custo de reedição de uma revisão selada (C2): reprodução menos depreciação; nada é gravado. */
  costReedition(appraisalId: string, revision: number): Promise<CostReedition>;
  /** Exporta a memória de custo de reedição (DOCX) de uma revisão selada. */
  exportCostReeditionDocx(
    appraisalId: string,
    revision: number,
    destinationPath?: string | null,
  ): Promise<ExportReportResult>;
  /** Cenários do método evolutivo de uma revisão selada, com os selos do laudo (C3). */
  costEvolutive(appraisalId: string, revision: number): Promise<EvolutiveReport>;
  /** Exporta o laudo do método evolutivo (DOCX) de uma revisão selada. */
  exportCostEvolutiveDocx(
    appraisalId: string,
    revision: number,
    destinationPath?: string | null,
  ): Promise<ExportReportResult>;
  /** Valores totais adotados nesta base que podem ser o terreno interno de um evolutivo. */
  listLandDecisions(): Promise<EvolutiveAdoptedDecision[]>;
  /** Prévia das linhas que a planilha mapeada poria numa fonte de custo; o caso não muda. */
  previewCostSourceImport(request: CostImportRequest): Promise<CostImportPreview>;

  previewSampleImport(
    appraisalId: string,
    expectedRevision: number,
    input: RuntimeSampleImportInput,
    decisions: readonly RuntimeSampleImportDecision[],
    justification: string,
  ): Promise<RuntimeSampleImportPreview>;
  confirmSampleImport(
    appraisalId: string,
    expectedRevision: number,
    input: RuntimeSampleImportInput,
    previewHash: string,
    decisions: readonly RuntimeSampleImportDecision[],
    justification: string,
  ): Promise<RuntimeAppraisal>;
  /** Lê todas as abas de uma planilha XLSX ou `.xls` (Excel 97–2003) no núcleo, sem gravar nada. */
  readWorkbook(bytes: Uint8Array): Promise<RuntimeWorkbook>;
  /** Mapeamento memorizado para os cabeçalhos da aba, ou `null`. */
  findImportMapping(headers: readonly string[]): Promise<RuntimeImportMappingProfile | null>;
  deleteImportMapping(signature: string): Promise<void>;

  /** Biblioteca de fatores e estudos do caso, com versões e retiradas. */
  listFactorSources(): Promise<FactorSourceListItem[]>;
  createFactorSource(input: CreateFactorSourceInput): Promise<FactorSourceRecord>;
  addFactorSourceVersion(
    sourceId: string,
    expectedVersion: number,
    document: FactorSourceDocument,
  ): Promise<FactorSourceVersion>;
  withdrawFactorSource(sourceId: string, justification: string): Promise<FactorSourceWithdrawal>;

  uploadEvidence(input: UploadEvidenceInput): Promise<RuntimeEvidence>;
  openEvidence(
    appraisalId: string,
    revision: number,
    subjectId: string,
    evidenceId: string,
  ): Promise<OpenedFile>;

  runMethod(
    appraisalId: string,
    method: ExecutionMethod,
    expectedRevision: number,
  ): Promise<RuntimeExecution>;
  /**
   * Busca de modelos com progresso. Cancelada por `cancelExecution`, rejeita com o código
   * `cancelled` e nada é gravado. Uma segunda busca na mesma avaliação é recusada (`conflict`).
   */
  runModelSearch(
    appraisalId: string,
    expectedRevision: number,
    onProgress: (progress: SearchProgress) => void,
  ): Promise<RuntimeExecution>;
  /** Pede a parada da busca em curso na avaliação; `false` quando não há nenhuma. */
  cancelExecution(appraisalId: string): Promise<boolean>;
  /** Homogeneização limitada sobre a preparação canônica: início explícito, nunca adotável. */
  runFactorHomogenization(appraisalId: string, expectedRevision: number): Promise<RuntimeExecution>;
  /** Prévia de Chauvenet somente leitura: contrato e critério explícitos, amostra intocada. */
  runFactorSanitationPreview(
    appraisalId: string,
    expectedRevision: number,
    selection: FactorSanitationPreviewSelection,
  ): Promise<RuntimeExecution>;
  /** IC80 da média: contrato e família explícitos; qualificado no escopo do estudo abre a adoção central (#47). */
  runFactorMeanInterval(
    appraisalId: string,
    expectedRevision: number,
    selection: FactorMeanIntervalSelection,
  ): Promise<RuntimeExecution>;
  listExecutions(appraisalId: string): Promise<SealedListItem<RuntimeExecution>[]>;
  /** Declaração do perfil local que assina os atos individuais da amostra (F4). */
  factorProfessionalDeclaration(): Promise<FactorProfessionalDeclaration>;
  /** Confirma atos individuais: atos, recibo e revisão gravados de uma vez; repete por chave. */
  confirmFactorSampleJudgments(
    appraisalId: string,
    command: FactorSampleJudgmentCommand,
  ): Promise<FactorSampleJudgmentOutcome>;
  listFactorSampleActs(appraisalId: string): Promise<FactorSampleActFact[]>;
  /** Curva de resposta sob demanda sobre a execução selada; não altera o resultado. */
  responseCurve(executionId: string, subjectId: string, variable: string): Promise<ResponseCurve>;
  /** Plano documental somente leitura de uma execução IC80 selada; nada é gravado. */
  factorDocumentaryFraming(executionId: string): Promise<FactorDocumentaryFraming>;
  /** Magnitudes candidatas do IC80 na mesma referência congelada; nada é gravado. */
  factorValueConversion(executionId: string): Promise<FactorValueConversion>;
  /** Memória de evidências do IC80 selado, uma por chave; segue rascunho de evidência, nunca conclui o laudo. */
  generateFactorDocument(
    executionId: string,
    subjectId: string,
    idempotencyKey: string,
  ): Promise<FactorDocument>;
  listFactorDocuments(appraisalId: string): Promise<SealedListItem<FactorDocument>[]>;
  /** O que falta à memória: revisão, fundamentação, precisão e decisão responsável; nunca publicável. */
  factorDocumentReadiness(documentId: string): Promise<FactorDocumentReadiness>;
  exportFactorDocumentDocx(
    documentId: string,
    destinationPath?: string | null,
  ): Promise<ExportReportResult>;
  /** Domínio de adoção central do IC80: C como pontual, I, B e I∩B apartados; bloqueado fora do escopo. */
  factorAdoptionDomain(
    appraisalId: string,
    intent: FactorAdoptionIntent,
  ): Promise<FactorAdoptionDomain>;

  listFramingReviews(appraisalId: string): Promise<SealedListItem<FramingReview>[]>;
  recordFramingReview(appraisalId: string, input: FramingReviewInput): Promise<FramingReview>;

  /** Base para adoção do avaliando na execução; só lê, nunca registra decisão. */
  adoptionBasis(appraisalId: string, executionId: string, subjectId: string): Promise<AdoptionBasis>;
  /** Estado de conclusão projetado pelo núcleo; só lê. */
  conclusionState(appraisalId: string): Promise<ConclusionState>;
  listDecisions(appraisalId: string): Promise<SealedListItem<DecisionRecord>[]>;
  recordDecision(appraisalId: string, input: DecisionInput): Promise<DecisionRecord>;

  listReports(appraisalId: string): Promise<SealedListItem<ReportRecord>[]>;
  /** Requisitos obrigatórios da modalidade para a decisão, lidos do perfil; só lê. */
  reportReadiness(
    appraisalId: string,
    decisionId: string,
    reportKind: ReportKind,
  ): Promise<ReportReadiness>;
  /** Gera o laudo da modalidade; o núcleo recusa o completo com item pendente. */
  generateReportDocx(
    appraisalId: string,
    decisionId: string,
    reportKind: ReportKind,
  ): Promise<ReportRecord>;
  exportReportDocx(
    reportId: string,
    destinationPath?: string | null,
  ): Promise<ExportReportResult>;
  openReportDocx(reportId: string): Promise<OpenedFile>;
  /** Conversores de PDF instalados, ou o motivo de não haver nenhum; só lê. */
  reportPdfConverters(): Promise<ReportPdfConverters>;
  /** Gera o PDF a partir do DOCX verificado; não cria versão nova do laudo. */
  generateReportPdf(reportId: string, converter?: PdfConverterKind | null): Promise<ReportPdf>;
  listReportPdfs(reportId: string): Promise<ReportPdf[]>;
  openReportPdf(reportPdfId: string): Promise<OpenedFile>;

  exportBackup(destinationPath?: string | null): Promise<ExportBackupResult>;
  /** Picks (when no path is given) and fully verifies a package, returning its manifest for preview. */
  inspectBackup(sourcePath?: string | null): Promise<InspectBackupResult>;
  /** Restores a package already previewed via `inspectBackup` and confirmed by the user. */
  restoreBackup(sourcePath: string): Promise<RestoreBackupResult>;
  /** Preferência, último backup periódico e aviso desta máquina; o backup em si é da abertura. */
  getPeriodicBackup(): Promise<PeriodicBackupStatus>;
  /** Grava a preferência desta máquina; vale a partir da próxima abertura. */
  savePeriodicBackupPreferences(
    preferences: PeriodicBackupPreferences,
  ): Promise<PeriodicBackupStatus>;
  /** Abre a escolha de pasta (sem caminho informado); nulo quando a pessoa cancela. Nada é gravado. */
  pickPeriodicBackupFolder(folderPath?: string | null): Promise<string | null>;
  /** Saves logs, versions and record counts (no database, no files) where the user chooses. */
  exportDiagnostic(destinationPath?: string | null): Promise<ExportDiagnosticResult>;

  /** Consulta o canal de atualização; nunca falha por falta de rede (`unavailable`). */
  checkForUpdate(): Promise<UpdateCheck>;
  /**
   * Instala a versão que a última consulta anunciou e o usuário confirmou: baixa, confere a
   * assinatura, grava um backup em `backups\` e inicia o instalador.
   */
  installUpdate(version: string): Promise<InstallUpdateResult>;
  getUpdatePreferences(): Promise<UpdatePreferences>;
  saveUpdatePreferences(preferences: UpdatePreferences): Promise<UpdatePreferences>;
}
