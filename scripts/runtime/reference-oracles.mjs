export function numericChecks(value, path = 'result') {
    if (value !== null && typeof value === 'object')
        return Object.entries(value).flatMap(([key, item]) => numericChecks(item, `${path}.${key}`));
    const exact = path.endsWith('degrees_of_freedom') || path.endsWith('observation_count') || path.endsWith('degreesOfFreedom');
    const tolerance = typeof value === 'number' && !exact ? (path.includes('p_value') || path.includes('pValue') ? 'probability' : path.includes('sum_squares') ? 'anova' : path.includes('projections') ? 'money' : 'statistic') : undefined;
    return [{ path, expected: value, ...(tolerance ? { tolerance } : {}) }];
}
export function workedDocument(id, x, y, subjects) {
    return { title: `Oráculo independente — ${id}`, purpose: 'Verificação matemática', objective: 'Referência trabalhada, sem laudo.', baseDate: '2026-10-03',
        dependent: { key: 'y', label: 'Y', unit: 'R$', representation: 'quantitative' }, variables: [{ key: 'x', label: 'X', unit: 'unidade', representation: 'quantitative' }],
        subjects: subjects.map((value, index) => ({ id: `61300000-0000-4000-8000-${String(index + 2).padStart(12, '0')}`, designation: `Ponto ${index + 1}`, values: { x: value } })),
        sample: x.map((value, index) => ({ id: `WORKED-${index + 1}`, values: { x: value, y: y[index] }, excluded: false, justification: '', source: 'Fórmula independente publicada na campanha #613' })),
        independentVariables: ['x'], transformations: { x: 'identity' }, dependentTransformation: 'identity', confidenceLevel: .8, factors: null };
}
export function independentCases(references) {
    const cases = [
        ['worked-student', [0, 1, 2, 3, 4, 5], [2, 2, 5, 7, 8, 12], [2.5, 5]],
        ['worked-hc', [1, 2, 3, 4, 5], [2, 4, 5, 4, 5], [3, 4]],
    ].map(([id, x, y, subjects]) => ({ id, method: 'regression', document: workedDocument(id, x, y, subjects), checks: [{ path: 'status', expected: 'completed' }, ...numericChecks(references[id])] }));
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
    return { references, cases };
}
