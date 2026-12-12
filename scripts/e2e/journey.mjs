// Roteiro do teste de fumaça: o caminho feliz de uma avaliação no aplicativo empacotado.
//
// A interface é dirigida onde o teste de fumaça ganha com ela (inicialização do bundle, perfil,
// lista de avaliações, exclusão, backup e restauração pelos botões, com o diálogo nativo
// respondido pelo gancho do build `e2e`). As etapas técnicas do caso (importação, regressão,
// enquadramento, decisão e laudo) passam pela mesma ponte IPC da WebView que a interface usa,
// com os mesmos argumentos: o que se testa aqui é o executável, não cada formulário.
// Uma segunda abertura, sobre os mesmos dados, confere a varredura de arquivos órfãos.

import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { runClientContract } from './client-contract.mjs';
import { assertOpeningSweep } from './opening-sweep.mjs';
import { waitFor, xpathLiteral } from './webdriver.mjs';

const PROFILE = {
  evaluatorName: 'Ana Mendes',
  professionalRegistration: 'CREA-DF 12345/D',
  officeName: 'Mendes Engenharia',
  city: 'Brasília',
};

const button = label => `//button[normalize-space()=${xpathLiteral(label)}]`;
const caseButton = title => `//button[contains(@class,'runtime-case')][.//strong[normalize-space()=${xpathLiteral(title)}]]`;
const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');

function assert(condition, message) {
  if (!condition) throw new Error(`Falha no roteiro: ${message}`);
}

/** Backups periódicos gravados na pasta padrão, dentro do diretório de dados isolado. */
function periodicBackups(dataDir) {
  return readdirSync(join(dataDir, 'backups')).filter(name => name.startsWith('aimob-periodic-'));
}

/** Chama um comando Tauri pela ponte IPC da própria WebView e devolve o resultado ou o erro. */
function ipc(session) {
  return async (command, args = {}) => {
    const outcome = await session.executeAsync(
      `const [command, args, done] = arguments;
       window.__TAURI_INTERNALS__.invoke(command, args).then(
         value => done({ ok: true, value }),
         error => done({ ok: false, error: typeof error === 'string' ? error : JSON.stringify(error) }),
       );`,
      [command, args],
    );
    if (!outcome?.ok) throw new Error(`IPC ${command} falhou: ${outcome?.error ?? 'sem resposta'}`);
    return outcome.value;
  };
}

function step(log, label) {
  log(`→ ${label}`);
}

/** Erros que a WebView acumulou desde o último carregamento da página (o recarregamento zera). */
async function assertNoWebViewErrors(session, moment) {
  const errors = await waitFor('a captura de erros do build e2e', () =>
    session.execute('return window.__AIMOB_E2E_ERRORS__;'),
  );
  assert(
    errors.length === 0,
    `erros na WebView ${moment}:\n${errors.map(error => `  [${error.kind}] ${error.detail}`).join('\n')}`,
  );
}

async function saveProfileThroughUi(session) {
  await session.click(button('Perfil do Avaliador'));
  const field = label => `//label[normalize-space(text())=${xpathLiteral(label)}]/input`;
  await session.type(field('Nome do profissional'), PROFILE.evaluatorName);
  await session.type(field('Registro CREA/CAU'), PROFILE.professionalRegistration);
  await session.type(field('Escritório'), PROFILE.officeName);
  await session.type(field('Cidade'), PROFILE.city);
  await session.click(button('Salvar perfil'));
  await session.text(`//span[normalize-space()=${xpathLiteral(`${PROFILE.evaluatorName} · ${PROFILE.professionalRegistration}`)}]`);
}

async function importSample(call, appraisal, csv) {
  const input = {
    csv,
    mapping: { version: 1, idColumn: 'id', stateColumn: null, justificationColumn: null, stateEncoding: 'canonical' },
    mode: 'merge',
  };
  const justification = 'Importação da amostra de mercado do teste de fumaça.';
  const base = { appraisalId: appraisal.id, expectedRevision: appraisal.revision, input, decisions: [], justification };
  const preview = await call('preview_sample_import', base);
  assert(preview.canConfirm, 'a prévia da importação não pode ser confirmada');
  return call('confirm_sample_import', { ...base, previewHash: preview.hash });
}

