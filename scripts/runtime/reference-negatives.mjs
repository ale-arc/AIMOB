import { workedDocument } from './reference-oracles.mjs';
export function domainCases() {
    const constant = workedDocument('constant-y', [1, 2, 3, 4, 5], [4, 4, 4, 4, 4], [3]);
    const inverse = workedDocument('inverse-zero', [0, 1, 2, 3, 4], [2, 4, 5, 4, 5], [3]);
    inverse.transformations.x = 'inverse';
    const singular = workedDocument('singular', [1, 2, 3, 4, 5], [2, 4, 5, 4, 5], [3]);
    singular.variables.push({ key: 'x2', label: '2X', unit: 'unidade', representation: 'quantitative' });
    singular.independentVariables.push('x2');
    for (const row of [...singular.sample, ...singular.subjects])
        row.values.x2 = 2 * row.values.x;
    const duplicate = workedDocument('duplicate-id', [1, 2, 3, 4, 5], [2, 4, 5, 4, 5], [3]);
    duplicate.sample[1].id = duplicate.sample[0].id;
    const failures = [
        ['constant-y', constant, 'failed', 'Erro de domínio ou cálculo: A variável dependente não apresenta variação na amostra.'],
        ['inverse-zero', inverse, 'failed', 'Erro de domínio ou cálculo: A transformação inversa não admite zero.'],
        ['singular', singular, 'failed', 'Erro de domínio ou cálculo: singular: Matriz singular: regressoras sem posto independente.'],
        ['duplicate-id', duplicate, 'rejected', 'Elementos de mercado devem possuir identificadores únicos.'],
    ].map(([id, document, status, error]) => ({ id, method: 'regression', document, checks: [{ path: 'status', expected: status }, { path: 'error', expected: error }] }));
    const perfect = workedDocument('perfect-fit', [1, 2, 3, 4, 5, 6], [5, 8, 11, 14, 17, 20], [3]);
    const checks = [{ path: 'status', expected: 'completed' }, { path: 'result.f_statistic', expected: null }, { path: 'result.model_p_value', expected: null },
        { path: 'result.diagnostics.numeric_availability', expected: { execution_status: 'completed', unavailable_reason: 'Variância residual nula ou abaixo da resolução numérica.', fields: ['f_statistic', 'model_p_value', 'p_values', 'studentized_residuals', 'confidence_intervals'] } },
        { path: 'result.coefficients.intercept', expected: 2, tolerance: 'coefficient' }, { path: 'result.coefficients.x', expected: 3, tolerance: 'coefficient' }];
    // This campaign compiles a current Document: its diagnostics leaf intentionally adds Wald evidence.
    checks.push({ path: 'command.diagnostics_contract', expected: {version: '1.0.0', sha256: 'cbc7b635a69b6c6c7aa6c8d391e9e776017316e7f6fbfb26286b4c1eaeae43cb'} },
        { path: 'result.engine_version', expected: '2.11.0' });
    for (const kind of ['HC0', 'HC1', 'HC2', 'HC3'])
        checks.push({ path: `result.robust_inference.estimators.${kind}`, expected: {
            executionStatus: 'skipped', reason: 'Variância residual nula ou alavancagem unitária.',
            jointTest: {
                method: 'wald_f', covarianceType: kind, distribution: 'F', testedCoefficients: ['x'],
                dfNumerator: 1, dfDenominator: 4, classification: 'conditional_mathematical', qualification: 'not_established_by_calculation',
                hypotheses: [
                    'Modelo linear e desenho de posto completo fixados.',
                    'Erros independentes, momentos finitos e condições de consistência da covariância HC.',
                    'Hipótese nula: todos os coeficientes explicativos são zero, excluído o intercepto.',
                    'Referência F(q, n-p) aproximada; não é teste F exato em amostra finita.',
                ],
                sources: [
                    {title: 'Statsmodels 0.14.6: RegressionResults.wald_test', url: 'https://www.statsmodels.org/v0.14.6/generated/statsmodels.regression.linear_model.RegressionResults.wald_test.html'},
                    {title: 'Statsmodels 0.14.6: heteroscedasticity robust covariance', url: 'https://www.statsmodels.org/v0.14.6/generated/statsmodels.regression.linear_model.RegressionResults.get_robustcov_results.html'},
                ],
                executionStatus: 'skipped', statistic: null, waldStatistic: null, pValue: null,
                reasonCode: 'residual_variance_unavailable', reason: 'Variância residual nula ou abaixo da resolução numérica.',
            },
        } });
    return [{ id: 'perfect-fit', method: 'regression', document: perfect, checks }, ...failures];
}
