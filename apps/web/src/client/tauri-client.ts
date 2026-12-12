import { Channel, invoke } from '@tauri-apps/api/core';
import { Option, Schema } from 'effect';
import type {
  FactorProfessionalDeclaration,
  FactorSampleActFact,
  FactorSampleJudgmentCommand,
  FactorSampleJudgmentOutcome,
  FactorSanitationPreviewSelection,
  FactorMeanIntervalSelection,
  FactorDocumentaryFraming,
  FactorValueConversion,
  IncomeScheduleProjection,
  IncomeCapitalizationValuation,
  IncomeDcfValuation,
  InvolutiveValuation,
  IncomeScenarioReport,
  CostImportPreview,
  CostImportRequest,
  CostReproduction,
  CostReedition,
  EvolutiveAdoptedDecision,
  EvolutiveReport,
  FactorAdoptionDomain,
  FactorAdoptionIntent,
  FactorDocument,
  FactorDocumentReadiness,
  FramingReview,
  ResponseCurve,
  RuntimeAppraisal,
  RuntimeAppraisalListItem,
  RuntimeDocument,
  RuntimeEvidence,
  RuntimeExecution,
  RuntimeSampleImportDecision,
  RuntimeSampleImportInput,
  RuntimeSampleImportPreview,
  RuntimeImportMappingProfile,
  RuntimeWorkbook,
  FactorSourceDocument,
  FactorSourceRecord,
  FactorSourceVersion,
  FactorSourceWithdrawal,
} from '@aimob/contracts';
import {
  AimobClientError,
  clientSchemas,
  toAimobClientError,
  type AimobClient,
  type AppInfo,
  type AdoptionBasis,
  type ConclusionState,
  type AppraisalDeletionImpact,
  type AppraisalHistoryItem,
  type CreateFactorSourceInput,
  type DecisionInput,
  type DecisionRecord,
  type ExecutionMethod,
  type ExportBackupResult,
  type ExportDiagnosticResult,
  type ExportReportResult,
  type FactorSourceListItem,
  type FramingReviewInput,
  type InspectBackupResult,
  type InstallUpdateResult,
  type LocalProfile,
  type LocalProfileInput,
  type OpenedFile,
  type PdfConverterKind,
  type ReportKind,
  type ReportPdf,
  type ReportPdfConverters,
  type ReportReadiness,
  type ReportRecord,
  type RestoreBackupResult,
  type UpdateCheck,
  type PeriodicBackupPreferences,
  type PeriodicBackupStatus,
  type UpdatePreferences,
  type SealedListItem,
  type SearchProgress,
  type UploadEvidenceInput,
} from './types';
import { ipcCommands, type IpcCallArgs, type IpcCommand, type IpcResponse } from './ipc-commands';

export type TauriInvoker = (command: string, args?: Record<string, unknown>) => Promise<unknown>;

/** Abre o canal de IPC que recebe mensagens do núcleo; nos testes, um dublê sem Tauri. */
export type ChannelOpener = (onMessage: (message: unknown) => void) => unknown;

const openTauriChannel: ChannelOpener = onMessage => {
  const channel = new Channel<unknown>();
  channel.onmessage = onMessage;
  return channel;
};

function decodeWith<A>(schema: Schema.Codec<A, unknown>, payload: unknown): A {
  try {
    return Schema.decodeUnknownSync(schema)(payload);
  } catch {
    throw new AimobClientError(
      'Os dados recebidos do núcleo desktop não correspondem ao contrato esperado.',
      'contract',
    );
  }
}

export class TauriClient implements AimobClient {
  private readonly invokeCommand: TauriInvoker;
  private readonly openChannel: ChannelOpener;

  constructor(invoker: TauriInvoker = invoke, openChannel: ChannelOpener = openTauriChannel) {
    this.invokeCommand = invoker;
    this.openChannel = openChannel;
  }

