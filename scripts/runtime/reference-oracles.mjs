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
export function independentCases(references, diagnostics) {
    const cases = [
        ['worked-student', [0, 1, 2, 3, 4, 5], [2, 2, 5, 7, 8, 12], [2.5, 5]],
        ['worked-hc', [1, 2, 3, 4, 5], [2, 4, 5, 4, 5], [3, 4]],
    ].map(([id, x, y, subjects]) => ({ id, method: 'regression', document: workedDocument(id, x, y, subjects), checks: [{ path: 'status', expected: 'completed' }, ...numericChecks(references[id]), ...numericChecks(diagnostics[id])] }));
    cases.push({ id: 'worked-diagnostics', method: 'regression', document: diagnosticDocument(), checks: [{ path: 'status', expected: 'completed' }, ...numericChecks(diagnostics['worked-diagnostics'])] });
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
