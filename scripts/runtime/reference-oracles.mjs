export function numericChecks(value, path = 'result') {
    if (value !== null && typeof value === 'object')
        return Object.entries(value).flatMap(([key, item]) => numericChecks(item, `${path}.${key}`));
    // Counts, ranks, positions and degrees of freedom are compared exactly.
    const exact = /\.(?:degrees_of_freedom|observation_count|degreesOfFreedom|dfNumerator|dfDenominator|auxiliary_rank|auxiliary_residual_df|raw_terms_count|count|total|position|(?:outliers|influence)\.statistic)$/.test(path);
    const tolerance = typeof value === 'number' && !exact ? (path.includes('p_value') || path.includes('pValue') ? 'probability' : path.includes('sum_squares') ? 'anova' : path.includes('projections') || path.endsWith('standard_deviation') ? 'money' : 'statistic') : undefined;
    return [{ path, expected: value, ...(tolerance ? { tolerance } : {}) }];
}
export function workedDocument(id, x, y, subjects) {
    return { title: `Oráculo independente — ${id}`, purpose: 'Verificação matemática', objective: 'Referência trabalhada, sem laudo.', baseDate: '2026-10-03',
        dependent: { key: 'y', label: 'Y', unit: 'R$', representation: 'quantitative' }, variables: [{ key: 'x', label: 'X', unit: 'unidade', representation: 'quantitative' }],
        subjects: subjects.map((value, index) => ({ id: `61300000-0000-4000-8000-${String(index + 2).padStart(12, '0')}`, designation: `Ponto ${index + 1}`, values: { x: value } })),
        sample: x.map((value, index) => ({ id: `WORKED-${index + 1}`, values: { x: value, y: y[index] }, excluded: false, justification: '', source: 'Fórmula independente publicada na campanha #613' })),
        independentVariables: ['x'], transformations: { x: 'identity' }, dependentTransformation: 'identity', confidenceLevel: .8, factors: null };
}
// Two regressors, n = 12: normality runs, the Wald test restricts q = 2 and the binary d makes
// square(d) = d, so the White auxiliary must drop one dependent term. Same data as derive-oracle.py.
function diagnosticDocument() {
    const document = workedDocument('worked-diagnostics', [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], [5.3, 10.5, 9.8, 13.9, 13.2, 19.6, 15, 22.9, 18.6, 25.8, 27.9, 24.3], [6]);
    document.variables.push({ key: 'd', label: 'D', unit: 'indicador', representation: 'quantitative' });
    document.independentVariables.push('d');
    document.transformations.d = 'identity';
    document.sample.forEach((row, index) => { row.values.d = index % 2; });
    document.subjects[0].values.d = 1;
    return document;
}
// Serial scope admitted by the protocol: declared key, regular spacing, no lagged dependent and
// the three assumptions sustained. The sample lists the elements out of serial order.
const serialAssumptions = {
    normalErrorJustification: 'Erros normais sustentados pela série sintética da campanha.',
    constantVarianceJustification: 'Variância constante sustentada pela série sintética da campanha.',
    independentErrorJustification: 'Independência sob teste: a campanha confere o BG LM(1) contra o oráculo.',
};
function serialDocument(id, input) {
    const regressors = Object.keys(input.values[input.listing[0]]).filter(key => key !== 'y');
    const document = workedDocument(id, [], [], []);
    document.variables = regressors.map(key => ({ key, label: key.toUpperCase(), unit: 'unidade', representation: 'quantitative' }));
    document.independentVariables = regressors;
    document.transformations = Object.fromEntries(regressors.map(key => [key, 'identity']));
    document.subjects = [{ id: '61300000-0000-4000-8000-000000000099', designation: 'Ponto serial', values: Object.fromEntries(regressors.map(key => [key, 1])) }];
    document.sample = input.listing.map(element => ({ id: element, values: input.values[element], excluded: false, justification: '', source: 'Série sintética do oráculo serial (#36)' }));
    document.inferenceScope = { selection: { kind: 'unknown' }, serial: { sequence: 'Série sintética pré-especificada da campanha', orderingKey: 'periodo', positions: input.positions, containsLaggedDependent: false, assumptions: serialAssumptions } };
    return document;
}
export function serialCases(serial) {
    return Object.entries(serial).filter(([id]) => id.startsWith('worked-')).map(([id, { input, expected }]) => ({ id, method: 'regression', document: serialDocument(id, input), checks: [
            { path: 'status', expected: 'completed' },
            { path: 'result.inference_scope.serial.status', expected: 'admitted_scope' },
            { path: 'result.diagnostics.autocorrelation.details.tests.breusch_godfrey.qualification', expected: 'established_by_reference_campaign' },
            { path: 'result.diagnostics.autocorrelation.details.tests.breusch_godfrey.inferential_execution_status', expected: 'completed' },
            { path: 'result.diagnostics.autocorrelation.details.tests.durbin_watson.classification', expected: 'descriptive' },
            ...numericChecks(expected.diagnostics, 'result.diagnostics'),
        ] }));
}
export function independentCases(references, diagnostics) {
    const cases = [
        ['worked-student', [0, 1, 2, 3, 4, 5], [2, 2, 5, 7, 8, 12], [2.5, 5]],
        ['worked-hc', [1, 2, 3, 4, 5], [2, 4, 5, 4, 5], [3, 4]],
    ].map(([id, x, y, subjects]) => ({ id, method: 'regression', document: workedDocument(id, x, y, subjects), checks: [{ path: 'status', expected: 'completed' }, ...numericChecks(references[id]), ...numericChecks(diagnostics[id])] }));
    // |r| = 2 exactly (#114): the tie counts as an outlier and as a suggestion under the published >=.
    const tie = diagnostics['worked-outlier-tie'], tied = tie.diagnostics.outliers.details.occurrences;
    const family = 'result.sanitation_suggestions.families.0';
    cases.push({ id: 'worked-outlier-tie', method: 'regression', document: workedDocument('worked-outlier-tie', [2, 3, 4, 5, 6, 7, 8, 9], [1, 3, 4, 3, 1, 0, 0, 0], [5]), checks: [{ path: 'status', expected: 'completed' }, ...numericChecks(tie),
            { path: `${family}.operator`, expected: '>=' }, { path: `${family}.absolute`, expected: true }, { path: `${family}.threshold`, expected: 2 },
            { path: `${family}.suggestions.length`, expected: tied.length },
            ...tied.map((item, index) => ({ path: `${family}.suggestions.${index}.element_id`, expected: item.element_id })),
        ] });
    // Without a declared serial scope the BG stays without p-value, with its reason.
    const undeclared = 'result.diagnostics.autocorrelation.details.tests.breusch_godfrey';
    cases.push({ id: 'worked-diagnostics', method: 'regression', document: diagnosticDocument(), checks: [{ path: 'status', expected: 'completed' }, ...numericChecks(diagnostics['worked-diagnostics']),
            { path: `${undeclared}.p_value`, expected: null }, { path: `${undeclared}.statistic`, expected: null }, { path: `${undeclared}.execution_status`, expected: 'skipped' },
            { path: `${undeclared}.unavailable_reason`, expected: 'Sequência serial não declarada; não inferida da importação nem do ajustado.' }] });
    const search = workedDocument('worked-search', [1, 4, 9, 16, 25, 36], [5.3, 7.7, 11, 14, 16.7, 20.3], [9]);
    cases.push({ id: 'worked-search', method: 'model-search', document: search, checks: [
            { path: 'status', expected: 'completed' },
            { path: 'command.transforms', expected: ['identity', 'log', 'inverse', 'sqrt'] },
            { path: 'command.budget', expected: 100 }, { path: 'command.maximum_variables', expected: 1 },
            { path: 'result.evaluated_candidates', expected: 4 }, { path: 'result.total_candidates', expected: 4 },
            { path: 'result.accepted_candidates', expected: 4 }, { path: 'result.truncated', expected: false },
            { path: 'result.ranking_metric', expected: 'aicc' },
            { path: 'result.candidates.0.variables', expected: [{ key: 'x', transform: 'sqrt' }] },
            { path: 'result.candidates.0.coefficients.x', expected: 3, tolerance: 'coefficient' },
            { path: 'result.candidates.0.f_statistic', expected: 1750, tolerance: 'statistic' },
            { path: 'result.candidates.0.adjusted_r_squared', expected: 1 - .45 / 157.86, tolerance: 'statistic' },
        ] });
    return { references, diagnostics, cases };
}
