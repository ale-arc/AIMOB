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
  type AimobClient,
  type AppInfo,
  type AppraisalDeletionImpact,
  type AppraisalHistoryItem,
  type AppraisalRevision,
  type BackupManifest,
  type CreateFactorSourceInput,
  type AdoptionBasis,
  type ConclusionState,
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
  type SealedListItem,
  type SearchProgress,
  type UpdateCheck,
  type PeriodicBackupPreferences,
  type PeriodicBackupStatus,
  type UpdatePreferences,
  type UploadEvidenceInput,
} from './types';

export interface MemoryClientOptions {
  profile?: LocalProfile;
  appraisals?: readonly RuntimeAppraisal[];
  /**
   * Identidades dos registros semeados (avaliações, execuções, enquadramentos, decisões, laudos e
   * fontes de fator) cujo conteúdo gravado diverge do selo, como o núcleo os vê: a lista de cada um os
   * mostra como incidente de integridade, e toda operação que parte deles é recusada.
   */
  integrityIncidents?: readonly string[];
  history?: Record<string, AppraisalRevision[]>;
  /**
   * Revisões semeadas, por avaliação, cujo documento gravado diverge do selo, como o núcleo as
   * vê: o histórico e as execuções que rodaram sobre elas saem como incidente de integridade, e
   * ler o documento delas (dossiê e cálculos sobre a revisão selada) é recusado. Executar um
   * método não: ele parte do documento corrente, que tem selo próprio.
   */
  revisionIntegrityIncidents?: Record<string, readonly number[]>;
  executions?: Record<string, RuntimeExecution[]>;
  framingReviews?: Record<string, FramingReview[]>;
  decisions?: Record<string, DecisionRecord[]>;
  factorSources?: readonly FactorSourceRecord[];
  reports?: Record<string, ReportRecord[]>;
  overrides?: Partial<AimobClient>;
}

const ZERO_SHA256 = '0'.repeat(64);
/** Motivo que o núcleo dá à avaliação cujo documento diverge do selo. */
const APPRAISAL_SEAL_DIVERGENT = 'Integridade da avaliação divergente do selo.';
/** Motivo que o núcleo dá à revisão cujo documento diverge do selo. */
const revisionSealDivergent = (revision: number) =>
  `Integridade da revisão ${revision} divergente do selo.`;
/** Motivos que o núcleo dá aos demais registros que divergem do selo. */
const EXECUTION_SEAL_DIVERGENT = 'O resultado não corresponde ao hash da execução.';
const REVIEW_SEAL_DIVERGENT =
  'Integridade de enquadramento profissional divergente do selo registrado.';
const DECISION_SEAL_DIVERGENT = 'Integridade de decisão profissional divergente do selo registrado.';
const REPORT_SEAL_DIVERGENT = 'Integridade da montagem do laudo divergente do selo registrado.';
const SOURCE_SEAL_DIVERGENT = 'Publicação da fonte diverge do seu selo.';
/** Versões que a bancada em memória declara no lugar das do binário. */
const MEMORY_APP_INFO: AppInfo = {
  appVersion: '0.1.0',
  engineVersion: 'aimob-engine:0.1.0',
  schemaVersion: 2,
};

function clone<T>(value: T): T {
  return structuredClone(value);
}

/** SHA-256 stand-in with the core's form (64 lowercase hex digits), distinct per label and seq. */
function fakeHash(label: string, seq: number): string {
  const hex = Array.from(`${label}-${seq}`, char => char.charCodeAt(0).toString(16).padStart(2, '0'));
  return hex.join('').padEnd(64, '0').slice(0, 64);
}

function nowIso(): string {
  return new Date().toISOString();
}

export class MemoryAimobClient implements AimobClient {
  private profile: LocalProfile;
  private readonly appraisals = new Map<string, RuntimeAppraisal>();
  private readonly divergent: ReadonlySet<string>;
  private readonly divergentRevisions = new Map<string, ReadonlySet<number>>();
  private readonly history = new Map<string, AppraisalRevision[]>();
  private readonly executions = new Map<string, RuntimeExecution[]>();
  private readonly framingReviews = new Map<string, FramingReview[]>();
  private readonly decisions = new Map<string, DecisionRecord[]>();
  private readonly reports = new Map<string, ReportRecord[]>();
  private readonly reportPdfs = new Map<string, ReportPdf[]>();
  private factorSources: FactorSourceRecord[] = [];
  /** Order of the last write of each appraisal: breaks `updatedAt` ties as the core does. */
  private readonly written = new Map<string, number>();
  private readonly overrides: Partial<AimobClient>;
  private updatePreferences: UpdatePreferences = { checkOnStartup: true };
  private periodicBackupPreferences: PeriodicBackupPreferences = {
    enabled: true,
    interval: 'daily',
    folder: null,
    keep: 7,
  };
  private seq = 1;

  constructor(options: MemoryClientOptions = {}) {
    this.profile = clone(
      options.profile ?? {
        evaluatorName: '',
        professionalRegistration: '',
        officeName: '',
        city: '',
        updatedAt: nowIso(),
      },
    );
    for (const appraisal of options.appraisals ?? []) {
      const copy = clone(appraisal);
      this.appraisals.set(copy.id, copy);
      if (!options.history?.[copy.id]) {
        this.history.set(copy.id, [
          {
            appraisalId: copy.id,
            revision: copy.revision,
            document: clone(copy.document),
            documentHash: copy.documentHash,
            justification: 'Revisão inicial.',
            createdAt: copy.updatedAt,
          },
        ]);
      }
    }
    for (const [id, entries] of Object.entries(options.history ?? {})) {
      this.history.set(id, clone(entries));
    }
    for (const [id, entries] of Object.entries(options.executions ?? {})) {
      this.executions.set(id, clone(entries));
    }
    for (const [id, entries] of Object.entries(options.framingReviews ?? {})) {
      this.framingReviews.set(id, clone(entries));
    }
    for (const [id, entries] of Object.entries(options.decisions ?? {})) {
      this.decisions.set(id, clone(entries));
    }
    for (const [id, entries] of Object.entries(options.reports ?? {})) {
      this.reports.set(id, clone(entries));
    }
    this.factorSources = (options.factorSources ?? []).map(clone);
    this.divergent = new Set(options.integrityIncidents ?? []);
    for (const [id, revisions] of Object.entries(options.revisionIntegrityIncidents ?? {})) {
      this.divergentRevisions.set(id, new Set(revisions));
    }
    this.overrides = options.overrides ?? {};
  }

