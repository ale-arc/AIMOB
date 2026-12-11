import { describe, expect, it, vi } from '#test';
import { newDocument } from '../runtime/document';
import { AimobClientError, createMemoryClient, createTauriClient } from './index';

describe('TauriClient', () => {
  it('invoca os comandos IPC esperados com payload camelCase e valida os contratos', async () => {
    const appraisalId = 'c66b1bb0-e69c-40c1-974f-af4c116ae59d';
    const decisionId = '5f81b371-ff57-46cd-9d5b-88af86d7bc44';
    const executionId = '4a77d372-31db-4129-8761-0dcb4a8419ff';
    const reportId = '8b80ef69-f8d5-4de0-9aa6-8b282c899414';
    const reportPdfId = '0d3c2b1a-4e5f-4a6b-8c7d-9e0f1a2b3c4d';
    const sha256 = 'a'.repeat(64);
    const doc = newDocument(true);

    const invoker = vi.fn(async (command: string, args?: Record<string, unknown>) => {
      switch (command) {
        case 'get_local_profile':
          return {
            evaluatorName: 'Ana Mendes',
            professionalRegistration: 'CREA-DF 12345/D',
            officeName: 'Mendes Engenharia',
            city: 'Brasília',
            updatedAt: '2026-11-21T10:00:00Z',
          };
        case 'save_local_profile':
          return {
            ...(args?.input as Record<string, unknown>),
            updatedAt: '2026-11-21T10:05:00Z',
          };
        case 'list_appraisals':
          return [
            {
              id: appraisalId,
              document: doc,
              revision: 1,
              documentHash: 'doc-hash-1',
              createdAt: '2026-11-21T10:00:00Z',
              updatedAt: '2026-11-21T10:00:00Z',
            },
          ];
        case 'generate_report_docx':
          return {
            id: reportId,
            appraisalId,
            decisionId,
            executionId,
            assemblyHash: 'asm-hash',
            status: 'ready',
            artifact: {
              path: `sha256/${sha256}.docx`,
              sha256,
              mediaType:
                'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
              sizeBytes: 2048,
            },
            error: null,
            createdAt: '2026-11-21T10:10:00Z',
            seal: { assemblyVersion: 3, modality: 'simplified' },
          };
        case 'report_readiness':
          return {
            modality: 'full',
            profiles: [
              {
                profileId: 'NBR14653-1',
                profileVersion: '2019.v1',
                profileHash: 'a'.repeat(64),
                validationStatus: 'pending_professional_review',
              },
            ],
            requirements: [
              {
                id: 'method_procedure',
                label: 'Método, procedimento e justificativa da escolha',
                references: [
                  {
                    profileId: 'NBR14653-2',
                    referenceId: 'NBR2-10.1',
                    itemId: 'g',
                    key: 'method_procedure',
                    clause: 'NBR 14653-2:2011, 10.1 g',
                  },
                ],
                evidence: 'manual',
                state: 'pending',
                reason: 'justificativa da escolha do método e do procedimento não registrada',
                target: { kind: 'field', field: 'methodJustification' },
              },
            ],
            refusals: [],
            canGenerate: false,
          };
        case 'export_report_docx':
          return {
            exported: true,
            path: 'C:/Laudos/laudo.docx',
            sha256,
            sizeBytes: 2048,
          };
        case 'open_report_docx':
          return {
            path: 'C:/AppData/preview/reports/laudo.docx',
            fileName: 'aimob-laudo-8b80ef69.docx',
            mediaType:
              'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
            sha256,
            sizeBytes: 2048,
          };
        case 'report_pdf_converters':
          return {
            converters: [],
            unavailableReason: 'Nenhum conversor de PDF foi encontrado.',
            pdfa: {
              converter: null,
              flavour: null,
              notice: 'Instale o LibreOffice para gerar o laudo em PDF/A-2b.',
              validator: null,
              validatorNotice: 'O veraPDF (com Java) não foi encontrado.',
            },
          };
        case 'generate_report_pdf':
        case 'generate_report_pdfa':
        case 'list_report_pdfs': {
          const pdf = {
            id: reportPdfId,
            reportId,
            docxSha256: sha256,
            artifact: {
              path: `sha256/${'b'.repeat(64)}.pdf`,
              sha256: 'b'.repeat(64),
              mediaType: 'application/pdf',
              sizeBytes: 1024,
            },
            converter: 'libreoffice',
            converterVersion: '24.2.7.2',
            createdAt: '2026-11-21T10:20:00Z',
            pdfa:
              command === 'generate_report_pdfa'
                ? { flavour: '2b', result: 'nao_validado', validator: null, report: null }
                : null,
          };
          return command === 'list_report_pdfs' ? [pdf] : pdf;
        }
        case 'open_report_pdfa_report':
          return {
            path: 'C:/AppData/preview/reports/laudo-validacao-pdfa.json',
            fileName: 'aimob-laudo-8b80ef69-validacao-pdfa.json',
            mediaType: 'application/json',
            sha256: 'c'.repeat(64),
            sizeBytes: 512,
          };
        case 'open_report_pdf':
          return {
            path: 'C:/AppData/preview/reports/laudo.pdf',
            fileName: 'aimob-laudo-8b80ef69.pdf',
            mediaType: 'application/pdf',
            sha256: 'b'.repeat(64),
            sizeBytes: 1024,
          };
        case 'export_backup':
          return {
            exported: true,
            path: 'C:/Backups/aimob-backup.zip',
            sha256,
            sizeBytes: 16384,
            manifest: {
              formatVersion: 1,
              appVersion: '0.1.0',
              createdAt: '2026-11-21T10:15:00Z',
              files: [
                {
                  path: 'aimob.db',
                  kind: 'database',
                  sha256,
                  sizeBytes: 12288,
                },
              ],
              counts: {
                appraisals: 1,
                revisions: 1,
                executions: 0,
                framingReviews: 0,
                decisions: 0,
                reports: 0,
                blobs: 0,
              },
            },
          };
        case 'appraisal_deletion_impact':
          return {
            revisions: 3,
            executions: 2,
            framingReviews: 1,
            decisions: 1,
            reports: 1,
            reportPdfs: 1,
          };
        case 'inspect_backup':
          return {
            selected: true,
            sourcePath: 'C:/Backups/aimob-backup.zip',
            manifest: {
              formatVersion: 1,
              appVersion: '0.1.0',
              createdAt: '2026-11-21T10:15:00Z',
              files: [],
              counts: {
                appraisals: 1,
                revisions: 1,
                executions: 0,
                framingReviews: 0,
                decisions: 0,
                reports: 0,
                blobs: 0,
              },
            },
          };
        case 'get_app_info':
          return { appVersion: '0.1.0', engineVersion: 'aimob-engine:0.1.0', schemaVersion: 4 };
        case 'export_diagnostic':
          return {
            exported: true,
            path: 'C:/Diagnosticos/aimob-diagnostico.zip',
            sizeBytes: 1024,
            manifest: {
              formatVersion: 1,
              appVersion: '0.1.0',
              engineVersion: 'aimob-engine:0.1.0',
              schemaVersion: 2,
              supportedSchemaVersion: 2,
              os: 'windows',
              arch: 'x86_64',
              createdAt: '2026-12-10T10:15:00Z',
              counts: null,
              databaseError: 'integrity',
              logFiles: ['logs/aimob.2026-12-10.log'],
            },
          };
        case 'restore_backup':
          return {
            restored: true,
            sourcePath: 'C:/Backups/aimob-backup.zip',
            safetyBackupPath: 'C:/AppData/backups/aimob-pre-restore.zip',
            manifest: {
              formatVersion: 1,
              appVersion: '0.1.0',
              createdAt: '2026-11-21T10:15:00Z',
              files: [
                {
                  path: 'aimob.db',
                  kind: 'database',
                  sha256,
                  sizeBytes: 12288,
                },
              ],
              counts: {
                appraisals: 1,
                revisions: 1,
                executions: 0,
                framingReviews: 0,
                decisions: 0,
                reports: 0,
                blobs: 0,
              },
            },
          };
        default:
          return null;
      }
    });

    const client = createTauriClient(invoker);

    const profile = await client.getLocalProfile();
    expect(profile.evaluatorName).toBe('Ana Mendes');

    await client.saveLocalProfile({
      evaluatorName: 'Ana Mendes',
      professionalRegistration: 'CREA-DF 12345/D',
      officeName: 'Mendes Engenharia',
      city: 'Brasília',
    });
    expect(invoker).toHaveBeenCalledWith('save_local_profile', {
      input: {
        evaluatorName: 'Ana Mendes',
        professionalRegistration: 'CREA-DF 12345/D',
        officeName: 'Mendes Engenharia',
        city: 'Brasília',
      },
    });

    const appraisals = await client.listAppraisals();
    expect(appraisals).toHaveLength(1);
    expect(appraisals[0]?.document.title).toBe('Avaliação demonstrativa');

    const readiness = await client.reportReadiness(appraisalId, decisionId, 'full');
    expect(readiness.canGenerate).toBe(false);
    expect(readiness.requirements[0]?.target).toEqual({
      kind: 'field',
      field: 'methodJustification',
    });
    expect(invoker).toHaveBeenCalledWith('report_readiness', {
      appraisalId,
      decisionId,
      reportKind: 'full',
    });

    const report = await client.generateReportDocx(appraisalId, decisionId, 'simplified');
    expect(report.status).toBe('ready');
    expect(report.seal).toEqual({ assemblyVersion: 3, modality: 'simplified' });
    expect(invoker).toHaveBeenCalledWith('generate_report_docx', {
      appraisalId,
      decisionId,
      reportKind: 'simplified',
    });

    const exported = await client.exportReportDocx(reportId);
    expect(exported.exported).toBe(true);
    expect(invoker).toHaveBeenCalledWith('export_report_docx', {
      reportId,
      destinationPath: null,
    });

    const opened = await client.openReportDocx(reportId);
    expect(opened.fileName).toBe('aimob-laudo-8b80ef69.docx');
    expect(invoker).toHaveBeenCalledWith('open_report_docx', { reportId });

    const converters = await client.reportPdfConverters();
    expect(converters.unavailableReason).toContain('Nenhum conversor');
    const pdf = await client.generateReportPdf(reportId, 'libreoffice');
    expect(pdf.docxSha256).toBe(sha256);
    expect(invoker).toHaveBeenCalledWith('generate_report_pdf', {
      reportId,
      converter: 'libreoffice',
    });
    await client.generateReportPdf(reportId);
    expect(invoker).toHaveBeenCalledWith('generate_report_pdf', { reportId, converter: null });
    expect(await client.listReportPdfs(reportId)).toHaveLength(1);
    expect(invoker).toHaveBeenCalledWith('list_report_pdfs', { reportId });
    const openedPdf = await client.openReportPdf(reportPdfId);
    expect(openedPdf.mediaType).toBe('application/pdf');
    expect(invoker).toHaveBeenCalledWith('open_report_pdf', { reportPdfId });
    expect(converters.pdfa.notice).toContain('LibreOffice');
    const pdfa = await client.generateReportPdfa(reportId);
    expect(pdfa.pdfa?.result).toBe('nao_validado');
    expect(invoker).toHaveBeenCalledWith('generate_report_pdfa', { reportId });
    const openedReport = await client.openReportPdfaReport(reportPdfId);
    expect(openedReport.mediaType).toBe('application/json');
    expect(invoker).toHaveBeenCalledWith('open_report_pdfa_report', { reportPdfId });

    const exportedBackup = await client.exportBackup();
    expect(exportedBackup.exported).toBe(true);
    expect(exportedBackup.manifest?.counts.appraisals).toBe(1);
    expect(invoker).toHaveBeenCalledWith('export_backup', { destinationPath: null });

    const inspected = await client.inspectBackup();
    expect(inspected.manifest?.createdAt).toBe('2026-11-21T10:15:00Z');
    expect(invoker).toHaveBeenCalledWith('inspect_backup', { sourcePath: null });

    const impact = await client.appraisalDeletionImpact(appraisalId);
    expect(impact.decisions).toBe(1);
    expect(invoker).toHaveBeenCalledWith('appraisal_deletion_impact', { appraisalId });

    const restoredBackup = await client.restoreBackup('C:/Backups/aimob-backup.zip');
    expect(restoredBackup.restored).toBe(true);
    expect(restoredBackup.safetyBackupPath).toBe('C:/AppData/backups/aimob-pre-restore.zip');
    expect(invoker).toHaveBeenCalledWith('restore_backup', {
      sourcePath: 'C:/Backups/aimob-backup.zip',
    });

    const diagnostic = await client.exportDiagnostic();
    expect(diagnostic.manifest?.databaseError).toBe('integrity');
    expect(diagnostic.manifest?.logFiles).toEqual(['logs/aimob.2026-12-10.log']);
    expect(invoker).toHaveBeenCalledWith('export_diagnostic', { destinationPath: null });

    const appInfo = await client.getAppInfo();
    expect(appInfo).toEqual({
      appVersion: '0.1.0',
      engineVersion: 'aimob-engine:0.1.0',
      schemaVersion: 4,
    });
    expect(invoker).toHaveBeenCalledWith('get_app_info', undefined);
  });

  it('normaliza erros estruturados do backend DesktopError para AimobClientError', async () => {
    const client = createTauriClient(async () => {
      throw { code: 'conflict', message: 'A avaliação foi alterada em outra revisão.' };
    });

    let caught: unknown;
    try {
      await client.getLocalProfile();
    } catch (error) {
      caught = error;
    }
    expect(caught).toBeInstanceOf(AimobClientError);
    expect((caught as AimobClientError).code).toBe('conflict');
    expect((caught as AimobClientError).message).toBe(
      'A avaliação foi alterada em outra revisão.',
    );
  });
});