  /** Invokes `command` with the arguments `ipcCommands` declares and decodes its declared response. */
  private async call<C extends IpcCommand>(
    command: C,
    ...args: IpcCallArgs<C>
  ): Promise<IpcResponse<C>> {
    const raw = await this.send(command, args[0]);
    const schema = clientSchemas[ipcCommands[command].response] as Schema.Codec<IpcResponse<C>, unknown>;
    return decodeWith(schema, raw);
  }

  /** A command whose answer is `()` in the core: nothing to decode. */
  private async callVoid<C extends IpcCommand>(command: C, ...args: IpcCallArgs<C>): Promise<void> {
    await this.send(command, args[0]);
  }

  private async send(command: IpcCommand, args: object | undefined): Promise<unknown> {
    try {
      return await this.invokeCommand(command, args as Record<string, unknown> | undefined);
    } catch (cause) {
      throw toAimobClientError(cause);
    }
  }

  getAppInfo(): Promise<AppInfo> {
    return this.call('get_app_info');
  }

  getLocalProfile(): Promise<LocalProfile> {
    return this.call('get_local_profile');
  }

  saveLocalProfile(input: LocalProfileInput): Promise<LocalProfile> {
    return this.call('save_local_profile', { input });
  }

  listAppraisals(): Promise<RuntimeAppraisalListItem[]> {
    return this.call('list_appraisals');
  }

  getAppraisal(appraisalId: string): Promise<RuntimeAppraisal> {
    return this.call('get_appraisal', { appraisalId });
  }

  createAppraisal(document: RuntimeDocument): Promise<RuntimeAppraisal> {
    return this.call('create_appraisal', { document });
  }

  updateAppraisal(
    appraisalId: string,
    expectedRevision: number,
    document: RuntimeDocument,
    justification: string,
  ): Promise<RuntimeAppraisal> {
    return this.call('update_appraisal', {
      appraisalId,
      expectedRevision,
      document,
      justification,
    });
  }

  appraisalDeletionImpact(appraisalId: string): Promise<AppraisalDeletionImpact> {
    return this.call('appraisal_deletion_impact', {
      appraisalId,
    });
  }

  deleteAppraisal(appraisalId: string): Promise<void> {
    return this.callVoid('delete_appraisal', { appraisalId });
  }

  listAppraisalHistory(appraisalId: string): Promise<AppraisalHistoryItem[]> {
    return this.call('list_appraisal_history', { appraisalId });
  }

  incomeSchedule(appraisalId: string, revision: number): Promise<IncomeScheduleProjection> {
    return this.call('income_schedule', { appraisalId, revision });
  }

  incomeCapitalization(
    appraisalId: string,
    revision: number,
  ): Promise<IncomeCapitalizationValuation> {
    return this.call('income_capitalization', { appraisalId, revision });
  }

  incomeDcf(appraisalId: string, revision: number): Promise<IncomeDcfValuation> {
    return this.call('income_dcf', { appraisalId, revision });
  }

  involutive(appraisalId: string, revision: number): Promise<InvolutiveValuation> {
    return this.call('involutive', { appraisalId, revision });
  }

  incomeScenarios(appraisalId: string, revision: number): Promise<IncomeScenarioReport> {
    return this.call('income_scenarios', { appraisalId, revision });
  }

  exportIncomeScenariosDocx(
    appraisalId: string,
    revision: number,
    destinationPath?: string | null,
  ): Promise<ExportReportResult> {
    return this.call('export_income_scenarios_docx', {
      appraisalId,
      revision,
      destinationPath: destinationPath ?? null,
    });
  }

  costReproduction(appraisalId: string, revision: number): Promise<CostReproduction> {
    return this.call('cost_reproduction', { appraisalId, revision });
  }

  costReedition(appraisalId: string, revision: number): Promise<CostReedition> {
    return this.call('cost_reedition', { appraisalId, revision });
  }

  exportCostReeditionDocx(
    appraisalId: string,
    revision: number,
    destinationPath?: string | null,
  ): Promise<ExportReportResult> {
    return this.call('export_cost_reedition_docx', {
      appraisalId,
      revision,
      destinationPath: destinationPath ?? null,
    });
  }

  costEvolutive(appraisalId: string, revision: number): Promise<EvolutiveReport> {
    return this.call('cost_evolutive', { appraisalId, revision });
  }