  /** Recusa, como a leitura selada do núcleo, abrir o registro que diverge do selo. */
  private assertSealed(id: string, reason = APPRAISAL_SEAL_DIVERGENT): void {
    if (this.divergent.has(id)) {
      throw new AimobClientError(reason, 'integrity');
    }
  }

  /** Recusa, como a leitura selada do núcleo, ler o documento da revisão que diverge do selo. */
  private assertRevisionSealed(appraisalId: string, revision: number): void {
    if (this.divergentRevisions.get(appraisalId)?.has(revision)) {
      throw new AimobClientError(revisionSealDivergent(revision), 'integrity');
    }
  }

  /** Itens de lista: o registro divergente mantém o lugar, só com a identidade e o motivo. */
  private listed<T extends { readonly id: string }>(
    records: readonly T[] | undefined,
    reason: string,
  ): SealedListItem<T>[] {
    return (records ?? []).map(record =>
      this.divergent.has(record.id)
        ? { kind: 'integrityIncident', id: record.id, reason }
        : { kind: 'verified', record: clone(record) },
    );
  }

  async getAppInfo(): Promise<AppInfo> {
    if (this.overrides.getAppInfo) {
      return this.overrides.getAppInfo();
    }
    return { ...MEMORY_APP_INFO };
  }

  async getLocalProfile(): Promise<LocalProfile> {
    if (this.overrides.getLocalProfile) {
      return this.overrides.getLocalProfile();
    }
    return clone(this.profile);
  }

  async saveLocalProfile(input: LocalProfileInput): Promise<LocalProfile> {
    if (this.overrides.saveLocalProfile) {
      return this.overrides.saveLocalProfile(input);
    }
    this.profile = {
      evaluatorName: input.evaluatorName.trim(),
      professionalRegistration: input.professionalRegistration.trim(),
      officeName: input.officeName.trim(),
      city: input.city.trim(),
      updatedAt: nowIso(),
    };
    return clone(this.profile);
  }

  async listAppraisals(): Promise<RuntimeAppraisalListItem[]> {
    if (this.overrides.listAppraisals) {
      return this.overrides.listAppraisals();
    }
    // As the core: most recently updated first. Appraisals seeded with the same instant keep the
    // order they were given in, since none of them was written afterwards.
    const written = (id: string) => this.written.get(id) ?? 0;
    const ordered = Array.from(this.appraisals.values()).sort(
      (left, right) =>
        right.updatedAt.localeCompare(left.updatedAt) || written(right.id) - written(left.id),
    );
    // The divergent appraisal keeps its place, carrying only its identity and the reason.
    return ordered.map(item =>
      this.divergent.has(item.id)
        ? { kind: 'integrityIncident', appraisalId: item.id, reason: APPRAISAL_SEAL_DIVERGENT }
        : { kind: 'verified', appraisal: clone(item) },
    );
  }

  async getAppraisal(appraisalId: string): Promise<RuntimeAppraisal> {
    if (this.overrides.getAppraisal) {
      return this.overrides.getAppraisal(appraisalId);
    }
    this.assertSealed(appraisalId);
    const found = this.appraisals.get(appraisalId);
    if (!found) {
      throw new AimobClientError('Avaliação não encontrada.', 'not_found');
    }
    return clone(found);
  }

  async createAppraisal(document: RuntimeDocument): Promise<RuntimeAppraisal> {
    if (this.overrides.createAppraisal) {
      return this.overrides.createAppraisal(document);
    }
    const id = crypto.randomUUID();
    const timestamp = nowIso();
    const appraisal: RuntimeAppraisal = {
      id,
      revision: 1,
      document: clone(document),
      documentHash: fakeHash('doc', this.seq++),
      createdAt: timestamp,
      updatedAt: timestamp,
    };
    this.appraisals.set(id, appraisal);
    this.written.set(id, this.seq++);
    this.history.set(id, [
      {
        appraisalId: id,
        revision: 1,
        document: clone(document),
        documentHash: appraisal.documentHash,
        justification: 'Criação da avaliação.',
        createdAt: timestamp,
      },
    ]);
    return clone(appraisal);
  }

  async updateAppraisal(
    appraisalId: string,
    expectedRevision: number,
    document: RuntimeDocument,
    justification: string,
  ): Promise<RuntimeAppraisal> {
    if (this.overrides.updateAppraisal) {
      return this.overrides.updateAppraisal(appraisalId, expectedRevision, document, justification);
    }
    this.assertSealed(appraisalId);
    const current = this.appraisals.get(appraisalId);
    if (!current) {
      throw new AimobClientError('Avaliação não encontrada.', 'not_found');
    }
    if (current.revision !== expectedRevision) {
      throw new AimobClientError(
        'A avaliação foi alterada em outra revisão. Recarregue antes de salvar.',
        'conflict',
      );
    }
    const nextRevision = current.revision + 1;
    const timestamp = nowIso();
    const next: RuntimeAppraisal = {
      ...current,
      revision: nextRevision,
      document: clone(document),
      documentHash: fakeHash('doc', this.seq++),
      updatedAt: timestamp,
    };
    this.appraisals.set(appraisalId, next);
    this.written.set(appraisalId, this.seq++);
    const entries = this.history.get(appraisalId) ?? [];
    entries.unshift({
      appraisalId,
      revision: nextRevision,
      document: clone(document),
      documentHash: next.documentHash,
      justification,
      createdAt: timestamp,
    });
    this.history.set(appraisalId, entries);
    return clone(next);
  }

  async appraisalDeletionImpact(appraisalId: string): Promise<AppraisalDeletionImpact> {
    if (this.overrides.appraisalDeletionImpact) {
      return this.overrides.appraisalDeletionImpact(appraisalId);
    }
    if (!this.appraisals.has(appraisalId)) {
      throw new AimobClientError('Avaliação não encontrada.', 'not_found');
    }
    return {
      revisions: this.history.get(appraisalId)?.length ?? 0,
      executions: this.executions.get(appraisalId)?.length ?? 0,
      framingReviews: this.framingReviews.get(appraisalId)?.length ?? 0,
      decisions: this.decisions.get(appraisalId)?.length ?? 0,
      reports: this.reports.get(appraisalId)?.length ?? 0,
      reportPdfs: (this.reports.get(appraisalId) ?? []).reduce(
        (total, report) => total + (this.reportPdfs.get(report.id)?.length ?? 0),
        0,
      ),
    };
  }

