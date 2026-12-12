import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { runAsync, subprocessTest } from '../testing/subprocess.mjs';
import { createHash } from 'node:crypto';
// Assíncrono para os testes rodarem ao mesmo tempo (`test.concurrent`): cada campanha passa quase
// todo o tempo esperando o bun e o executor Rust, e cada uma escreve na sua pasta temporária.
async function runCampaign(output, { args = [], expectedExit = 0, env = process.env } = {}) {
    const run = await runAsync(process.execPath, ['scripts/runtime/reference-campaign.mjs', ...args, '--output', output], { env });
    assert.equal(run.status, expectedExit, run.stderr || run.stdout);
    return JSON.parse(readFileSync(join(output, 'manifest.json'), 'utf8'));
}
subprocessTest.concurrent('campanha local reexecuta o caso de referência preservando exclusões e evidência numérica', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-'));
    const evidence = await runCampaign(output);
    assert.equal(evidence.status, 'passed');
    const original = evidence.cases.find(item => item.id === 'reference-original');
    assert.equal(original.status, 'passed');
    assert.equal(original.result.observation_count, 28);
    assert.ok(Math.abs(original.result.projections[0].point_estimate - 174734.537370467) < 1e-7);
    assert.deepEqual(original.command.element_ids.filter(id => ['A-07', 'A-16'].includes(id)), []);
    assert.ok(original.checks.length > 30);
});
subprocessTest.concurrent('segundo candidato usa transformações nativas e coincide com a referência visível', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-native-'));
    const evidence = await runCampaign(output);
    const native = evidence.cases.find(item => item.id === 'reference-native');
    assert.ok(native, 'Segundo candidato ausente da campanha.');
    assert.equal(native.status, 'passed');
    assert.equal(native.command.transformations.topografia, 'inverse');
    assert.ok(Math.abs(native.result.projections[0].point_estimate - 175548.33) <= .0051);
});
subprocessTest.concurrent('oráculos independentes qualificam OLS, Student t e as quatro covariâncias HC', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-oracle-'));
    const evidence = await runCampaign(output);
    const student = evidence.cases.find(item => item.id === 'worked-student');
    const robust = evidence.cases.find(item => item.id === 'worked-hc');
    assert.ok(student && robust, 'Oráculos trabalhados ausentes.');
    assert.equal(student.status, 'passed');
    assert.equal(robust.status, 'passed');
    assert.ok(Math.abs(student.result.projections[0].prediction_interval.high - 7.65605204989135) < 1e-7);
    for (const kind of ['HC0', 'HC1', 'HC2', 'HC3'])
        assert.ok(robust.checks.some(check => check.path.includes(`estimators.${kind}.covarianceMatrix`)));
});
subprocessTest.concurrent('oráculo de diagnósticos qualifica normalidade, BP/Koenker, White, DW, influência, VIF e Wald F robusto', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-diagnostics-'));
    const evidence = await runCampaign(output);
    assert.match(evidence.diagnosticOracleSha256, /^[0-9a-f]{64}$/);
    const worked = evidence.cases.find(item => item.id === 'worked-diagnostics');
    assert.ok(worked, 'Caso de diagnósticos ausente.');
    assert.equal(worked.status, 'passed');
    // square(d) = d: the White auxiliary keeps 5 of the 6 raw terms.
    assert.equal(worked.result.diagnostics.homoscedasticity.details.tests.white.auxiliary_rank, 5);
    for (const id of ['worked-student', 'worked-hc', 'worked-diagnostics', 'reference-original', 'reference-native']) {
        const paths = evidence.cases.find(item => item.id === id).checks.map(check => check.path);
        for (const path of ['result.diagnostics.homoscedasticity.details.tests.white.statistic', 'result.diagnostics.homoscedasticity.p_value', 'result.diagnostics.autocorrelation.statistic',
            'result.diagnostics.normality.statistic', 'result.observations.0.cooks_distance', ...['HC0', 'HC1', 'HC2', 'HC3'].map(kind => `result.robust_inference.estimators.${kind}.jointTest.pValue`)])
            assert.ok(paths.includes(path), `${id}: ${path}`);
    }
});
subprocessTest.concurrent('campanha confere o empate exato |r| = 2 como resíduo discrepante e sugestão', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-tie-'));
    const evidence = await runCampaign(output);
    const tie = evidence.cases.find(item => item.id === 'worked-outlier-tie');
    assert.equal(tie?.status, 'passed');
    const [outlier] = tie.result.diagnostics.outliers.details.occurrences;
    assert.deepEqual([outlier.element_id, Math.abs(outlier.statistic)], ['WORKED-1', 2]);
    const paths = tie.checks.map(check => check.path);
    for (const path of ['result.diagnostics.outliers.statistic', 'result.sanitation_suggestions.families.0.operator', 'result.sanitation_suggestions.families.0.suggestions.0.element_id'])
        assert.ok(paths.includes(path), path);
});
subprocessTest.concurrent('oráculo de diagnósticos alterado sem novo hash recusa a campanha', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-diagnostics-hash-'));
    const policy = JSON.parse(readFileSync('test/reference/linear-policy.v1.json', 'utf8'));
    const oracle = JSON.parse(readFileSync(policy.diagnosticOracle, 'utf8'));
    oracle['worked-diagnostics'].diagnostics.normality.p_value = 0.5;
    policy.diagnosticOracle = join(output, 'diagnostics.json');
    writeFileSync(policy.diagnosticOracle, JSON.stringify(oracle, null, 2) + '\n');
    const policyPath = join(output, 'policy.json');
    writeFileSync(policyPath, JSON.stringify(policy));
    const evidence = await runCampaign(output, { args: ['--policy', policyPath], expectedExit: 1 });
    assert.equal(evidence.error, 'O oráculo de diagnósticos não corresponde ao hash pré-registrado.');
});
subprocessTest.concurrent('campanha recusa um diagnóstico perturbado além da tolerância', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-diagnostics-negative-'));
    const policy = JSON.parse(readFileSync('test/reference/linear-policy.v1.json', 'utf8'));
    const oracle = JSON.parse(readFileSync(policy.diagnosticOracle, 'utf8'));
    oracle['reference-original'].diagnostics.homoscedasticity.details.tests.white.statistic += 1e-6;
    const bytes = JSON.stringify(oracle);
    policy.diagnosticOracle = join(output, 'diagnostics.json');
    policy.diagnosticOracleSha256 = createHash('sha256').update(bytes).digest('hex');
    writeFileSync(policy.diagnosticOracle, bytes);
    const policyPath = join(output, 'policy.json');
    writeFileSync(policyPath, JSON.stringify(policy));
    const evidence = await runCampaign(output, { args: ['--policy', policyPath], expectedExit: 1 });
    const failed = evidence.cases.find(item => item.id === 'reference-original').checks.filter(check => !check.passed).map(check => check.path);
    assert.deepEqual(failed, ['result.diagnostics.homoscedasticity.details.tests.white.statistic']);
});
subprocessTest.concurrent('oráculo serial qualifica o BG LM(1) na ordem declarada e preserva a leitura sob permutação', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-serial-'));
    const evidence = await runCampaign(output);
    assert.match(evidence.serialOracleSha256, /^[0-9a-f]{64}$/);
    for (const id of ['worked-serial', 'worked-serial-permuted', 'worked-serial-diagnostics'])
        assert.equal(evidence.cases.find(item => item.id === id)?.status, 'passed', id);
    const decisions = ['worked-serial', 'worked-serial-diagnostics'].map(id => evidence.cases.find(item => item.id === id).result.diagnostics.autocorrelation.details.tests.breusch_godfrey.conditional_hypothesis_result);
    assert.deepEqual(decisions, ['not_rejected', 'rejected']);
    const permutation = evidence.relations.filter(check => check.right === 'worked-serial-permuted');
    assert.equal(permutation.filter(check => check.comparison === 'equal').length, 5);
    assert.ok(permutation.every(check => check.passed));
});
subprocessTest.concurrent('campanha recusa um valor-p BG perturbado além da tolerância', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-serial-negative-'));
    const policy = JSON.parse(readFileSync('test/reference/linear-policy.v1.json', 'utf8'));
    const oracle = JSON.parse(readFileSync(policy.serialOracle, 'utf8'));
    oracle['worked-serial-diagnostics'].expected.diagnostics.autocorrelation.details.tests.breusch_godfrey.p_value += 1e-6;
    const bytes = JSON.stringify(oracle);
    policy.serialOracle = join(output, 'serial.json');
    policy.serialOracleSha256 = createHash('sha256').update(bytes).digest('hex');
    writeFileSync(policy.serialOracle, bytes);
    const policyPath = join(output, 'policy.json');
    writeFileSync(policyPath, JSON.stringify(policy));
    const evidence = await runCampaign(output, { args: ['--policy', policyPath], expectedExit: 1 });
    const failed = evidence.cases.find(item => item.id === 'worked-serial-diagnostics').checks.filter(check => !check.passed).map(check => check.path);
    assert.deepEqual(failed, ['result.diagnostics.autocorrelation.details.tests.breusch_godfrey.p_value']);
});
subprocessTest.concurrent('campanha distingue degeneração, falhas de domínio e identidade exata', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-domain-'));
    const evidence = await runCampaign(output);
    for (const id of ['perfect-fit', 'constant-y', 'inverse-zero', 'singular', 'duplicate-id'])
        assert.equal(evidence.cases.find(item => item.id === id)?.status, 'passed', id);
    const perfect = evidence.cases.find(item => item.id === 'perfect-fit');
    assert.equal(perfect.result.f_statistic, null);
    assert.equal(perfect.result.diagnostics.numeric_availability.unavailable_reason, 'Variância residual nula ou abaixo da resolução numérica.');
});
subprocessTest.concurrent('busca seleciona a raiz do caso trabalhado e mudanças de exclusão, confiança e IDs mudam a prova', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-search-'));
    const evidence = await runCampaign(output);
    const search = evidence.cases.find(item => item.id === 'worked-search');
    assert.ok(search, 'Busca ausente.');
    assert.equal(search.result.candidates[0].variables[0].transform, 'sqrt');
    assert.equal(search.result.evaluated_candidates, 4);
    assert.ok(evidence.relations.length >= 6);
    assert.ok(evidence.relations.every(check => check.passed));
    assert.equal(evidence.cases.find(item => item.id === 'reference-all-rows').result.observation_count, 30);
});
subprocessTest.concurrent('oráculo publicado com LF mantém o hash pré-registrado em Windows', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-lf-'));
    const policy = JSON.parse(readFileSync('test/reference/linear-policy.v1.json', 'utf8'));
    const bytes = readFileSync(policy.independentOracle, 'utf8').replaceAll('\r\n', '\n');
    policy.independentOracle = join(output, 'oracle-lf.json');
    writeFileSync(policy.independentOracle, bytes);
    const policyPath = join(output, 'policy.json');
    writeFileSync(policyPath, JSON.stringify(policy));
    await runCampaign(output, { args: ['--policy', policyPath] });
});
subprocessTest.concurrent('trocar um ID da amostra não pode preservar o aceite da referência', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-id-'));
    const policy = JSON.parse(readFileSync('test/reference/linear-policy.v1.json', 'utf8'));
    const fixture = JSON.parse(readFileSync(policy.fixture, 'utf8'));
    fixture.sample[0].id = 'CHANGED-ID';
    const bytes = JSON.stringify(fixture);
    policy.fixture = join(output, 'fixture.json');
    policy.fixtureSha256 = createHash('sha256').update(bytes).digest('hex');
    writeFileSync(policy.fixture, bytes);
    const policyPath = join(output, 'policy.json');
    writeFileSync(policyPath, JSON.stringify(policy));
    const evidence = await runCampaign(output, { args: ['--policy', policyPath], expectedExit: 1 });
    assert.ok(evidence.cases.find(item => item.id === 'reference-original').checks.some(check => check.path === 'result.observations.0.element_id' && !check.passed));
});
subprocessTest.concurrent('campanha recusa uma referência monetária perturbada além da tolerância', async () => {
    const output = mkdtempSync(join(tmpdir(), 'aimob-reference-negative-'));
    const policy = JSON.parse(readFileSync('test/reference/linear-policy.v1.json', 'utf8'));
    const fixture = JSON.parse(readFileSync(policy.fixture, 'utf8'));
    fixture.models[0].expected.estimate += 1;
    const bytes = JSON.stringify(fixture);
    policy.fixture = join(output, 'changed-fixture.json');
    policy.fixtureSha256 = createHash('sha256').update(bytes).digest('hex');
    writeFileSync(policy.fixture, bytes);
    const policyPath = join(output, 'policy.json');
    writeFileSync(policyPath, JSON.stringify(policy));
    const evidence = await runCampaign(output, { args: ['--policy', policyPath], expectedExit: 1 });
    assert.equal(evidence.status, 'failed');
    assert.ok(evidence.cases[0].checks.some(check => check.path === 'result.projections.0.point_estimate' && !check.passed));
});
subprocessTest.concurrent('opção desconhecida, repetida ou sem valor é recusada pelo nome, sem criar manifesto', async () => {
    const output = join(mkdtempSync(join(tmpdir(), 'aimob-reference-options-')), 'evidence');
    for (const [args, message] of [[['--desconhecida'], /Opção desconhecida: --desconhecida/], [['--policy'], /A opção --policy exige um valor/], [['--output', 'outro'], /Opção repetida: --output/]]) {
        const run = await runAsync(process.execPath, ['scripts/runtime/reference-campaign.mjs', '--output', output, ...args]);
        assert.equal(run.status, 1);
        assert.match(run.stderr, message);
        assert.equal(existsSync(output), false);
    }
});