  exportCostEvolutiveDocx(
    appraisalId: string,
    revision: number,
    destinationPath?: string | null,
  ): Promise<ExportReportResult> {
    return this.call('export_cost_evolutive_docx', {
      appraisalId,
      revision,
      destinationPath: destinationPath ?? null,
    });
  }

  listLandDecisions(): Promise<EvolutiveAdoptedDecision[]> {
    return this.call('list_land_decisions');
  }

  previewCostSourceImport(request: CostImportRequest): Promise<CostImportPreview> {
    return this.call('preview_cost_source_import', { request });
  }

  previewSampleImport(
    appraisalId: string,
    expectedRevision: number,
    input: RuntimeSampleImportInput,
    decisions: readonly RuntimeSampleImportDecision[],
    justification: string,
  ): Promise<RuntimeSampleImportPreview> {
    return this.call('preview_sample_import', {
      appraisalId,
      expectedRevision,
      input,
      decisions: [...decisions],
      justification,
    });
  }

  confirmSampleImport(
    appraisalId: string,
    expectedRevision: number,
    input: RuntimeSampleImportInput,
    previewHash: string,
    decisions: readonly RuntimeSampleImportDecision[],
    justification: string,
  ): Promise<RuntimeAppraisal> {
    return this.call('confirm_sample_import', {
      appraisalId,
      expectedRevision,
      input,
      previewHash,
      decisions: [...decisions],
      justification,
    });
  }

  readWorkbook(bytes: Uint8Array): Promise<RuntimeWorkbook> {
    return this.call('read_workbook', { bytes: [...bytes] });
  }

  findImportMapping(headers: readonly string[]): Promise<RuntimeImportMappingProfile | null> {
    return this.call('find_import_mapping', { headers: [...headers] });
  }

  deleteImportMapping(signature: string): Promise<void> {
    return this.callVoid('delete_import_mapping', { signature });
  }

  listFactorSources(): Promise<FactorSourceListItem[]> {
    return this.call('list_factor_sources');
  }

  createFactorSource(input: CreateFactorSourceInput): Promise<FactorSourceRecord> {
    return this.call('create_factor_source', { input });
  }

  addFactorSourceVersion(
    sourceId: string,
    expectedVersion: number,
    document: FactorSourceDocument,
  ): Promise<FactorSourceVersion> {
    return this.call('add_factor_source_version', {
      id: sourceId,
      input: { expectedVersion, document },
    });
  }

  withdrawFactorSource(sourceId: string, justification: string): Promise<FactorSourceWithdrawal> {
    return this.call('withdraw_factor_source', {
      id: sourceId,
      justification,
    });
  }

  uploadEvidence(input: UploadEvidenceInput): Promise<RuntimeEvidence> {
    return this.call('upload_evidence', {
      input: {
        appraisalId: input.appraisalId,
        expectedRevision: input.expectedRevision,
        subjectIds: [...input.subjectIds],
        origin: input.origin,
        originalName: input.originalName,
        mediaType: input.mediaType,
        ...(input.bytes != null ? { bytes: [...input.bytes] } : {}),
        ...(input.filePath != null ? { filePath: input.filePath } : {}),
      },
    });
  }

  openEvidence(
    appraisalId: string,
    revision: number,
    subjectId: string,
    evidenceId: string,
  ): Promise<OpenedFile> {
    return this.call('open_evidence', {
      appraisalId,
      revision,
      subjectId,
      evidenceId,
    });
  }

  runMethod(
    appraisalId: string,
    method: ExecutionMethod,
    expectedRevision: number,
  ): Promise<RuntimeExecution> {
    return this.call('run_method', {
      appraisalId,
      method,
      expectedRevision,
    });
  }