  async deleteAppraisal(appraisalId: string): Promise<void> {
    if (this.overrides.deleteAppraisal) {
      return this.overrides.deleteAppraisal(appraisalId);
    }
    if (!this.appraisals.delete(appraisalId)) {
      throw new AimobClientError('Avaliação não encontrada.', 'not_found');
    }
    this.history.delete(appraisalId);
    this.executions.delete(appraisalId);
    this.framingReviews.delete(appraisalId);
    this.decisions.delete(appraisalId);
    for (const report of this.reports.get(appraisalId) ?? []) {
      this.reportPdfs.delete(report.id);
    }
    this.reports.delete(appraisalId);
  }

  async listAppraisalHistory(appraisalId: string): Promise<AppraisalHistoryItem[]> {
    if (this.overrides.listAppraisalHistory) {
      return this.overrides.listAppraisalHistory(appraisalId);
    }
    if (!this.appraisals.has(appraisalId)) {
      throw new AimobClientError('Avaliação não encontrada.', 'not_found');
    }
    // The divergent revision keeps its place, carrying only its number and the reason.
    const divergent = this.divergentRevisions.get(appraisalId);
    return (this.history.get(appraisalId) ?? []).map(item =>
      divergent?.has(item.revision)
        ? {
            kind: 'integrityIncident',
            revision: item.revision,
            reason: revisionSealDivergent(item.revision),
          }
        : { kind: 'verified', ...clone(item) },
    );
  }

  async previewSampleImport(
    appraisalId: string,
    expectedRevision: number,
    input: RuntimeSampleImportInput,
    decisions: readonly RuntimeSampleImportDecision[],
    justification: string,
  ): Promise<RuntimeSampleImportPreview> {
    if (this.overrides.previewSampleImport) {
      return this.overrides.previewSampleImport(
        appraisalId,
        expectedRevision,
        input,
        decisions,
        justification,
      );
    }
    const current = this.appraisals.get(appraisalId);
    if (!current) {
      throw new AimobClientError('Avaliação não encontrada.', 'not_found');
    }
    if (current.revision !== expectedRevision) {
      throw new AimobClientError('Revisão divergente para importação.', 'conflict');
    }
    const active = current.document.sample.filter(row => !row.excluded).length;
    const excluded = current.document.sample.length - active;
    // Admission rules (justification, mapping, conflicts) live in the core; a test that needs a
    // blocked preview passes `overrides.previewSampleImport`.
    return {
      hash: fakeHash('preview', this.seq++),
      canConfirm: true,
      blockingIssues: [],
      before: { preserved: current.document.sample.length, active, excluded, unresolved: 0 },
      after: { preserved: current.document.sample.length, active, excluded, unresolved: 0 },
      rows: [],
      newIds: [],
      changedIds: [],
      removedIds: [],
      missingOriginalReasonIds: [],
    };
  }

  async confirmSampleImport(
    appraisalId: string,
    expectedRevision: number,
    input: RuntimeSampleImportInput,
    previewHash: string,
    decisions: readonly RuntimeSampleImportDecision[],
    justification: string,
  ): Promise<RuntimeAppraisal> {
    if (this.overrides.confirmSampleImport) {
      return this.overrides.confirmSampleImport(
        appraisalId,
        expectedRevision,
        input,
        previewHash,
        decisions,
        justification,
      );
    }
    const current = await this.getAppraisal(appraisalId);
    return this.updateAppraisal(appraisalId, expectedRevision, current.document, justification);
  }

  async readWorkbook(bytes: Uint8Array): Promise<RuntimeWorkbook> {
    if (this.overrides.readWorkbook) {
      return this.overrides.readWorkbook(bytes);
    }
    throw new AimobClientError('A leitura de planilhas Excel exige o aplicativo desktop.', 'unsupported');
  }

  async findImportMapping(headers: readonly string[]): Promise<RuntimeImportMappingProfile | null> {
    if (this.overrides.findImportMapping) {
      return this.overrides.findImportMapping(headers);
    }
    return null;
  }

  async deleteImportMapping(signature: string): Promise<void> {
    if (this.overrides.deleteImportMapping) {
      return this.overrides.deleteImportMapping(signature);
    }
  }

  async listFactorSources(): Promise<FactorSourceListItem[]> {
    if (this.overrides.listFactorSources) {
      return this.overrides.listFactorSources();
    }
    return this.factorSources.map(record =>
      this.divergent.has(record.id)
        ? {
            kind: 'integrityIncident',
            id: record.id,
            version: record.versions.length,
            reason: SOURCE_SEAL_DIVERGENT,
          }
        : { kind: 'verified', record: clone(record) },
    );
  }

  async createFactorSource(input: CreateFactorSourceInput): Promise<FactorSourceRecord> {
    if (this.overrides.createFactorSource) {
      return this.overrides.createFactorSource(input);
    }
    const id = crypto.randomUUID();
    const recordedAt = nowIso();
    const record: FactorSourceRecord = {
      id,
      scope: input.scope,
      appraisalId: input.appraisalId,
      createdAt: recordedAt,
      versions: [this.fakeSourceVersion(id, 1, input.scope, input.appraisalId, input.document)],
      withdrawals: [],
    };
    this.factorSources.push(record);
    return clone(record);
  }

  async addFactorSourceVersion(
    sourceId: string,
    expectedVersion: number,
    document: FactorSourceDocument,
  ): Promise<FactorSourceVersion> {
    if (this.overrides.addFactorSourceVersion) {
      return this.overrides.addFactorSourceVersion(sourceId, expectedVersion, document);
    }
    this.assertSealed(sourceId, SOURCE_SEAL_DIVERGENT);
    const index = this.factorSources.findIndex(record => record.id === sourceId);
    const record = this.factorSources[index];
    if (!record) throw new AimobClientError('Fonte de fatores não encontrada.', 'not_found');
    if (record.versions.at(-1)?.version !== expectedVersion) {
      throw new AimobClientError('A fonte mudou desde a versão lida.', 'conflict');
    }
    const version = this.fakeSourceVersion(
      sourceId,
      expectedVersion + 1,
      record.scope,
      record.appraisalId,
      document,
    );
    this.factorSources[index] = { ...record, versions: [...record.versions, version] };
    return clone(version);
  }