describe('MemoryAimobClient', () => {
  it('gerencia perfil local, CRUD com revisão otimista, decisão e laudo DOCX', async () => {
    const client = createMemoryClient();

    const savedProfile = await client.saveLocalProfile({
      evaluatorName: 'Carlos Silva',
      professionalRegistration: 'CAU-SP A12345-6',
      officeName: 'Silva Avaliações',
      city: 'São Paulo',
    });
    expect(savedProfile.evaluatorName).toBe('Carlos Silva');

    const created = await client.createAppraisal(newDocument(true));
    expect(created.revision).toBe(1);

    const updated = await client.updateAppraisal(
      created.id,
      1,
      { ...created.document, title: 'Avaliação Atualizada' },
      'Ajuste de título da avaliação.',
    );
    expect(updated.revision).toBe(2);

    await expect(
      client.updateAppraisal(created.id, 1, created.document, 'Revisão desatualizada.'),
    ).rejects.toBeInstanceOf(AimobClientError);

    const history = await client.listAppraisalHistory(created.id);
    expect(history).toHaveLength(2);
    expect(history[0]?.revision).toBe(2);

    const decision = await client.recordDecision(created.id, {
      executionId: '4a77d372-31db-4129-8761-0dcb4a8419ff',
      subjectId: created.document.subjects[0]!.id,
      value: '6800.00',
      justification: 'Valor adotado com base na média ajustada do modelo.',
    });
    expect(decision.document.professionalName).toBe('Carlos Silva');

    // Os itens exigidos vêm do perfil no núcleo; o cliente em memória não os simula.
    const full = await client.reportReadiness(created.id, decision.id, 'full');
    expect(full).toMatchObject({ requirements: [], refusals: [], canGenerate: true });

    const report = await client.generateReportDocx(created.id, decision.id, 'simplified');
    expect(report.status).toBe('ready');
    expect(report.seal?.modality).toBe('simplified');

    const exported = await client.exportReportDocx(report.id);
    expect(exported.exported).toBe(true);

    const opened = await client.openReportDocx(report.id);
    expect(opened.fileName).toContain('.docx');

    await client.deleteAppraisal(created.id);
    expect(await client.listAppraisals()).toEqual([]);
  });
});