/** Vistoria, fotografia e endereço de cada dado: o que o laudo completo exige do caso. */
async function recordInspection(call, appraisal, photoPath) {
  const subjectId = appraisal.document.subjects[0].id;
  const evidence = await call('upload_evidence', {
    input: {
      appraisalId: appraisal.id,
      expectedRevision: appraisal.revision,
      subjectIds: [subjectId],
      origin: 'Vistoria presencial com registro fotográfico',
      originalName: 'fachada.png',
      mediaType: 'image/png',
      filePath: photoPath,
    },
  });
  const document = structuredClone(appraisal.document);
  document.evidence = [...(document.evidence ?? []), evidence];
  for (const element of document.sample) {
    element.address = `Quadra SQN 210, elemento ${element.id}`;
    element.observedLocally = true;
    element.photoEvidenceIds = [evidence.id];
  }
  const dossier = document.subjects[0].dossier;
  dossier.inspection = {
    status: 'performed',
    performedAt: '2026-11-20',
    responsible: PROFILE.evaluatorName,
    reason: '',
    limitations: 'Sem acesso à cobertura.',
    evidenceIds: [evidence.id],
  };
  dossier.characterization.valueOrigins = Object.fromEntries(
    document.variables.map(variable => [variable.key, 'inspection']),
  );
  const updated = await call('update_appraisal', {
    appraisalId: appraisal.id,
    expectedRevision: appraisal.revision,
    document,
    justification: 'Registro de vistoria e fotografia da fachada.',
  });
  return { updated, evidence, subjectId };
}

/** Regressão, veredito de coerência sobre ela e nova execução sobre a revisão com o veredito. */
async function runRegression(call, appraisal) {
  const run = revision => call('run_method', { appraisalId: appraisal.id, method: 'regression', expectedRevision: revision });
  const first = await run(appraisal.revision);
  assert(first.status === 'completed', `regressão terminou como ${first.status}`);
  const document = structuredClone(appraisal.document);
  document.modelCoherence = [{
    variable: 'area',
    verdict: 'coherent',
    justification: 'Sinal e elasticidade da área coerentes com o mercado local.',
    executionId: first.id,
    resultHash: first.resultHash,
  }];
  const updated = await call('update_appraisal', {
    appraisalId: appraisal.id,
    expectedRevision: appraisal.revision,
    document,
    justification: 'Coerência do modelo registrada.',
  });
  const execution = await run(updated.revision);
  assert(execution.resultHash === first.resultHash, 'a regressão não é reprodutível');
  return execution;
}

const DIAGNOSTICS = [
  ['normality', 'graphical', 'NBR2-A.2'],
  ['homoscedasticity', 'graphical', 'NBR2-A.2'],
  ['influence', 'graphical', 'NBR2-A.2'],
  ['autocorrelation', 'graphical', 'NBR2-A.2.1.4'],
  ['multicollinearity', 'graphical', 'NBR2-A.2'],
  ['outliers', 'graphical', 'NBR2-A.2'],
  ['robust_comparison', 'manual', 'NBR2-A.2'],
];

const ADDITIONAL_REQUIREMENTS = [
  'full_report_modality',
  'model_market_coherence_and_elasticities',
  'complete_market_addresses_and_sources',
  'adopted_central_tendency',
];