  async withdrawFactorSource(
    sourceId: string,
    justification: string,
  ): Promise<FactorSourceWithdrawal> {
    if (this.overrides.withdrawFactorSource) {
      return this.overrides.withdrawFactorSource(sourceId, justification);
    }
    this.assertSealed(sourceId, SOURCE_SEAL_DIVERGENT);
    const index = this.factorSources.findIndex(record => record.id === sourceId);
    const record = this.factorSources[index];
    if (!record) throw new AimobClientError('Fonte de fatores não encontrada.', 'not_found');
    const act: FactorSourceWithdrawal = {
      id: crypto.randomUUID(),
      sourceId,
      justification,
      actorId: 'local',
      recordedAt: nowIso(),
      hash: fakeHash('wd', this.seq++),
    };
    this.factorSources[index] = { ...record, withdrawals: [...record.withdrawals, act] };
    return clone(act);
  }

  /** Publicação de demonstração: a avaliação documental real é sempre do núcleo Rust. */
  private fakeSourceVersion(
    sourceId: string,
    version: number,
    scope: 'organization' | 'case',
    appraisalId: string | null,
    document: FactorSourceDocument,
  ): FactorSourceVersion {
    return {
      sourceId,
      version,
      scope,
      appraisalId,
      document: clone(document),
      evidenceSnapshots: [],
      actorId: 'local',
      recordedAt: nowIso(),
      hash: fakeHash('fs', this.seq++),
      application: { state: 'pending', reasons: ['Avaliação documental feita pelo núcleo desktop.'] },
      scientificQualification: {
        status: 'not_established',
        reasons: ['A biblioteca não estabelece qualificação científica.'],
      },
    };
  }

  async uploadEvidence(input: UploadEvidenceInput): Promise<RuntimeEvidence> {
    if (this.overrides.uploadEvidence) {
      return this.overrides.uploadEvidence(input);
    }
    const sha256 = fakeHash('ev', this.seq++);
    const sizeBytes = input.bytes?.length ?? 1024;
    return {
      id: crypto.randomUUID(),
      appraisalId: input.appraisalId,
      subjectIds: [...input.subjectIds],
      createdRevision: input.expectedRevision,
      originalName: input.originalName,
      origin: input.origin,
      recordedAt: nowIso(),
      artifact: {
        path: `sha256/${sha256}`,
        sha256,
        mediaType: input.mediaType as RuntimeEvidence['artifact']['mediaType'],
        sizeBytes,
      },
    };
  }

  async openEvidence(
    appraisalId: string,
    revision: number,
    subjectId: string,
    evidenceId: string,
  ): Promise<OpenedFile> {
    if (this.overrides.openEvidence) {
      return this.overrides.openEvidence(appraisalId, revision, subjectId, evidenceId);
    }
    this.assertRevisionSealed(appraisalId, revision);
    const appraisal = await this.getAppraisal(appraisalId);
    const evidence = (appraisal.document.evidence ?? []).find(item => item.id === evidenceId);
    if (!evidence) {
      throw new AimobClientError('Evidência não encontrada nesta revisão.', 'not_found');
    }
    return {
      path: evidence.artifact.path,
      fileName: evidence.originalName,
      mediaType: evidence.artifact.mediaType,
      sha256: evidence.artifact.sha256,
      sizeBytes: evidence.artifact.sizeBytes,
    };
  }

  async runMethod(
    appraisalId: string,
    method: ExecutionMethod,
    expectedRevision: number,
  ): Promise<RuntimeExecution> {
    if (this.overrides.runMethod) {
      return this.overrides.runMethod(appraisalId, method, expectedRevision);
    }
    const current = await this.getAppraisal(appraisalId);
    if (current.revision !== expectedRevision) {
      throw new AimobClientError('Confirme a revisão atual antes de calcular.', 'conflict');
    }
    const execution: RuntimeExecution = {
      id: crypto.randomUUID(),
      appraisalId,
      revision: expectedRevision,
      method,
      status: 'failed',
      inputHash: fakeHash('in', this.seq++),
      snapshotHash: fakeHash('snap', this.seq++),
      engineVersion: '2.7.0',
      result: null,
      resultHash: null,
      error: 'Execução simulada sem motor conectado no cliente em memória.',
      createdAt: nowIso(),
      completedAt: nowIso(),
    };
    const entries = this.executions.get(appraisalId) ?? [];
    entries.unshift(execution);
    this.executions.set(appraisalId, entries);
    return clone(execution);
  }

  async runModelSearch(
    appraisalId: string,
    expectedRevision: number,
    onProgress: (progress: SearchProgress) => void,
  ): Promise<RuntimeExecution> {
    if (this.overrides.runModelSearch) {
      return this.overrides.runModelSearch(appraisalId, expectedRevision, onProgress);
    }
    // Sem motor a busca termina de imediato: nada a acompanhar nem a cancelar.
    return this.runMethod(appraisalId, 'model-search', expectedRevision);
  }

  async cancelExecution(appraisalId: string): Promise<boolean> {
    if (this.overrides.cancelExecution) {
      return this.overrides.cancelExecution(appraisalId);
    }
    return false;
  }

