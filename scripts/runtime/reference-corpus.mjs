import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { independentCases, numericChecks, serialCases } from './reference-oracles.mjs';
import { domainCases } from './reference-negatives.mjs';
export const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');
const subjectId = '61300000-0000-4000-8000-000000000001';
export function loadCorpus(policyPath = 'test/reference/linear-policy.v1.json') {
    const policyBytes = readFileSync(policyPath), policy = JSON.parse(policyBytes);
    const fixtureBytes = readFileSync(policy.fixture);
    if (sha256(fixtureBytes) !== policy.fixtureSha256)
        throw new Error('A amostra de referência não corresponde ao hash pré-registrado.');
    const oracleBytes = readFileSync(policy.independentOracle);
    if (sha256(oracleBytes) !== policy.independentOracleSha256)
        throw new Error('O oráculo independente não corresponde ao hash pré-registrado.');
    const diagnosticBytes = readFileSync(policy.diagnosticOracle);
    if (sha256(diagnosticBytes) !== policy.diagnosticOracleSha256)
        throw new Error('O oráculo de diagnósticos não corresponde ao hash pré-registrado.');
    const serialBytes = readFileSync(policy.serialOracle);
    if (sha256(serialBytes) !== policy.serialOracleSha256)
        throw new Error('O oráculo serial não corresponde ao hash pré-registrado.');
    const fixture = JSON.parse(fixtureBytes), reference = fixture.models[0].expected;
    const document = { title: 'Campanha de referência — modelo original', purpose: 'Validação computacional delimitada', objective: 'Reprodução do modelo original com coluna auxiliar explícita, sem laudo.', baseDate: '2026-10-03',
        dependent: { key: 'valor_total', label: 'Valor total', unit: 'R$', representation: 'quantitative' },
        variables: [{ key: 'area', label: 'Área Terreno', unit: 'm²', representation: 'quantitative' }, { key: 'topografia', label: 'Topografia original', unit: 'código', representation: 'allocated_code' }, { key: 'topografia_inv2', label: '1/Topografia² (auxiliar)', unit: '1/código²', representation: 'quantitative' }, { key: 'localizacao', label: 'Localização', unit: 'código', representation: 'allocated_code' }],
        subjects: [{ id: subjectId, designation: 'Avaliando da referência', values: { ...fixture.subject, topografia_inv2: 1 / fixture.subject.topografia ** 2 } }],
        sample: fixture.sample.map(row => ({ id: row.id, values: { ...row.values, topografia_inv2: 1 / row.values.topografia ** 2 }, excluded: row.excluded, justification: row.excluded ? fixture.exclusions.reason : '', source: 'Amostra de referência' })),
        independentVariables: ['area', 'topografia_inv2', 'localizacao'], transformations: { area: 'sqrt', topografia_inv2: 'identity', localizacao: 'square' }, dependentTransformation: 'sqrt', confidenceLevel: fixture.confidenceLevel, factors: null };
    const checks = [{ path: 'status', expected: 'completed' }, { path: 'result.observation_count', expected: 28 }, { path: 'result.degrees_of_freedom', expected: 24 },
        { path: 'command.element_ids', expected: reference.observations.map(row => row.id) },
        { path: 'result.projections.0.subject_property_id', expected: subjectId }, { path: 'result.confidence_level', expected: .8 },
        { path: 'result.r_squared', expected: reference.rSquared, tolerance: 'statistic' }, { path: 'result.f_statistic', expected: reference.f, tolerance: 'statistic' },
        { path: 'result.anova.residual.sum_squares', expected: reference.sse, tolerance: 'anova' },
        { path: 'result.fit_statistics.residual_standard_error', expected: reference.residualStandardError, tolerance: 'statistic' },
        { path: 'result.projections.0.point_estimate', expected: reference.estimate, tolerance: 'money' },
        { path: 'result.projections.0.confidence_interval.low', expected: reference.confidenceInterval.low, tolerance: 'money' },
        { path: 'result.projections.0.confidence_interval.high', expected: reference.confidenceInterval.high, tolerance: 'money' }];
    for (const [key, value] of Object.entries(reference.coefficients))
        checks.push({ path: `result.coefficients.${key}`, expected: value, tolerance: 'coefficient' });
    reference.observations.forEach((row, index) => {
        checks.push({ path: `result.observations.${index}.element_id`, expected: row.id });
        for (const [field, source] of [['transformed_fitted', 'fittedTransformed'], ['transformed_residual', 'residualTransformed'], ['fitted_original', 'fittedOriginal']])
            checks.push({ path: `result.observations.${index}.${field}`, expected: row[source], tolerance: field === 'fitted_original' ? 'money' : 'vector' });
    });
    const nativeReference = fixture.models[1].expected;
    const nativeDocument = { ...document, title: 'Campanha de referência — modelo nativo', independentVariables: ['area', 'topografia', 'localizacao'], transformations: fixture.models[1].transformations };
    const nativeChecks = [{ path: 'status', expected: 'completed' }, { path: 'result.observation_count', expected: 28 }, { path: 'command.element_ids', expected: reference.observations.map(row => row.id) },
        { path: 'command.transformations', expected: fixture.models[1].transformations },
        { path: 'result.r_squared', expected: nativeReference.rSquared, tolerance: 'displayedR2' },
        { path: 'result.f_statistic', expected: nativeReference.f, tolerance: 'displayedF' },
        { path: 'result.projections.0.point_estimate', expected: nativeReference.estimate, tolerance: 'displayedMoney' },
        { path: 'result.projections.0.confidence_interval.low', expected: nativeReference.confidenceInterval.low, tolerance: 'displayedMoney' },
        { path: 'result.projections.0.confidence_interval.high', expected: nativeReference.confidenceInterval.high, tolerance: 'displayedMoney' }];
    const independent = independentCases(JSON.parse(oracleBytes), JSON.parse(diagnosticBytes));
    checks.push(...numericChecks(independent.references['reference-original']), ...numericChecks(independent.diagnostics['reference-original']));
    nativeChecks.push(...numericChecks(independent.references['reference-native']), ...numericChecks(independent.diagnostics['reference-native']));
    const allRows = { ...document, title: 'Referência com os 30 registros', sample: document.sample.map(row => ({ ...row, excluded: false, justification: '' })) };
    const changedConfidence = { ...document, confidenceLevel: .95 };
    const changedIds = { ...document, sample: document.sample.map(row => ({ ...row, id: `RENAMED-${row.id}` })) };
    const variants = [{ id: 'reference-all-rows', method: 'regression', document: allRows, checks: [{ path: 'status', expected: 'completed' }, { path: 'result.observation_count', expected: 30 }, { path: 'command.element_ids', expected: fixture.sample.map(row => row.id) }] },
        { id: 'reference-confidence-95', method: 'regression', document: changedConfidence, checks: [{ path: 'status', expected: 'completed' }, { path: 'command.confidence_level', expected: .95 }, { path: 'result.confidence_level', expected: .95 }] },
        { id: 'reference-renamed-ids', method: 'regression', document: changedIds, checks: [{ path: 'status', expected: 'completed' }, { path: 'command.element_ids', expected: reference.observations.map(row => `RENAMED-${row.id}`) }, ...reference.observations.map((row, index) => ({ path: `result.observations.${index}.element_id`, expected: `RENAMED-${row.id}` }))] }];
    const relations = variants.flatMap(variant => ['documentHash', 'inputHash', 'resultHash'].map(path => ({ left: 'reference-original', right: variant.id, path, comparison: 'different' })));
    relations.push({ left: 'reference-original', right: 'reference-all-rows', path: 'result.projections.0.point_estimate', comparison: 'different' });
    // Joint permutation of rows and identifiers must not change the serial reading.
    const serialTests = 'result.diagnostics.autocorrelation.details.tests';
    const serialPaths = [['breusch_godfrey.statistic', 'statistic'], ['breusch_godfrey.p_value', 'probability'], ['breusch_godfrey.ordered_element_ids'], ['breusch_godfrey.conditional_hypothesis_result'], ['durbin_watson.statistic', 'statistic']];
    relations.push(...serialPaths.map(([path, tolerance]) => ({ left: 'worked-serial', right: 'worked-serial-permuted', path: `${serialTests}.${path}`, comparison: 'equal', ...(tolerance ? { tolerance } : {}) })),
        { left: 'worked-serial', right: 'worked-serial-permuted', path: 'command.element_ids', comparison: 'different' });
    const cases = [{ id: 'reference-original', method: 'regression', document, checks, adaptation: 'topografia_inv2=1/topografia²; código original preservado.' }, { id: 'reference-native', method: 'regression', document: nativeDocument, checks: nativeChecks }, ...independent.cases, ...serialCases(JSON.parse(serialBytes)), ...domainCases(), ...variants];
    for (const testCase of cases) {
        if (testCase.checks.some(check => check.path === 'status' && check.expected === 'rejected'))
            continue;
        const doc = testCase.document;
        const compilation = { rows: doc.sample.filter(row => !row.excluded).map(row => row.values), element_ids: doc.sample.filter(row => !row.excluded).map(row => row.id), independent_variables: doc.independentVariables,
            dependent_variable: doc.dependent.key, transformations: doc.transformations, dependent_transformation: doc.dependentTransformation, confidence_level: doc.confidenceLevel,
            variable_definitions: doc.variables, dependent_variable_definition: { key: doc.dependent.key, label: doc.dependent.label, unit: doc.dependent.unit },
            projections: doc.subjects.map(subject => ({ subject_property_id: subject.id, designation: subject.designation, values: subject.values })), profile_document: JSON.parse(readFileSync('normative/profiles/NBR14653-2-2011.v5.json', 'utf8')) };
        for (const [key, expected] of Object.entries(compilation))
            testCase.checks.push({ path: `command.${key}`, expected });
    }
    return { policy, policyHash: sha256(policyBytes), fixtureHash: sha256(fixtureBytes), diagnosticOracleHash: sha256(diagnosticBytes), serialOracleHash: sha256(serialBytes), relations, cases };
}
