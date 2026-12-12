import { describe, expect, it } from '#test';
import { Schema } from 'effect';
import fixtures from '../../../../protocols/ipc/0.1.0/wire-fixtures.json';
import { newDocument } from '../runtime/document';
import { createMemoryClient } from './memory-client';
import { AimobClientError, clientSchemas, type AimobClient, type CreateFactorSourceInput } from './types';

/**
 * The memory client stands in for the desktop core in every UI test. Each response it gives must
 * be a response the `TauriClient` would accept from the core: the same schema, strict, so a
 * fabricated field or a malformed hash fails here instead of passing a UI test the core would
 * reject. `protocols/ipc/0.1.0/wire-fixtures.json` pins the core side of the same schemas.
 *
 * Every method of `AimobClient` has an entry, so the compiler refuses a forgotten one. `null`
 * marks a method whose memory version has no response to check; the second test proves it.
 */
const responseSchema: Record<keyof AimobClient, keyof typeof clientSchemas | null> = {
  getAppInfo: 'appInfo',
  getLocalProfile: 'localProfile',
  saveLocalProfile: 'localProfile',
  listAppraisals: 'appraisals',
  getAppraisal: 'appraisal',
  createAppraisal: 'appraisal',
  updateAppraisal: 'appraisal',
  appraisalDeletionImpact: 'appraisalDeletionImpact',
  listAppraisalHistory: 'history',
  previewSampleImport: 'sampleImportPreview',
  confirmSampleImport: 'appraisal',
  findImportMapping: 'importMapping',
  listFactorSources: 'factorSources',
  createFactorSource: 'factorSource',
  addFactorSourceVersion: 'factorSourceVersion',
  withdrawFactorSource: 'factorSourceWithdrawal',
  uploadEvidence: 'evidence',
  openEvidence: 'openedFile',
  runMethod: 'execution',
  runModelSearch: 'execution',
  cancelExecution: 'cancelled',
  listExecutions: 'executions',
  listFactorSampleActs: 'factorSampleActs',
  listFactorDocuments: 'factorDocuments',
  listFramingReviews: 'framingReviews',
  recordFramingReview: 'framingReview',
  listDecisions: 'decisions',
  recordDecision: 'decision',
  conclusionState: 'conclusionState',
  listReports: 'reports',
  reportReadiness: 'reportReadiness',
  generateReportDocx: 'report',
  exportReportDocx: 'exportReportResult',
  openReportDocx: 'openedFile',
  reportPdfConverters: 'reportPdfConverters',
  generateReportPdf: 'reportPdf',
  listReportPdfs: 'reportPdfs',
  openReportPdf: 'openedFile',
  exportBackup: 'exportBackupResult',
  inspectBackup: 'inspectBackupResult',
  restoreBackup: 'restoreBackupResult',
  getPeriodicBackup: 'periodicBackup',
  savePeriodicBackupPreferences: 'periodicBackup',
  pickPeriodicBackupFolder: 'pickedFolder',
  exportDiagnostic: 'exportDiagnosticResult',
  checkForUpdate: 'updateCheck',
  getUpdatePreferences: 'updatePreferences',
  saveUpdatePreferences: 'updatePreferences',

  // Sem corpo: `()` no núcleo, `Promise<void>` no cliente.
  deleteAppraisal: null,
  deleteImportMapping: null,

  // Sem canal de atualização, não há versão anunciada que instalar.
  installUpdate: null,

  // A leitura de planilhas Excel é do núcleo desktop.
  readWorkbook: null,

  // Cálculo, leitura derivada e adoção: sem motor, recusam com `unavailable` (ADR 0048, item 3).
  incomeSchedule: null,
  incomeCapitalization: null,
  incomeDcf: null,
  involutive: null,
  incomeScenarios: null,
  exportIncomeScenariosDocx: null,
  costReproduction: null,
  costReedition: null,
  exportCostReeditionDocx: null,
  costEvolutive: null,
  exportCostEvolutiveDocx: null,
  listLandDecisions: null,
  previewCostSourceImport: null,
  runFactorHomogenization: null,
  runFactorSanitationPreview: null,
  runFactorMeanInterval: null,
  factorProfessionalDeclaration: null,
  confirmFactorSampleJudgments: null,
  responseCurve: null,
  factorDocumentaryFraming: null,
  factorValueConversion: null,
  generateFactorDocument: null,
  factorDocumentReadiness: null,
  exportFactorDocumentDocx: null,
  factorAdoptionDomain: null,
  adoptionBasis: null,
};