  async runFactorHomogenization(
    appraisalId: string,
    expectedRevision: number,
  ): Promise<RuntimeExecution> {
    if (this.overrides.runFactorHomogenization) {
      return this.overrides.runFactorHomogenization(appraisalId, expectedRevision);
    }
    throw new AimobClientError(
      'Homogeneização indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async runFactorSanitationPreview(
    appraisalId: string,
    expectedRevision: number,
    selection: FactorSanitationPreviewSelection,
  ): Promise<RuntimeExecution> {
    if (this.overrides.runFactorSanitationPreview) {
      return this.overrides.runFactorSanitationPreview(appraisalId, expectedRevision, selection);
    }
    throw new AimobClientError(
      'Prévia de saneamento indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async factorProfessionalDeclaration(): Promise<FactorProfessionalDeclaration> {
    if (this.overrides.factorProfessionalDeclaration) {
      return this.overrides.factorProfessionalDeclaration();
    }
    throw new AimobClientError(
      'Declaração profissional indisponível sem núcleo conectado no cliente em memória.',
      'unavailable',
    );
  }

  async confirmFactorSampleJudgments(
    appraisalId: string,
    command: FactorSampleJudgmentCommand,
  ): Promise<FactorSampleJudgmentOutcome> {
    if (this.overrides.confirmFactorSampleJudgments) {
      return this.overrides.confirmFactorSampleJudgments(appraisalId, command);
    }
    throw new AimobClientError(
      'Atos individuais indisponíveis sem núcleo conectado no cliente em memória.',
      'unavailable',
    );
  }

  async listFactorSampleActs(appraisalId: string): Promise<FactorSampleActFact[]> {
    if (this.overrides.listFactorSampleActs) {
      return this.overrides.listFactorSampleActs(appraisalId);
    }
    return [];
  }

  async runFactorMeanInterval(
    appraisalId: string,
    expectedRevision: number,
    selection: FactorMeanIntervalSelection,
  ): Promise<RuntimeExecution> {
    if (this.overrides.runFactorMeanInterval) {
      return this.overrides.runFactorMeanInterval(appraisalId, expectedRevision, selection);
    }
    throw new AimobClientError(
      'IC80 candidato indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async listExecutions(appraisalId: string): Promise<SealedListItem<RuntimeExecution>[]> {
    if (this.overrides.listExecutions) {
      return this.overrides.listExecutions(appraisalId);
    }
    // Como no núcleo, o resultado que estima o avaliando é anotado com a revisão em que rodou.
    const divergent = this.divergentRevisions.get(appraisalId);
    return this.listed(this.executions.get(appraisalId), EXECUTION_SEAL_DIVERGENT).map(item =>
      item.kind === 'verified' &&
      item.record.status === 'completed' &&
      item.record.method !== 'model-search' &&
      divergent?.has(item.record.revision)
        ? {
            kind: 'integrityIncident',
            id: item.record.id,
            reason: revisionSealDivergent(item.record.revision),
          }
        : item,
    );
  }

  async factorDocumentaryFraming(executionId: string): Promise<FactorDocumentaryFraming> {
    if (this.overrides.factorDocumentaryFraming) {
      return this.overrides.factorDocumentaryFraming(executionId);
    }
    throw new AimobClientError(
      'Plano documental indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async incomeSchedule(appraisalId: string, revision: number): Promise<IncomeScheduleProjection> {
    if (this.overrides.incomeSchedule) {
      return this.overrides.incomeSchedule(appraisalId, revision);
    }
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Cronograma de renda indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async incomeCapitalization(
    appraisalId: string,
    revision: number,
  ): Promise<IncomeCapitalizationValuation> {
    if (this.overrides.incomeCapitalization) {
      return this.overrides.incomeCapitalization(appraisalId, revision);
    }
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Capitalização da renda indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async incomeDcf(appraisalId: string, revision: number): Promise<IncomeDcfValuation> {
    if (this.overrides.incomeDcf) return this.overrides.incomeDcf(appraisalId, revision);
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Fluxo de caixa descontado indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async involutive(appraisalId: string, revision: number): Promise<InvolutiveValuation> {
    if (this.overrides.involutive) return this.overrides.involutive(appraisalId, revision);
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Método involutivo indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async incomeScenarios(appraisalId: string, revision: number): Promise<IncomeScenarioReport> {
    if (this.overrides.incomeScenarios) return this.overrides.incomeScenarios(appraisalId, revision);
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Cenários de renda indisponíveis sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async exportIncomeScenariosDocx(
    appraisalId: string,
    revision: number,
    destinationPath?: string | null,
  ): Promise<ExportReportResult> {
    if (this.overrides.exportIncomeScenariosDocx) {
      return this.overrides.exportIncomeScenariosDocx(appraisalId, revision, destinationPath);
    }
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Laudo de cenários indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async costReproduction(appraisalId: string, revision: number): Promise<CostReproduction> {
    if (this.overrides.costReproduction) {
      return this.overrides.costReproduction(appraisalId, revision);
    }
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Reprodução do custo indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async costReedition(appraisalId: string, revision: number): Promise<CostReedition> {
    if (this.overrides.costReedition) {
      return this.overrides.costReedition(appraisalId, revision);
    }
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Custo de reedição indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async exportCostReeditionDocx(
    appraisalId: string,
    revision: number,
    destinationPath?: string | null,
  ): Promise<ExportReportResult> {
    if (this.overrides.exportCostReeditionDocx) {
      return this.overrides.exportCostReeditionDocx(appraisalId, revision, destinationPath);
    }
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Memória de reedição indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async costEvolutive(appraisalId: string, revision: number): Promise<EvolutiveReport> {
    if (this.overrides.costEvolutive) {
      return this.overrides.costEvolutive(appraisalId, revision);
    }
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Método evolutivo indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async exportCostEvolutiveDocx(
    appraisalId: string,
    revision: number,
    destinationPath?: string | null,
  ): Promise<ExportReportResult> {
    if (this.overrides.exportCostEvolutiveDocx) {
      return this.overrides.exportCostEvolutiveDocx(appraisalId, revision, destinationPath);
    }
    this.assertRevisionSealed(appraisalId, revision);
    throw new AimobClientError(
      'Laudo do evolutivo indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async listLandDecisions(): Promise<EvolutiveAdoptedDecision[]> {
    if (this.overrides.listLandDecisions) {
      return this.overrides.listLandDecisions();
    }
    throw new AimobClientError(
      'Decisões de terreno indisponíveis sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async previewCostSourceImport(request: CostImportRequest): Promise<CostImportPreview> {
    if (this.overrides.previewCostSourceImport) {
      return this.overrides.previewCostSourceImport(request);
    }
    throw new AimobClientError(
      'Prévia de importação de custo indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async factorValueConversion(executionId: string): Promise<FactorValueConversion> {
    if (this.overrides.factorValueConversion) {
      return this.overrides.factorValueConversion(executionId);
    }
    throw new AimobClientError(
      'Conversão de magnitude indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async generateFactorDocument(executionId: string, subjectId: string, idempotencyKey: string): Promise<FactorDocument> {
    if (this.overrides.generateFactorDocument) {
      return this.overrides.generateFactorDocument(executionId, subjectId, idempotencyKey);
    }
    throw new AimobClientError(
      'Memória de fatores indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async listFactorDocuments(appraisalId: string): Promise<SealedListItem<FactorDocument>[]> {
    if (this.overrides.listFactorDocuments) {
      return this.overrides.listFactorDocuments(appraisalId);
    }
    return [];
  }

  async factorDocumentReadiness(documentId: string): Promise<FactorDocumentReadiness> {
    if (this.overrides.factorDocumentReadiness) {
      return this.overrides.factorDocumentReadiness(documentId);
    }
    throw new AimobClientError(
      'Prontidão da memória de fatores indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async exportFactorDocumentDocx(documentId: string, destinationPath?: string | null): Promise<ExportReportResult> {
    if (this.overrides.exportFactorDocumentDocx) {
      return this.overrides.exportFactorDocumentDocx(documentId, destinationPath);
    }
    throw new AimobClientError(
      'Exportação da memória de fatores indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async factorAdoptionDomain(appraisalId: string, intent: FactorAdoptionIntent): Promise<FactorAdoptionDomain> {
    if (this.overrides.factorAdoptionDomain) {
      return this.overrides.factorAdoptionDomain(appraisalId, intent);
    }
    throw new AimobClientError(
      'Domínio de adoção de fatores indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async responseCurve(
    executionId: string,
    subjectId: string,
    variable: string,
  ): Promise<ResponseCurve> {
    if (this.overrides.responseCurve) {
      return this.overrides.responseCurve(executionId, subjectId, variable);
    }
    throw new AimobClientError(
      'Curva de resposta indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  async listFramingReviews(appraisalId: string): Promise<SealedListItem<FramingReview>[]> {
    if (this.overrides.listFramingReviews) {
      return this.overrides.listFramingReviews(appraisalId);
    }
    return this.listed(this.framingReviews.get(appraisalId), REVIEW_SEAL_DIVERGENT);
  }

  async recordFramingReview(
    appraisalId: string,
    input: FramingReviewInput,
  ): Promise<FramingReview> {
    if (this.overrides.recordFramingReview) {
      return this.overrides.recordFramingReview(appraisalId, input);
    }
    const review: FramingReview = {
      id: crypto.randomUUID(),
      appraisalId,
      executionId: String(input.executionId ?? ''),
      subjectId: String(input.subjectId ?? ''),
      hash: fakeHash('fr', this.seq++),
      createdAt: nowIso(),
      document: {
        executionId: String(input.executionId ?? ''),
        subjectId: String(input.subjectId ?? ''),
        resultHash: String(input.resultHash ?? ''),
        snapshotHash: String(input.snapshotHash ?? ''),
        profileHash: String(input.profileHash ?? ''),
        actorId: 'local',
        recordedAt: nowIso(),
        professionalName: String(
          input.professionalName || this.profile.evaluatorName || 'Avaliador Local',
        ),
        professionalRegistration: String(
          input.professionalRegistration || this.profile.professionalRegistration || 'CREA-LOCAL',
        ),
        framing: {
          final_grade: (input.finalGrade as 'I' | 'II' | 'III' | null | undefined) ?? null,
          candidate_grade: null,
          points: 0,
          is_final: true,
        },
      },
    };
    const entries = this.framingReviews.get(appraisalId) ?? [];
    entries.unshift(review);
    this.framingReviews.set(appraisalId, entries);
    return clone(review);
  }

  async adoptionBasis(
    appraisalId: string,
    executionId: string,
    subjectId: string,
  ): Promise<AdoptionBasis> {
    if (this.overrides.adoptionBasis) {
      return this.overrides.adoptionBasis(appraisalId, executionId, subjectId);
    }
    throw new AimobClientError(
      'Base para adoção indisponível sem motor conectado no cliente em memória.',
      'unavailable',
    );
  }

  /**
   * Projeção sem guardas próprias: toda execução concluída é adotável, exceto a busca de modelos,
   * que no núcleo nunca produz estimativa; os julgamentos e decisões vêm pelos identificadores.
   * Como no núcleo, um registro divergente do selo recusa a projeção inteira. Teste que precise de
   * outra recusa usa `overrides.conclusionState`.
   */
  async conclusionState(appraisalId: string): Promise<ConclusionState> {
    if (this.overrides.conclusionState) {
      return this.overrides.conclusionState(appraisalId);
    }
    const appraisal = await this.getAppraisal(appraisalId);
    const executions = this.executions.get(appraisalId) ?? [];
    const reviews = this.framingReviews.get(appraisalId) ?? [];
    const decisions = this.decisions.get(appraisalId) ?? [];
    reviews.forEach(review => this.assertSealed(review.id, REVIEW_SEAL_DIVERGENT));
    decisions.forEach(decision => this.assertSealed(decision.id, DECISION_SEAL_DIVERGENT));
    executions.forEach(execution => this.assertSealed(execution.id, EXECUTION_SEAL_DIVERGENT));
    return {
      executions: executions
        .filter(execution => execution.status === 'completed')
        .map(execution => ({
          executionId: execution.id,
          method: execution.method,
          revision: execution.revision,
          subjects: appraisal.document.subjects.map(subject => ({
            subjectId: subject.id,
            refusal:
              execution.method === 'model-search'
                ? 'A busca de modelos não produz estimativa adotável por avaliando.'
                : null,
            withoutReviewRefusal: null,
            reviews: reviews
              .filter(
                review =>
                  review.document.executionId === execution.id &&
                  review.document.subjectId === subject.id,
              )
              .map(review => ({
                framingReviewId: review.id,
                finalGrade: review.document.framing.final_grade ?? null,
                refusal: null,
                requiresPointEstimate: review.document.framing.final_grade === 'III',
              })),
            decisionIds: decisions
              .filter(
                decision =>
                  decision.executionId === execution.id && decision.subjectId === subject.id,
              )
              .map(decision => decision.id),
          })),
        })),
    };
  }

  async listDecisions(appraisalId: string): Promise<SealedListItem<DecisionRecord>[]> {
    if (this.overrides.listDecisions) {
      return this.overrides.listDecisions(appraisalId);
    }
    return this.listed(this.decisions.get(appraisalId), DECISION_SEAL_DIVERGENT);
  }

  async recordDecision(appraisalId: string, input: DecisionInput): Promise<DecisionRecord> {
    if (this.overrides.recordDecision) {
      return this.overrides.recordDecision(appraisalId, input);
    }
    this.assertSealed(input.executionId, EXECUTION_SEAL_DIVERGENT);
    if (input.framingReviewId) this.assertSealed(input.framingReviewId, REVIEW_SEAL_DIVERGENT);
    const appraisal = await this.getAppraisal(appraisalId);
    const subject = appraisal.document.subjects.find(item => item.id === input.subjectId);
    const decision: DecisionRecord = {
      id: crypto.randomUUID(),
      appraisalId,
      executionId: input.executionId,
      subjectId: input.subjectId,
      hash: fakeHash('dec', this.seq++),
      createdAt: nowIso(),
      document: {
        executionId: input.executionId,
        subjectId: input.subjectId,
        subject: subject ?? { id: input.subjectId, designation: 'Avaliando' },
        value: input.value,
        unit: appraisal.document.dependent.unit,
        justification: input.justification,
        professionalName: input.professionalName?.trim() || this.profile.evaluatorName,
        professionalRegistration:
          input.professionalRegistration?.trim() || this.profile.professionalRegistration,
        framingReviewId: input.framingReviewId ?? null,
      },
    };
    const entries = this.decisions.get(appraisalId) ?? [];
    entries.unshift(decision);
    this.decisions.set(appraisalId, entries);
    return clone(decision);
  }

  async listReports(appraisalId: string): Promise<SealedListItem<ReportRecord>[]> {
    if (this.overrides.listReports) {
      return this.overrides.listReports(appraisalId);
    }
    return this.listed(this.reports.get(appraisalId), REPORT_SEAL_DIVERGENT);
  }

  /**
   * Readiness without rules of its own: the required items come from the profile in the core.
   * A test about pending items or refusals passes `overrides.reportReadiness`.
   */
  async reportReadiness(
    appraisalId: string,
    decisionId: string,
    reportKind: ReportKind,
  ): Promise<ReportReadiness> {
    if (this.overrides.reportReadiness) {
      return this.overrides.reportReadiness(appraisalId, decisionId, reportKind);
    }
    this.findDecision(appraisalId, decisionId);
    return { modality: reportKind, profiles: [], requirements: [], refusals: [], canGenerate: true };
  }

  async generateReportDocx(
    appraisalId: string,
    decisionId: string,
    reportKind: ReportKind,
  ): Promise<ReportRecord> {
    if (this.overrides.generateReportDocx) {
      return this.overrides.generateReportDocx(appraisalId, decisionId, reportKind);
    }
    const decision = this.findDecision(appraisalId, decisionId);
    const readiness = await this.reportReadiness(appraisalId, decisionId, reportKind);
    if (!readiness.canGenerate) {
      throw new AimobClientError('Geração do laudo recusada.', 'invalid');
    }
    const sha256 = fakeHash('docx', this.seq++);
    const report: ReportRecord = {
      id: crypto.randomUUID(),
      appraisalId,
      decisionId,
      executionId: decision.executionId ?? crypto.randomUUID(),
      assemblyHash: fakeHash('asm', this.seq++),
      status: 'ready',
      artifact: {
        path: `sha256/${sha256}.docx`,
        sha256,
        mediaType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
        sizeBytes: 4096,
      },
      error: null,
      createdAt: nowIso(),
      seal: { assemblyVersion: 3, modality: reportKind },
    };
    const entries = this.reports.get(appraisalId) ?? [];
    entries.unshift(report);
    this.reports.set(appraisalId, entries);
    return clone(report);
  }

  async exportReportDocx(
    reportId: string,
    destinationPath?: string | null,
  ): Promise<ExportReportResult> {
    if (this.overrides.exportReportDocx) {
      return this.overrides.exportReportDocx(reportId, destinationPath);
    }
    const report = this.findReport(reportId);
    return {
      exported: true,
      path: destinationPath ?? `C:/Exports/aimob-laudo-${reportId.slice(0, 8)}.docx`,
      sha256: report?.artifact?.sha256 ?? ZERO_SHA256,
      sizeBytes: report?.artifact?.sizeBytes ?? 4096,
    };
  }

  async openReportDocx(reportId: string): Promise<OpenedFile> {
    if (this.overrides.openReportDocx) {
      return this.overrides.openReportDocx(reportId);
    }
    const report = this.findReport(reportId);
    return {
      path: `preview/reports/aimob-laudo-${reportId.slice(0, 8)}.docx`,
      fileName: `aimob-laudo-${reportId.slice(0, 8)}.docx`,
      mediaType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
      sha256: report?.artifact?.sha256 ?? ZERO_SHA256,
      sizeBytes: report?.artifact?.sizeBytes ?? 4096,
    };
  }

  async reportPdfConverters(): Promise<ReportPdfConverters> {
    if (this.overrides.reportPdfConverters) {
      return this.overrides.reportPdfConverters();
    }
    return {
      converters: [{ kind: 'word', label: 'Microsoft Word', version: '16' }],
      unavailableReason: null,
    };
  }

  async generateReportPdf(
    reportId: string,
    converter?: PdfConverterKind | null,
  ): Promise<ReportPdf> {
    if (this.overrides.generateReportPdf) {
      return this.overrides.generateReportPdf(reportId, converter);
    }
    const report = this.findReport(reportId);
    if (!report?.artifact) {
      throw new AimobClientError('Laudo não encontrado.', 'not_found');
    }
    const sha256 = fakeHash('pdf', this.seq++);
    const pdf: ReportPdf = {
      id: crypto.randomUUID(),
      reportId,
      docxSha256: report.artifact.sha256,
      artifact: {
        path: `sha256/${sha256}.pdf`,
        sha256,
        mediaType: 'application/pdf',
        sizeBytes: 2048,
      },
      converter: converter ?? 'word',
      converterVersion: '16',
      createdAt: nowIso(),
    };
    this.reportPdfs.set(reportId, [pdf, ...(this.reportPdfs.get(reportId) ?? [])]);
    return clone(pdf);
  }

  async listReportPdfs(reportId: string): Promise<ReportPdf[]> {
    if (this.overrides.listReportPdfs) {
      return this.overrides.listReportPdfs(reportId);
    }
    return clone(this.reportPdfs.get(reportId) ?? []);
  }

  async openReportPdf(reportPdfId: string): Promise<OpenedFile> {
    if (this.overrides.openReportPdf) {
      return this.overrides.openReportPdf(reportPdfId);
    }
    const pdf = [...this.reportPdfs.values()].flat().find(item => item.id === reportPdfId);
    if (!pdf) {
      throw new AimobClientError('PDF do laudo não encontrado.', 'not_found');
    }
    const fileName = `aimob-laudo-${pdf.reportId.slice(0, 8)}.pdf`;
    return {
      path: `preview/reports/${fileName}`,
      fileName,
      mediaType: 'application/pdf',
      sha256: pdf.artifact.sha256,
      sizeBytes: pdf.artifact.sizeBytes,
    };
  }

  async exportBackup(destinationPath?: string | null): Promise<ExportBackupResult> {
    if (this.overrides.exportBackup) {
      return this.overrides.exportBackup(destinationPath);
    }
    const manifest = this.buildMemoryManifest();
    return {
      exported: true,
      path: destinationPath ?? 'C:/Backups/aimob-backup-local.zip',
      sha256: fakeHash('backup', this.seq++),
      sizeBytes: 8192,
      manifest,
    };
  }

  async inspectBackup(sourcePath?: string | null): Promise<InspectBackupResult> {
    if (this.overrides.inspectBackup) {
      return this.overrides.inspectBackup(sourcePath);
    }
    return {
      selected: true,
      sourcePath: sourcePath ?? 'C:/Backups/aimob-backup-local.zip',
      manifest: this.buildMemoryManifest(),
    };
  }

  async restoreBackup(sourcePath: string): Promise<RestoreBackupResult> {
    if (this.overrides.restoreBackup) {
      return this.overrides.restoreBackup(sourcePath);
    }
    return {
      restored: true,
      sourcePath,
      safetyBackupPath: 'C:/AppData/backups/aimob-pre-restore.zip',
      manifest: this.buildMemoryManifest(),
    };
  }

  /** Só guarda a preferência: a bancada em memória não grava backup nem avisa de falha. */
  async getPeriodicBackup(): Promise<PeriodicBackupStatus> {
    if (this.overrides.getPeriodicBackup) {
      return this.overrides.getPeriodicBackup();
    }
    return {
      preferences: { ...this.periodicBackupPreferences },
      defaultFolder: 'C:/AppData/backups',
      lastBackupAt: null,
      settled: true,
      warning: null,
    };
  }

  async savePeriodicBackupPreferences(
    preferences: PeriodicBackupPreferences,
  ): Promise<PeriodicBackupStatus> {
    if (this.overrides.savePeriodicBackupPreferences) {
      return this.overrides.savePeriodicBackupPreferences(preferences);
    }
    this.periodicBackupPreferences = { ...preferences };
    return this.getPeriodicBackup();
  }

  async pickPeriodicBackupFolder(folderPath?: string | null): Promise<string | null> {
    if (this.overrides.pickPeriodicBackupFolder) {
      return this.overrides.pickPeriodicBackupFolder(folderPath);
    }
    return folderPath ?? 'C:/Backups';
  }

  async exportDiagnostic(destinationPath?: string | null): Promise<ExportDiagnosticResult> {
    if (this.overrides.exportDiagnostic) {
      return this.overrides.exportDiagnostic(destinationPath);
    }
    const { counts } = this.buildMemoryManifest();
    const logFiles = ['logs/aimob.2026-12-10.log'];
    return {
      exported: true,
      path: destinationPath ?? 'C:/Diagnosticos/aimob-diagnostico-local.zip',
      sizeBytes: 2048,
      manifest: {
        formatVersion: 1,
        ...MEMORY_APP_INFO,
        supportedSchemaVersion: MEMORY_APP_INFO.schemaVersion,
        os: 'windows',
        arch: 'x86_64',
        createdAt: nowIso(),
        counts,
        databaseError: null,
        logFiles,
      },
    };
  }

  /** A bancada em memória não tem canal de atualização, como um build sem chave do updater. */
  async checkForUpdate(): Promise<UpdateCheck> {
    if (this.overrides.checkForUpdate) {
      return this.overrides.checkForUpdate();
    }
    return { status: 'disabled', currentVersion: MEMORY_APP_INFO.appVersion, available: null };
  }

  async installUpdate(version: string): Promise<InstallUpdateResult> {
    if (this.overrides.installUpdate) {
      return this.overrides.installUpdate(version);
    }
    throw new AimobClientError(
      'A atualização confirmada não é a última anunciada. Procure atualizações novamente.',
      'conflict',
    );
  }

  async getUpdatePreferences(): Promise<UpdatePreferences> {
    if (this.overrides.getUpdatePreferences) {
      return this.overrides.getUpdatePreferences();
    }
    return { ...this.updatePreferences };
  }

  async saveUpdatePreferences(preferences: UpdatePreferences): Promise<UpdatePreferences> {
    if (this.overrides.saveUpdatePreferences) {
      return this.overrides.saveUpdatePreferences(preferences);
    }
    this.updatePreferences = { checkOnStartup: preferences.checkOnStartup };
    return { ...this.updatePreferences };
  }

  private buildMemoryManifest(): BackupManifest {
    const revisions = Array.from(this.history.values()).reduce((sum, list) => sum + list.length, 0);
    const executions = Array.from(this.executions.values()).reduce((sum, list) => sum + list.length, 0);
    const framingReviews = Array.from(this.framingReviews.values()).reduce(
      (sum, list) => sum + list.length,
      0,
    );
    const decisions = Array.from(this.decisions.values()).reduce((sum, list) => sum + list.length, 0);
    const reports = Array.from(this.reports.values()).reduce((sum, list) => sum + list.length, 0);
    return {
      formatVersion: 1,
      appVersion: MEMORY_APP_INFO.appVersion,
      createdAt: nowIso(),
      files: [
        {
          path: 'aimob.db',
          kind: 'database',
          sha256: fakeHash('db', this.seq),
          sizeBytes: 4096,
        },
      ],
      counts: {
        appraisals: this.appraisals.size,
        revisions,
        executions,
        framingReviews,
        decisions,
        reports,
        blobs: 0,
      },
    };
  }

  private findDecision(appraisalId: string, decisionId: string): DecisionRecord {
    this.assertSealed(decisionId, DECISION_SEAL_DIVERGENT);
    const decision = (this.decisions.get(appraisalId) ?? []).find(item => item.id === decisionId);
    if (!decision) {
      throw new AimobClientError('Decisão não encontrada para geração do laudo.', 'not_found');
    }
    return decision;
  }

  private findReport(reportId: string): ReportRecord | undefined {
    this.assertSealed(reportId, REPORT_SEAL_DIVERGENT);
    for (const entries of this.reports.values()) {
      const found = entries.find(item => item.id === reportId);
      if (found) {
        return found;
      }
    }
    return undefined;
  }
}

export function createMemoryClient(options?: MemoryClientOptions): MemoryAimobClient {
  return new MemoryAimobClient(options);
}