function recordFraming(call, appraisalId, execution, subjectId, evidenceId) {
  const statement = (justification, reference) => ({ justification, references: [reference], evidenceIds: [evidenceId] });
  return call('record_framing_review', {
    appraisalId,
    input: {
      executionId: execution.id,
      subjectId,
      resultHash: execution.resultHash,
      snapshotHash: execution.snapshotHash,
      profileHash: execution.result.compliance.profile.profileHash,
      finalGrade: 'III',
      justification: 'Enquadramento em Grau III sustentado pela amostra e pela vistoria.',
      itemJudgments: [
        { itemId: '1', grade: 'III', ...statement('Caracterização completa do avaliando.', 'NBR2-9.2.1-T1:item1') },
        { itemId: '3', grade: 'III', ...statement('Identificação fotográfica e endereço completos.', 'NBR2-9.2.1-T1:item3') },
      ],
      diagnosticReviews: DIAGNOSTICS.map(([key, procedure, reference]) => ({
        key,
        procedure,
        conclusion: 'accepted_with_limitations',
        ...statement(`Conferência técnica do diagnóstico ${key} com exame completo da memória.`, reference),
      })),
      additionalRequirements: ADDITIONAL_REQUIREMENTS.map(key => ({
        key,
        ...statement(`Requisito ${key} conferido integralmente nos autos.`, 'NBR2-9.2.1.1'),
      })),
      precisionJustification: null,
      transformedEstimand: null,
    },
  });
}

async function recordDecision(call, appraisalId, execution, subjectId, framingReviewId) {
  const basis = await call('adoption_basis', { appraisalId, executionId: execution.id, subjectId });
  return call('record_decision', {
    appraisalId,
    input: {
      executionId: execution.id,
      subjectId,
      value: basis.pointEstimate,
      justification: 'Adoção da estimativa de tendência central do modelo linear.',
      framingReviewId,
    },
  });
}

/** Começo comum ao smoke e à jornada: o aplicativo abre vazio e aceita o perfil do avaliador. */
async function openWithProfile(session, log) {
  step(log, 'Aplicativo inicia com o diretório de dados vazio');
  await session.text(`//p[normalize-space()='Nenhuma avaliação cadastrada.']`, 60_000);

  step(log, 'Perfil do avaliador pela interface');
  await saveProfileThroughUi(session);
}

/** Cria a avaliação da fixture pela ponte IPC. */
function createCase(call, fixturesDir) {
  return call('create_appraisal', { document: JSON.parse(readFileSync(join(fixturesDir, 'caso.json'), 'utf8')) });
}

/** A interface recarregada lê do núcleo a avaliação gravada. */
async function assertListedAfterReload(session, title, log) {
  step(log, 'A avaliação aparece na lista após recarregar a interface');
  await assertNoWebViewErrors(session, 'antes do recarregamento');
  await session.refresh();
  await session.element(caseButton(title), 60_000);
}

/**
 * Smoke do gate local: a interface empacotada abre, grava e relê pelo núcleo, sem erro na WebView.
 * O restante do caminho feliz fica com `runJourney`.
 */
export async function runSmoke(session, { fixturesDir, dataDir, log = console.log }) {
  await openWithProfile(session, log);

  step(log, 'A abertura grava o backup periódico e a bancada mostra a data');
  await session.text(`//p[starts-with(normalize-space(),'Último backup periódico:')]`, 60_000);
  const periodic = periodicBackups(dataDir);
  assert(periodic.length === 1, `a abertura deixou ${periodic.length} backups periódicos`);

  step(log, 'Cria a avaliação');
  const created = await createCase(ipc(session), fixturesDir);
  await assertListedAfterReload(session, created.document.title, log);

  step(log, 'Abre a avaliação pela interface');
  await session.click(caseButton(created.document.title));
  await session.element(button('Excluir avaliação'));
  await assertNoWebViewErrors(session, 'depois de abrir a avaliação');
}

/**
 * Roda o roteiro da primeira abertura; `log` recebe o progresso. Lança na primeira divergência.
 * Devolve o que a reabertura confere: o título do caso e os blobs que o banco cita.
 */