const methods = Object.keys(responseSchema) as (keyof AimobClient)[];

/** Wraps the client so every response is decoded as the `TauriClient` decodes the core's. */
function strict(client: AimobClient): { client: AimobClient; decoded: Set<string> } {
  const decoded = new Set<string>();
  const proxy = new Proxy(client, {
    get(target, property, receiver) {
      const value = Reflect.get(target, property, receiver);
      const key = responseSchema[property as keyof AimobClient];
      if (typeof value !== 'function' || !key) return value;
      return async (...args: unknown[]) => {
        const response = await value.apply(target, args);
        const schema = clientSchemas[key] as Schema.Codec<unknown, unknown>;
        try {
          Schema.decodeUnknownSync(schema)(response, { onExcessProperty: 'error' });
        } catch (error) {
          throw new Error(`${String(property)} devolveu fora do contrato ${key}: ${String(error)}`, {
            cause: error,
          });
        }
        decoded.add(String(property));
        return response;
      };
    },
  });
  return { client: proxy, decoded };
}

describe('memory client no contrato do núcleo', () => {
  it('devolve só respostas que o TauriClient aceitaria do núcleo', async () => {
    const { client, decoded } = strict(createMemoryClient());

    await client.saveLocalProfile({
      evaluatorName: 'Carlos Silva',
      professionalRegistration: 'CAU-SP A12345-6',
      officeName: 'Silva Avaliações',
      city: 'São Paulo',
    });
    await client.getLocalProfile();
    await client.getAppInfo();

    const created = await client.createAppraisal(newDocument(true));
    const subjectId = created.document.subjects[0]!.id;
    const updated = await client.updateAppraisal(
      created.id,
      created.revision,
      { ...created.document, title: 'Avaliação atualizada' },
      'Ajuste de título da avaliação.',
    );
    await client.getAppraisal(created.id);
    await client.listAppraisals();
    await client.listAppraisalHistory(created.id);
    await client.appraisalDeletionImpact(created.id);

    const importInput = {
      csv: 'id;area\nE-99;100',
      mapping: {
        idColumn: 'id',
        stateColumn: null,
        justificationColumn: null,
        stateEncoding: 'canonical',
        version: 1,
        columns: [],
      },
      mode: 'merge',
      source: null,
    } as unknown as Parameters<AimobClient['previewSampleImport']>[2];
    const preview = await client.previewSampleImport(
      created.id,
      updated.revision,
      importInput,
      [],
      'Inclusão de elemento amostral.',
    );
    const imported = await client.confirmSampleImport(
      created.id,
      updated.revision,
      importInput,
      preview.hash,
      [],
      'Inclusão de elemento amostral.',
    );
    await client.findImportMapping(['id', 'area']);

    const sourceInput = fixtures.commands.create_factor_source.args
      .input as unknown as CreateFactorSourceInput;
    const source = await client.createFactorSource(sourceInput);
    await client.addFactorSourceVersion(source.id, 1, sourceInput.document);
    await client.withdrawFactorSource(source.id, 'Fonte substituída por estudo mais recente.');
    expect(await client.listFactorSources()).toHaveLength(1);

    const evidence = await client.uploadEvidence({
      appraisalId: created.id,
      expectedRevision: imported.revision,
      subjectIds: [subjectId],
      origin: 'Vistoria presencial',
      originalName: 'fachada.png',
      mediaType: 'image/png',
      bytes: [137, 80, 78, 71],
    });
    const withEvidence = await client.updateAppraisal(
      created.id,
      imported.revision,
      { ...imported.document, evidence: [...(imported.document.evidence ?? []), evidence] },
      'Registro da fotografia da fachada.',
    );
    await client.openEvidence(created.id, withEvidence.revision, subjectId, evidence.id);

    const execution = await client.runMethod(created.id, 'regression', withEvidence.revision);
    await client.runModelSearch(created.id, withEvidence.revision, () => {});
    await client.cancelExecution(created.id);
    await client.listExecutions(created.id);
    await client.listFactorSampleActs(created.id);
    await client.listFactorDocuments(created.id);

    const review = await client.recordFramingReview(created.id, {
      executionId: execution.id,
      subjectId,
      resultHash: 'a'.repeat(64),
      snapshotHash: execution.snapshotHash,
      profileHash: 'b'.repeat(64),
      finalGrade: 'II',
      justification: 'Enquadramento sustentado pela amostra.',
    });
    await client.listFramingReviews(created.id);

    const decision = await client.recordDecision(created.id, {
      executionId: execution.id,
      subjectId,
      value: '6800.00',
      justification: 'Valor adotado com base no modelo.',
      framingReviewId: review.id,
    });
    await client.listDecisions(created.id);
    await client.conclusionState(created.id);

    await client.reportReadiness(created.id, decision.id, 'simplified');
    const report = await client.generateReportDocx(created.id, decision.id, 'simplified');
    await client.listReports(created.id);
    await client.exportReportDocx(report.id);
    await client.openReportDocx(report.id);
    await client.reportPdfConverters();
    const pdf = await client.generateReportPdf(report.id);
    await client.listReportPdfs(report.id);
    await client.openReportPdf(pdf.id);
    expect((await client.appraisalDeletionImpact(created.id)).reportPdfs).toBe(1);

    await client.exportBackup('C:/backups/aimob.zip');
    await client.inspectBackup('C:/backups/aimob.zip');
    await client.restoreBackup('C:/backups/aimob.zip');
    await client.exportDiagnostic('C:/diagnosticos/aimob.zip');

    const { preferences } = await client.getPeriodicBackup();
    const folder = await client.pickPeriodicBackupFolder('C:/backups');
    const changed = { ...preferences, folder, keep: 3 };
    expect((await client.savePeriodicBackupPreferences(changed)).preferences).toEqual(changed);

    await client.saveUpdatePreferences({ checkOnStartup: false });
    expect(await client.getUpdatePreferences()).toEqual({ checkOnStartup: false });
    expect((await client.checkForUpdate()).status).toBe('disabled');

    expect(methods.filter(method => responseSchema[method] && !decoded.has(method))).toEqual([]);
  });

  it('não dá resposta nos métodos marcados sem schema', async () => {
    const outcomes: Partial<Record<keyof AimobClient, string>> = {};
    for (const method of methods.filter(name => responseSchema[name] === null)) {
      const client = createMemoryClient();
      const { id, revision } = await client.createAppraisal(newDocument(true));
      const call = client[method].bind(client) as (...args: unknown[]) => Promise<unknown>;
      outcomes[method] = await call(id, revision).then(
        response => (response === undefined ? 'sem corpo' : 'respondeu'),
        (error: unknown) => (error instanceof AimobClientError ? error.code : String(error)),
      );
    }

    // Salvo estes, todo método sem resposta recusa por falta de motor.
    const others = Object.entries(outcomes).filter(([, outcome]) => outcome !== 'unavailable');
    expect(Object.fromEntries(others)).toEqual({
      deleteAppraisal: 'sem corpo',
      deleteImportMapping: 'sem corpo',
      installUpdate: 'conflict',
      readWorkbook: 'unsupported',
    });
  });
});