  runModelSearch(
    appraisalId: string,
    expectedRevision: number,
    onProgress: (progress: SearchProgress) => void,
  ): Promise<RuntimeExecution> {
    const onProgressChannel = this.openChannel(message => {
      // Um progresso fora do contrato é descartado: a busca e o resultado selado não dependem dele.
      const progress = Option.getOrUndefined(
        Schema.decodeUnknownOption(clientSchemas.searchProgress)(message),
      );
      if (progress) onProgress(progress);
    });
    return this.call('run_model_search', {
      appraisalId,
      expectedRevision,
      onProgress: onProgressChannel,
    });
  }

  cancelExecution(appraisalId: string): Promise<boolean> {
    return this.call('cancel_execution', { appraisalId });
  }

  runFactorHomogenization(
    appraisalId: string,
    expectedRevision: number,
  ): Promise<RuntimeExecution> {
    return this.call('run_factor_homogenization', {
      appraisalId,
      expectedRevision,
    });
  }

  runFactorSanitationPreview(
    appraisalId: string,
    expectedRevision: number,
    selection: FactorSanitationPreviewSelection,
  ): Promise<RuntimeExecution> {
    return this.call('run_factor_sanitation_preview', {
      appraisalId,
      expectedRevision,
      selection,
    });
  }

  factorProfessionalDeclaration(): Promise<FactorProfessionalDeclaration> {
    return this.call('factor_professional_declaration');
  }

  confirmFactorSampleJudgments(
    appraisalId: string,
    command: FactorSampleJudgmentCommand,
  ): Promise<FactorSampleJudgmentOutcome> {
    return this.call('confirm_factor_sample_judgments', {
      appraisalId,
      command,
    });
  }

  listFactorSampleActs(appraisalId: string): Promise<FactorSampleActFact[]> {
    return this.call('list_factor_sample_acts', { appraisalId });
  }

  runFactorMeanInterval(
    appraisalId: string,
    expectedRevision: number,
    selection: FactorMeanIntervalSelection,
  ): Promise<RuntimeExecution> {
    return this.call('run_factor_mean_interval', {
      appraisalId,
      expectedRevision,
      selection,
    });
  }

  listExecutions(appraisalId: string): Promise<SealedListItem<RuntimeExecution>[]> {
    return this.call('list_executions', { appraisalId });
  }

  factorDocumentaryFraming(executionId: string): Promise<FactorDocumentaryFraming> {
    return this.call('factor_documentary_framing', {
      executionId,
    });
  }

  factorValueConversion(executionId: string): Promise<FactorValueConversion> {
    return this.call('factor_value_conversion', {
      executionId,
    });
  }

  generateFactorDocument(
    executionId: string,
    subjectId: string,
    idempotencyKey: string,
  ): Promise<FactorDocument> {
    return this.call('generate_factor_document', {
      executionId,
      subjectId,
      idempotencyKey,
    });
  }

  listFactorDocuments(appraisalId: string): Promise<SealedListItem<FactorDocument>[]> {
    return this.call('list_factor_documents', { appraisalId });
  }

  factorDocumentReadiness(documentId: string): Promise<FactorDocumentReadiness> {
    return this.call('factor_document_readiness', {
      documentId,
    });
  }

  exportFactorDocumentDocx(
    documentId: string,
    destinationPath?: string | null,
  ): Promise<ExportReportResult> {
    return this.call('export_factor_document_docx', {
      documentId,
      destinationPath: destinationPath ?? null,
    });
  }

  factorAdoptionDomain(
    appraisalId: string,
    intent: FactorAdoptionIntent,
  ): Promise<FactorAdoptionDomain> {
    return this.call('factor_adoption_domain', {
      appraisalId,
      intent,
    });
  }

  responseCurve(executionId: string, subjectId: string, variable: string): Promise<ResponseCurve> {
    return this.call('response_curve', {
      executionId,
      subjectId,
      variable,
    });
  }

  adoptionBasis(appraisalId: string, executionId: string, subjectId: string): Promise<AdoptionBasis> {
    return this.call('adoption_basis', {
      appraisalId,
      executionId,
      subjectId,
    });
  }

  conclusionState(appraisalId: string): Promise<ConclusionState> {
    return this.call('conclusion_state', { appraisalId });
  }

  listFramingReviews(appraisalId: string): Promise<SealedListItem<FramingReview>[]> {
    return this.call('list_framing_reviews', { appraisalId });
  }