export async function runJourney(session, { fixturesDir, dialogDir, log = console.log }) {
  const call = ipc(session);

  await openWithProfile(session, log);

  step(log, 'Cria a avaliação e importa a amostra de fixture');
  const created = await createCase(call, fixturesDir);
  const imported = await importSample(call, created, readFileSync(join(fixturesDir, 'amostra.csv'), 'utf8'));
  assert(imported.document.sample.length === 12, `amostra importada com ${imported.document.sample.length} dados`);
  const { updated, evidence, subjectId } = await recordInspection(call, imported, join(fixturesDir, 'fachada.png'));

  step(log, 'Roda a regressão');
  const execution = await runRegression(call, updated);

  step(log, 'Registra enquadramento e decisão');
  const review = await recordFraming(call, created.id, execution, subjectId, evidence.id);
  const decision = await recordDecision(call, created.id, execution, subjectId, review.id);

  step(log, 'Gera o laudo DOCX e confere o arquivo exportado contra o hash registrado');
  const report = await call('generate_report_docx', { appraisalId: created.id, decisionId: decision.id, reportKind: 'full' });
  assert(report.status === 'ready', `laudo com status ${report.status}`);
  const exported = await call('export_report_docx', { reportId: report.id, destinationPath: null });
  assert(exported.exported && exported.path, 'o laudo não foi exportado');
  assert(existsSync(exported.path), `o laudo exportado não existe em ${exported.path}`);
  const docx = readFileSync(exported.path);
  assert(sha256(docx) === report.artifact.sha256, 'o hash do DOCX exportado difere do registrado');
  assert(exported.sha256 === report.artifact.sha256, 'a exportação informou outro hash');

  const title = created.document.title;
  const caseState = await call('get_appraisal', { appraisalId: created.id });

  await assertListedAfterReload(session, title, log);

  step(log, 'Exporta o backup pela interface');
  await session.click(button('Exportar backup'));
  const exportNotice = await session.text(`//p[@role='status'][starts-with(normalize-space(),'Backup exportado em')]`, 60_000);
  assert(exportNotice.includes(dialogDir), `backup exportado fora do diretório do teste: ${exportNotice}`);

  step(log, 'Exclui a avaliação pela interface');
  await session.click(caseButton(title));
  await session.click(button('Excluir avaliação'));
  await session.click(button('Excluir definitivamente'));
  await session.text(`//p[normalize-space()='Nenhuma avaliação cadastrada.']`);

  step(log, 'Restaura o backup pela interface e confere que a avaliação sobreviveu');
  await session.click(button('Restaurar backup'));
  await session.click(button('Restaurar e substituir'));
  await session.text(`//p[@role='status'][starts-with(normalize-space(),'Backup restaurado')]`, 60_000);
  await session.element(caseButton(title));
  const restored = await call('get_appraisal', { appraisalId: created.id });
  assert(restored.revision === caseState.revision, 'a revisão restaurada difere da exportada');
  assert(restored.documentHash === caseState.documentHash, 'o documento restaurado difere do exportado');
  const reports = await call('list_reports', { appraisalId: created.id });
  assert(
    reports.some(
      ({ record }) => record?.id === report.id && record.artifact?.sha256 === report.artifact.sha256,
    ),
    'o laudo não sobreviveu à restauração',
  );

  step(log, 'Contrato de comportamento do AimobClient contra o núcleo (o mesmo do MemoryAimobClient)');
  await runClientContract(session, log);
  const survivor = await call('get_appraisal', { appraisalId: created.id });
  assert(survivor.revision === caseState.revision, 'o contrato alterou o caso da jornada');

  step(log, 'Nenhum erro no console da WebView');
  await assertNoWebViewErrors(session, 'depois da restauração');
  return { title, citedPaths: [evidence.artifact.path, report.artifact.path] };
}

/** Reabertura sobre os dados da jornada, com um arquivo órfão gravado enquanto o aplicativo estava fechado. */
export async function runReopening(session, { dataDir, title, citedPaths, log = console.log }) {
  step(log, 'Aplicativo reabre com a avaliação na lista');
  await session.element(caseButton(title), 60_000);

  step(log, 'A varredura da abertura remove o arquivo órfão e mantém os citados pelo banco');
  await assertOpeningSweep(dataDir, citedPaths);

  step(log, 'Dentro do intervalo, a reabertura não grava outro backup periódico');
  await waitFor('a conferência do backup periódico terminar', async () =>
    (await ipc(session)('get_periodic_backup')).settled,
  );
  const periodic = periodicBackups(dataDir);
  assert(periodic.length === 1, `a reabertura deixou ${periodic.length} backups periódicos`);
  await assertNoWebViewErrors(session, 'depois da reabertura');
}
