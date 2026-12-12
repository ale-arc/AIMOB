import { mkdirSync, readFileSync, writeFileSync, openSync, closeSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { randomUUID } from 'node:crypto';
import { loadCorpus, sha256 } from './reference-corpus.mjs';
import { verifyCase, verifyRelations, exactCheck } from './reference-verification.mjs';

const OPTIONS = ['--output', '--policy'];
function readOptions(args) {
    const values = {};
    for (let index = 0; index < args.length; index += 2) {
        const name = args[index];
        const value = args[index + 1];
        if (!OPTIONS.includes(name)) {
            throw new Error(`Opção desconhecida: ${name}. Use --output <diretório> ou --policy <arquivo>.`);
        }
        if (name in values) {
            throw new Error(`Opção repetida: ${name}.`);
        }
        if (!value || value.startsWith('--')) {
            throw new Error(`A opção ${name} exige um valor.`);
        }
        values[name] = value;
    }
    return values;
}

// Invalid options stop before the evidence is reserved: no manifest describes a run that never started.
let options;
try {
    options = readOptions(process.argv.slice(2));
} catch (error) {
    console.error(error.message);
    process.exit(1);
}
const output = options['--output'] ?? join('output', 'reference-campaign', randomUUID());
mkdirSync(output, { recursive: true });
// Reserve the evidence before computation; never replace an earlier run.
const manifestFile = openSync(join(output, 'manifest.json'), 'wx');
const manifest = {
    schemaVersion: 1,
    mode: 'local-only',
    status: 'failed',
    createdAt: new Date().toISOString(),
    cases: [],
};

try {
    const corpus = loadCorpus(options['--policy']);
    manifest.policy = {
        version: corpus.policy.version,
        sha256: corpus.policyHash,
        tolerances: corpus.policy.tolerances,
        unqualified: corpus.policy.unqualified,
    };
    manifest.fixtureSha256 = corpus.fixtureHash;
    manifest.independentOracleSha256 = corpus.policy.independentOracleSha256;
    manifest.diagnosticOracleSha256 = corpus.diagnosticOracleHash;
    manifest.serialOracleSha256 = corpus.serialOracleHash;
    manifest.corpusSha256 = sha256(JSON.stringify(corpus.cases));
    const sourcePaths = spawnSync('git', ['ls-files', 'crates', 'packages/contracts', 'normative', 'Cargo.toml', 'Cargo.lock'], { encoding: 'utf8' });
    if (sourcePaths.status !== 0) {
        throw new Error('Não foi possível identificar as fontes do motor/contratos.');
    }
    const files = Object.fromEntries(sourcePaths.stdout.trim().split(/\r?\n/).sort().map(path => [path, sha256(readFileSync(path))]));
    const campaignFiles = Object.fromEntries(
        ['campaign', 'corpus', 'oracles', 'negatives', 'verification'].map(name => {
            const path = `scripts/runtime/reference-${name}.mjs`;
            return [path, sha256(readFileSync(path))];
        }),
    );
    manifest.source = {
        gitCommit: spawnSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).stdout.trim(),
        files,
        sha256: sha256(JSON.stringify(files)),
        campaignFiles,
        adapterSha256: sha256(readFileSync('crates/aimob-core/examples/reference-command.rs')),
    };
    // Sem `-p`: o Cargo seleciona os membros padrão do workspace e unifica as features como o build
    // dos testes. Com `-p aimob-core` as dependências compartilhadas mudariam de features e
    // recompilariam, mais de um minuto a cada gate.
    const execution = spawnSync(
        'cargo',
        ['run', '--quiet', '--locked', '--example', 'reference-command'],
        {
            input: JSON.stringify(corpus.cases.map(({ id, method, document }) => ({ id, method, document }))),
            encoding: 'utf8',
            timeout: 180000,
            maxBuffer: 16 * 1024 * 1024,
        },
    );
    if (execution.status !== 0) {
        throw new Error(execution.stderr || 'O executor Rust não terminou.');
    }
    manifest.executorOutputSha256 = sha256(execution.stdout);
    const records = JSON.parse(execution.stdout);
    if (records.length !== corpus.cases.length || new Set(records.map(record => record.id)).size !== records.length) {
        throw new Error('Executor retornou contagens/identidades inesperadas.');
    }
    manifest.cases = corpus.cases.map(testCase => {
        const record = records.find(item => item.id === testCase.id);
        const verified = verifyCase(testCase, record, corpus.policy.tolerances);
        if (record.status === 'completed') {
            verified.checks.push(exactCheck('replayResultHash', record.replayResultHash, record.resultHash));
        }
        verified.status = verified.checks.every(check => check.passed) ? 'passed' : 'failed';
        return verified;
    });
    manifest.engineVersions = [...new Set(records.flatMap(record => (record.result ? [record.result.engine_version] : [])))];
    manifest.relations = verifyRelations(corpus.relations, records, corpus.policy.tolerances);
    if (!manifest.cases.every(item => item.status === 'passed') || !manifest.relations.every(item => item.passed)) {
        throw new Error('A comparação local encontrou divergência.');
    }
    manifest.status = 'passed';
} catch (error) {
    manifest.error = error.message;
}
writeFileSync(manifestFile, JSON.stringify(manifest, null, 2) + '\n');
closeSync(manifestFile);
console.log(`Campanha ${manifest.status}: ${join(output, 'manifest.json')}`);
if (manifest.status !== 'passed') {
    process.exitCode = 1;
}