  recordFramingReview(appraisalId: string, input: FramingReviewInput): Promise<FramingReview> {
    return this.call('record_framing_review', {
      appraisalId,
      input,
    });
  }

  listDecisions(appraisalId: string): Promise<SealedListItem<DecisionRecord>[]> {
    return this.call('list_decisions', { appraisalId });
  }

  recordDecision(appraisalId: string, input: DecisionInput): Promise<DecisionRecord> {
    return this.call('record_decision', {
      appraisalId,
      input,
    });
  }

  listReports(appraisalId: string): Promise<SealedListItem<ReportRecord>[]> {
    return this.call('list_reports', { appraisalId });
  }

  reportReadiness(
    appraisalId: string,
    decisionId: string,
    reportKind: ReportKind,
  ): Promise<ReportReadiness> {
    return this.call('report_readiness', {
      appraisalId,
      decisionId,
      reportKind,
    });
  }

  generateReportDocx(
    appraisalId: string,
    decisionId: string,
    reportKind: ReportKind,
  ): Promise<ReportRecord> {
    return this.call('generate_report_docx', {
      appraisalId,
      decisionId,
      reportKind,
    });
  }

  exportReportDocx(
    reportId: string,
    destinationPath?: string | null,
  ): Promise<ExportReportResult> {
    return this.call('export_report_docx', {
      reportId,
      destinationPath: destinationPath ?? null,
    });
  }

  openReportDocx(reportId: string): Promise<OpenedFile> {
    return this.call('open_report_docx', { reportId });
  }

  reportPdfConverters(): Promise<ReportPdfConverters> {
    return this.call('report_pdf_converters');
  }

  generateReportPdf(reportId: string, converter?: PdfConverterKind | null): Promise<ReportPdf> {
    return this.call('generate_report_pdf', {
      reportId,
      converter: converter ?? null,
    });
  }

  listReportPdfs(reportId: string): Promise<ReportPdf[]> {
    return this.call('list_report_pdfs', { reportId });
  }

  openReportPdf(reportPdfId: string): Promise<OpenedFile> {
    return this.call('open_report_pdf', { reportPdfId });
  }

  exportBackup(destinationPath?: string | null): Promise<ExportBackupResult> {
    return this.call('export_backup', {
      destinationPath: destinationPath ?? null,
    });
  }

  inspectBackup(sourcePath?: string | null): Promise<InspectBackupResult> {
    return this.call('inspect_backup', {
      sourcePath: sourcePath ?? null,
    });
  }

  restoreBackup(sourcePath: string): Promise<RestoreBackupResult> {
    return this.call('restore_backup', { sourcePath });
  }

  getPeriodicBackup(): Promise<PeriodicBackupStatus> {
    return this.call('get_periodic_backup');
  }

  savePeriodicBackupPreferences(
    preferences: PeriodicBackupPreferences,
  ): Promise<PeriodicBackupStatus> {
    return this.call('save_periodic_backup_preferences', { preferences });
  }

  pickPeriodicBackupFolder(folderPath?: string | null): Promise<string | null> {
    return this.call('pick_periodic_backup_folder', { folderPath: folderPath ?? null });
  }

  exportDiagnostic(destinationPath?: string | null): Promise<ExportDiagnosticResult> {
    return this.call('export_diagnostic', {
      destinationPath: destinationPath ?? null,
    });
  }

  checkForUpdate(): Promise<UpdateCheck> {
    return this.call('check_for_update');
  }

  installUpdate(version: string): Promise<InstallUpdateResult> {
    return this.call('install_update', { version });
  }

  getUpdatePreferences(): Promise<UpdatePreferences> {
    return this.call('get_update_preferences');
  }

  saveUpdatePreferences(preferences: UpdatePreferences): Promise<UpdatePreferences> {
    return this.call('save_update_preferences', { preferences });
  }
}

export function createTauriClient(invoker?: TauriInvoker, openChannel?: ChannelOpener): AimobClient {
  return new TauriClient(invoker, openChannel);
}
