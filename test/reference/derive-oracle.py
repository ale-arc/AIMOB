import json, math
from pathlib import Path
import numpy as np
from fractions import Fraction as F
nodes,weights=np.polynomial.legendre.leggauss(256)
def cdf(t,df):
    x=(nodes+1)*abs(t)/2
    density=math.exp(math.lgamma((df+1)/2)-math.lgamma(df/2))/math.sqrt(math.pi*df)*(1+x*x/df)**(-(df+1)/2)
    return .5+math.copysign(abs(t)/2*float(weights@density),t)
def quantile(df,confidence=.8):
    low,high=0.,100.
    for _ in range(80):
        mid=(low+high)/2
        if cdf(mid,df)<(1+confidence)/2:low=mid
        else:high=mid
    return (low+high)/2
def stats(beta,cov,df):
    t=quantile(df)
    return {key:{'estimate':float(b),'standard_error':float(np.sqrt(cov[i,i])),'t_statistic':float(b/np.sqrt(cov[i,i])),'p_value':2*(1-cdf(float(abs(b/np.sqrt(cov[i,i]))),df)),'confidence_interval':{'low':float(b-t*np.sqrt(cov[i,i])),'high':float(b+t*np.sqrt(cov[i,i]))}} for i,(key,b) in enumerate(zip(['intercept','x'],beta))}
def ols(x,y,subjects):
    X=np.column_stack([np.ones(len(x)),x]); y=np.array(y); beta=np.linalg.lstsq(X,y,rcond=None)[0]
    residual=y-X@beta; sse=float(residual@residual);df=len(y)-2;mse=sse/df;tss=float(((y-y.mean())**2).sum());inv=np.linalg.inv(X.T@X)
    projections=[]
    for x0 in subjects:
        z=np.array([1,x0]);h=float(z@inv@z);est=float(z@beta);t=quantile(df)
        projections.append({'point_estimate':est,'confidence_interval':{'low':est-t*np.sqrt(mse*h),'high':est+t*np.sqrt(mse*h)},'prediction_interval':{'low':est-t*np.sqrt(mse*(1+h)),'high':est+t*np.sqrt(mse*(1+h))}})
    return {'coefficients':{'intercept':float(beta[0]),'x':float(beta[1])},'coefficient_statistics':stats(beta,mse*inv,df),'r_squared':1-sse/tss,'f_statistic':(tss-sse)/mse,'degrees_of_freedom':df,'observation_count':len(y),'anova':{'residual':{'sum_squares':sse,'mean_square':mse,'degrees_of_freedom':df},'regression':{'sum_squares':tss-sse,'degrees_of_freedom':1},'total':{'sum_squares':tss,'degrees_of_freedom':len(y)-1}},'transformed_residuals':residual.tolist(),'transformed_fitted_values':(X@beta).tolist(),'projections':projections}
student=ols(range(6),[2,2,5,7,8,12],[2.5,5]); hc=ols(range(1,6),[2,4,5,4,5],[3,4])
inv=[[F(11,10),F(-3,10)],[F(-3,10),F(1,10)]];errors=[F(-4,5),F(3,5),F(1),F(-3,5),F(-1,5)];leverages=[F(3,5),F(3,10),F(1,5),F(3,10),F(3,5)]
hc['robust_inference']={'distribution':'Student-t','degreesOfFreedom':3,'referenceEstimator':'HC3','estimators':{}}
for kind in range(4):
    meat=[[F(0),F(0)],[F(0),F(0)]]
    for i,(e,h) in enumerate(zip(errors,leverages),1):
        multiplier=[F(1),F(5,3),1/(1-h),1/(1-h)**2][kind]
        for a in range(2):
            for b in range(2):meat[a][b]+=e*e*multiplier*F(i)**(a+b)
    cov=[[sum(inv[a][j]*meat[j][k]*inv[k][b] for j in range(2) for k in range(2)) for b in range(2)] for a in range(2)]
    statistics=stats([2.2,.6],np.array([[float(v) for v in row] for row in cov]),3)
    names={'standard_error':'standardError','t_statistic':'tStatistic','p_value':'pValue','confidence_interval':'confidenceInterval'}
    hc['robust_inference']['estimators']['HC'+str(kind)]={'executionStatus':'completed','covarianceMatrix':[[float(v) for v in row] for row in cov],'coefficients':{key:{names.get(k,k):v for k,v in row.items()} for key,row in statistics.items()}}
fixture=json.loads(Path('test/fixtures/amostra-referencia-30.json').read_text(encoding='utf8'))
reference={}
for power in [2,1]:
    rows=[r['values'] for r in fixture['sample'] if not r['excluded']];X=np.array([[1,np.sqrt(r['area']),1/r['topografia']**power,r['localizacao']**2] for r in rows]);y=np.sqrt([r['valor_total'] for r in rows]);beta=np.linalg.lstsq(X,y,rcond=None)[0];e=y-X@beta;mse=float(e@e)/24;cov=mse*np.linalg.inv(X.T@X);t=quantile(24);x0=np.array([1,np.sqrt(344.03),1/3**power,9]);h=float(x0@np.linalg.inv(X.T@X)@x0);z=float(x0@beta)
    keys=['intercept','area','topografia_inv2' if power==2 else 'topografia','localizacao']
    s={key:{'standard_error':float(np.sqrt(cov[i,i])),'t_statistic':float(beta[i]/np.sqrt(cov[i,i])),'p_value':2*(1-cdf(float(abs(beta[i]/np.sqrt(cov[i,i]))),24))} for i,key in enumerate(keys)}
    reference[str(power)]={'coefficients':dict(zip(keys,beta.tolist())),'coefficient_statistics':s,'projections':[{'prediction_interval':{'low':(z-t*np.sqrt(mse*(1+h)))**2,'high':(z+t*np.sqrt(mse*(1+h)))**2}}],'anova':{'total':{'sum_squares':float(((y-y.mean())**2).sum()),'degrees_of_freedom':27},'residual':{'sum_squares':float(e@e),'mean_square':mse,'degrees_of_freedom':24},'regression':{'sum_squares':float(((y-y.mean())**2).sum()-e@e),'degrees_of_freedom':3}},'observations':[{'element_id':row['id'],'transformed_fitted':float(fit),'transformed_residual':float(error),'fitted_original':float(fit**2),'residual_original':float(row['values']['valor_total']-fit**2)} for row,fit,error in zip([r for r in fixture['sample'] if not r['excluded']],X@beta,e)]}
out={'provenance':'Independent NumPy least-squares, exact rational sandwich matrices; Student density Gauss-Legendre 256 nodes and bisection. No AIMOB output used.','worked-student':student,'worked-hc':hc,'reference-original':reference['2'],'reference-native':reference['1']}
Path('test/reference/independent.v1.json').write_text(json.dumps(out,indent=2)+'\n',encoding='utf8',newline='\n')

# --- Diagnostics oracle (#22) -------------------------------------------------------------
# Reference implementations: SciPy 1.17.1 (scipy.stats.normaltest, D'Agostino-Pearson K²) and
# statsmodels 0.14.6 (het_breuschpagan robust=True, het_white, durbin_watson, OLSInfluence,
# variance_inflation_factor, OLS(cov_type=HCk).f_test). Every statistic is cross-checked against
# its published closed form in plain NumPy below; a disagreement aborts the derivation.
# Thresholds come from assurance/policies/statistical-policy/1.2.0.json, the policy the
# compiled Document seals. No AIMOB output is read.
import scipy, statsmodels, statsmodels.api as sm
from scipy import stats as sps
from statsmodels.stats.diagnostic import het_breuschpagan, het_white
from statsmodels.stats.stattools import durbin_watson
from statsmodels.stats.outliers_influence import OLSInfluence, variance_inflation_factor
assert (scipy.__version__, statsmodels.__version__) == ('1.17.1', '0.14.6'), 'Versões de referência divergentes.'
policy = json.loads(Path('assurance/policies/statistical-policy/1.2.0.json').read_text(encoding='utf8'))['thresholds']
ALPHA = policy['diagnosticSignificanceLevel']['value']
OUTLIER = policy['residualOutlier']['value']        # absolute_at_least
INFLUENCE = policy['influentialPoint']['numerator']  # greater_than numerator/n
VIF_LIMIT = policy['multicollinearity']['value']     # less_than
assert (policy['residualOutlier']['comparison'], policy['influentialPoint']['comparison'], policy['multicollinearity']['comparison']) == ('absolute_at_least', 'greater_than', 'less_than')
def close(a, b, what, tolerance=1e-9):
    a, b = np.asarray(a, float), np.asarray(b, float)
    assert np.allclose(a, b, rtol=tolerance, atol=tolerance), f'Fórmula fechada diverge da referência: {what}'
def r2(target, design):
    fitted = design @ np.linalg.lstsq(design, target, rcond=None)[0]
    return 1 - float((target - fitted) @ (target - fitted)) / float(((target - target.mean()) ** 2).sum())
def margin(values, limit, what, ties=()):
    # Counts compared exactly must not hinge on roundoff at the threshold: a value near the limit
    # is admitted only as a declared tie, proved in rational arithmetic.
    near = [i for i, value in enumerate(values) if abs(abs(value) - limit) <= 1e-6]
    assert near == list(ties), f'Valor próximo demais do limiar: {what}'
def outlier_ties(x, y):
    """Elements of a simple regression on integers with |r| exactly at the limit, decided on r² in
    rational arithmetic (#114)."""
    n = len(x)
    x, y = [F(v) for v in x], [F(v) for v in y]
    mean_x, mean_y = sum(x) / n, sum(y) / n
    sxx = sum((v - mean_x) ** 2 for v in x)
    slope = sum((a - mean_x) * (b - mean_y) for a, b in zip(x, y)) / sxx
    e = [b - mean_y - slope * (a - mean_x) for a, b in zip(x, y)]
    mse = sum(v * v for v in e) / (n - 2)
    h = [F(1, n) + (v - mean_x) ** 2 / sxx for v in x]
    return [i for i in range(n) if e[i] ** 2 / (mse * (1 - h[i])) == F(OUTLIER) ** 2]
def diagnostics(X, y, names, dependent, ids, original, ties=()):
    """Result-shaped expectations for one fit. X holds the intercept first; names exclude it.
    `ties` lists the elements whose |r| is exactly the outlier limit."""
    n, p = X.shape
    df = n - p
    fit = sm.OLS(y, X).fit()
    e, fitted = np.asarray(fit.resid), np.asarray(fit.fittedvalues)
    mse = float(e @ e) / df
    inverse = np.linalg.inv(X.T @ X)
    # Influence (Cook 1977; Belsley-Kuh-Welsch 1980).
    influence = OLSInfluence(fit)
    h = influence.hat_matrix_diag
    internal = influence.resid_studentized_internal
    external = influence.resid_studentized_external
    cook = influence.cooks_distance[0]
    dffits = influence.dffits[0]
    close(h, np.einsum('ij,jk,ik->i', X, inverse, X), 'alavancagem')
    close(internal, e / np.sqrt(mse * (1 - h)), 'resíduo studentizado interno')
    close(external, e / np.sqrt((df * mse - e ** 2 / (1 - h)) / (df - 1) * (1 - h)), 'resíduo studentizado externo')
    close(cook, internal ** 2 / p * h / (1 - h), 'distância de Cook')
    close(dffits, external * np.sqrt(h / (1 - h)), 'DFFITS')
    # Breusch-Pagan studentized (Koenker 1981): n·R² of e² on the regressors.
    bp, bp_p, _, _ = het_breuschpagan(e, X, robust=True)
    close(bp, n * r2(e ** 2, X), 'Breusch-Pagan/Koenker')
    close(bp_p, sps.chi2.sf(bp, p - 1), 'valor-p Breusch-Pagan')
    # White (1980): n·R² of e² on regressors, squares and cross products; df = rank - 1.
    white, white_p, _, _ = het_white(e, X)
    i0, i1 = np.triu_indices(p)
    products = X[:, i0] * X[:, i1]
    white_rank = int(np.linalg.matrix_rank(products))
    close(white, n * r2(e ** 2, products), 'White')
    close(white_p, sps.chi2.sf(white, white_rank - 1), 'valor-p White')
    # Durbin-Watson (1950) as published by the engine: residuals ordered by fitted value, ties by ID.
    order = sorted(range(n), key=lambda i: (fitted[i], ids[i]))
    assert len({round(float(v), 9) for v in fitted}) == n, 'Ajustados empatados mudariam a ordem DW.'
    dw = durbin_watson(e[order])
    close(dw, float((np.diff(e[order]) ** 2).sum() / (e @ e)), 'Durbin-Watson')
    # Variance inflation (Marquardt 1970): 1 / (1 - R²_j) with the other regressors and intercept.
    vif = {name: float(variance_inflation_factor(X, j + 1)) for j, name in enumerate(names)}
    for j, name in enumerate(names):
        close(vif[name], 1 / (1 - r2(X[:, j + 1], np.delete(X, j + 1, axis=1))), f'VIF {name}')
    # Robust Wald F (White 1980; MacKinnon-White 1985): W/q against F(q, n-p).
    restriction = np.eye(p)[1:]
    q = p - 1
    beta = np.asarray(fit.params)
    joint = {}
    for kind in ['HC0', 'HC1', 'HC2', 'HC3']:
        robust = sm.OLS(y, X).fit(cov_type=kind)
        test = robust.f_test(restriction)
        weight = {'HC0': e ** 2, 'HC1': e ** 2 * n / df, 'HC2': e ** 2 / (1 - h), 'HC3': e ** 2 / (1 - h) ** 2}[kind]
        covariance = inverse @ (X.T * weight) @ X @ inverse
        close(robust.cov_params(), covariance, f'covariância {kind}')
        rb = restriction @ beta
        wald = float(rb @ np.linalg.solve(restriction @ covariance @ restriction.T, rb))
        close(float(np.squeeze(test.fvalue)), wald / q, f'Wald F {kind}')
        assert (int(test.df_num), int(test.df_denom)) == (q, df)
        p_value = float(sps.f.sf(wald / q, q, df))
        close(float(test.pvalue), p_value, f'valor-p Wald {kind}', 1e-8)
        joint[kind] = {'jointTest': {'executionStatus': 'completed', 'statistic': wald / q, 'waldStatistic': wald, 'pValue': p_value, 'dfNumerator': q, 'dfDenominator': df}}
    # D'Agostino-Pearson K² (D'Agostino 1971; Anscombe-Glynn 1983; D'Agostino-Belanger-D'Agostino 1990).
    if n >= 8:
        k2, k2_p = sps.normaltest(e)
        k2, k2_p = float(k2), float(k2_p)
        close(k2_p, np.exp(-k2 / 2), 'valor-p K² (qui-quadrado com 2 gl)')
        normality = {'statistic': k2, 'p_value': k2_p, 'execution_status': 'completed', 'status': 'met' if k2_p >= ALPHA else 'warning'}
    else:
        normality = {'statistic': None, 'p_value': None, 'execution_status': 'skipped', 'status': 'manual'}
    # Complementary readings: normality bands on e/s, Pearson and partial correlations, Y-scale fit.
    s = np.sqrt(mse)
    # Declared tie rule (#53, ADR 0053): a standardized residual on the band limit is inside the
    # band. A |e/s| within 1e-6 of the limit is a tie in exact arithmetic (worked-student: e = ±1,
    # s = 1), so it counts inside whatever side roundoff puts it on.
    z = np.abs(e / s)
    bands = {str(i): limit for i, limit in enumerate([1.0, 1.64, 1.96])}
    inside = lambda limit: int(((z <= limit) | (np.abs(z - limit) <= 1e-6)).sum())
    margin(internal, OUTLIER, 'resíduo discrepante', ties)
    # Cook stays without an admitted tie: its operator is strict and has no tolerance in ADR 0053,
    # so roundoff decides the side of an exact tie (#180).
    margin(cook, INFLUENCE / n, 'distância de Cook')
    columns = np.column_stack([y, X[:, 1:]])
    labels = [dependent] + names
    isolated = np.corrcoef(columns, rowvar=False)
    partial = np.eye(len(labels))
    for a in range(len(labels)):
        for b in range(a + 1, len(labels)):
            # Partial correlation as the correlation of residuals after removing the other variables.
            rest = np.column_stack([np.ones(n)] + [columns[:, c] for c in range(len(labels)) if c not in (a, b)])
            ra = columns[:, a] - rest @ np.linalg.lstsq(rest, columns[:, a], rcond=None)[0]
            rb_ = columns[:, b] - rest @ np.linalg.lstsq(rest, columns[:, b], rcond=None)[0]
            partial[a, b] = partial[b, a] = float(ra @ rb_ / np.sqrt((ra @ ra) * (rb_ @ rb_)))
    observed, estimated = original
    y_r2 = 1 - float(((observed - estimated) ** 2).sum()) / float(((observed - observed.mean()) ** 2).sum())
    matrix = lambda m: {labels[a]: {labels[b]: float(m[a, b]) for b in range(len(labels))} for a in range(len(labels))}
    # ADR 0053: absolute_at_least includes the tie.
    outliers = [i for i in range(n) if abs(internal[i]) >= OUTLIER or i in ties]
    influential = [i for i in range(n) if cook[i] > INFLUENCE / n]
    return {
        'observations': [{'element_id': ids[i], 'leverage': float(h[i]), 'studentized_internal': float(internal[i]), 'studentized_external': float(external[i]), 'cooks_distance': float(cook[i]), 'dffits': float(dffits[i])} for i in range(n)],
        'diagnostics': {
            'normality': normality,
            'homoscedasticity': {'statistic': float(bp), 'p_value': float(bp_p), 'execution_status': 'completed', 'status': 'met' if bp_p >= ALPHA else 'warning',
                'details': {'tests': {
                    'breusch_pagan': {'variant': 'studentized_koenker', 'statistic': float(bp), 'p_value': float(bp_p), 'degrees_of_freedom': p - 1},
                    'white': {'execution_status': 'completed', 'statistic': float(white), 'p_value': float(white_p), 'raw_terms_count': len(i0), 'auxiliary_rank': white_rank, 'degrees_of_freedom': white_rank - 1, 'auxiliary_residual_df': n - white_rank}}}},
            'autocorrelation': {'statistic': float(dw), 'details': {'tests': {'durbin_watson': {'statistic': float(dw), 'ordering': 'fitted_values_ascending', 'ordered_element_ids': [ids[i] for i in order]}}}},
            'multicollinearity': {'statistic': max(vif.values()), 'status': 'met' if max(vif.values()) < VIF_LIMIT else 'warning', 'details': {'vif': {name: {'value': value} for name, value in vif.items()}}},
            'outliers': {'statistic': len(outliers), 'status': 'warning' if outliers else 'met', 'details': {'occurrences': [{'position': i + 1, 'element_id': ids[i], 'statistic': float(internal[i])} for i in outliers]}},
            'influence': {'statistic': len(influential), 'status': 'warning' if influential else 'met', 'details': {'threshold': INFLUENCE / n, 'occurrences': [{'position': i + 1, 'element_id': ids[i], 'statistic': float(cook[i])} for i in influential]}},
        },
        'robust_inference': {'estimators': joint},
        'complementary_diagnostics': {
            'normality_bands': {'total': n, 'bands': {i: {'limit': limit, 'count': inside(limit)} for i, limit in bands.items()}},
            'correlations': {'isolated': matrix(isolated)},
            'estimate_scale_fit': {'r_squared': y_r2, 'correlation': float(np.sqrt(y_r2)), 'standard_deviation': float(np.sqrt(((observed - estimated) ** 2).sum() / df)), 'degrees_of_freedom': df},
        },
        'partial_correlation_matrix': matrix(partial),
    }
def worked(x, y, extra=None, ties=()):
    columns = [np.ones(len(x)), np.array(x, float)] + ([np.array(extra, float)] if extra is not None else [])
    X, y = np.column_stack(columns), np.array(y, float)
    names = ['x'] + (['d'] if extra is not None else [])
    fitted = X @ np.linalg.lstsq(X, y, rcond=None)[0]
    return diagnostics(X, y, names, 'y', [f'WORKED-{i + 1}' for i in range(len(x))], (y, fitted), ties)
# worked-outlier-tie: WORKED-1 has |r| = 2 exactly, and its floating value may fall on either side.
TIE_X = list(range(2, 10))
TIE_Y = [1, 3, 4, 3, 1, 0, 0, 0]
TIES = outlier_ties(TIE_X, TIE_Y)
assert TIES == [0], 'O caso de empate exato perdeu o empate.'
# worked-diagnostics: binary d makes square(d) = d, so the White auxiliary loses one rank.
DIAGNOSTIC_X = list(range(1, 13))
DIAGNOSTIC_D = [0, 1] * 6
DIAGNOSTIC_Y = [5.3, 10.5, 9.8, 13.9, 13.2, 19.6, 15.0, 22.9, 18.6, 25.8, 27.9, 24.3]
diagnostic_out = {
    'provenance': 'SciPy 1.17.1 and statsmodels 0.14.6 reference implementations, each cross-checked against its published closed form in NumPy; thresholds from statistical-policy 1.2.0. No AIMOB output used.',
    'worked-student': worked(range(6), [2, 2, 5, 7, 8, 12]),
    'worked-hc': worked(range(1, 6), [2, 4, 5, 4, 5]),
    'worked-diagnostics': worked(DIAGNOSTIC_X, DIAGNOSTIC_Y, DIAGNOSTIC_D),
    'worked-outlier-tie': worked(TIE_X, TIE_Y, ties=TIES),
}
for power, key in [(2, 'reference-original'), (1, 'reference-native')]:
    used = [r for r in fixture['sample'] if not r['excluded']]
    rows = [r['values'] for r in used]
    X = np.array([[1, np.sqrt(r['area']), 1 / r['topografia'] ** power, r['localizacao'] ** 2] for r in rows])
    y = np.sqrt([r['valor_total'] for r in rows])
    fitted = X @ np.linalg.lstsq(X, y, rcond=None)[0]
    names = ['area', 'topografia_inv2' if power == 2 else 'topografia', 'localizacao']
    diagnostic_out[key] = diagnostics(X, y, names, 'valor_total', [r['id'] for r in used], (np.array([r['valor_total'] for r in rows], float), fitted ** 2))
Path('test/reference/diagnostics.v1.json').write_text(json.dumps(diagnostic_out, indent=2) + '\n', encoding='utf8', newline='\n')

# --- Serial oracle (#36): Breusch-Godfrey LM(1) ---------------------------------------------
# Fixed before any comparison with the engine: one lag, lagged residuals filled with zero (the
# auxiliary keeps all n rows), LM = n·R² of the auxiliary, asymptotic chi-square with 1 df, and
# the campaign tolerances 1e-7 (statistic and probability). Comparators:
#   1. statsmodels 0.14.6 acorr_breusch_godfrey(res, nlags=1), whose padding is zero-fill;
#   2. lmtest::bgtest(order = 1, type = "Chisq", fill = 0), recomputed here by its published
#      algorithm (auxiliary of e on [X, lag(e) with 0], LM = n·Σŷ²/Σe²); derive-bgtest.R reruns
#      the R package itself on the same inputs and its output, when present, must agree.
# The order is the declared serial key, never the fitted values. Element IDs are listed out of
# serial order, so the engine must rebuild the sequence from the key.
from statsmodels.stats.diagnostic import acorr_breusch_godfrey
SERIAL_ALPHA = policy['serialSignificanceLevel']['value']
assert policy['serialSignificanceLevel']['appliesTo'] == ['durbin_watson_inferential', 'breusch_godfrey_lm_1']
def breusch_godfrey(X, e):
    """lmtest::bgtest(order=1, fill=0) by its published algorithm."""
    lag = np.concatenate([[0.], e[:-1]])
    auxiliary = np.column_stack([X, lag])
    fitted = auxiliary @ np.linalg.lstsq(auxiliary, e, rcond=None)[0]
    return len(e) * float(fitted @ fitted) / float(e @ e)
def serial_case(prefix, listing, columns, y):
    """columns exclude the intercept and are in serial order; listing is the sample order."""
    n = len(y)
    ids = [f'{prefix}-{i + 1:02d}' for i in range(n)]
    X = np.column_stack([np.ones(n)] + [np.array(c, float) for c in columns.values()])
    y = np.array(y, float)
    fit = sm.OLS(y, X).fit()
    e = np.asarray(fit.resid)
    lm, p, _, _ = acorr_breusch_godfrey(fit, nlags=1)
    close(lm, breusch_godfrey(X, e), 'Breusch-Godfrey LM(1): statsmodels x lmtest')
    close(p, sps.chi2.sf(lm, 1), 'valor-p Breusch-Godfrey')
    assert abs(p - SERIAL_ALPHA) > 1e-3, 'Valor-p BG próximo demais do alpha serial.'
    k = X.shape[1]
    dw = durbin_watson(e)
    return {
        'input': {'listing': [ids[i] for i in listing], 'positions': {ids[i]: i + 1 for i in range(n)},
            'values': {ids[i]: {**{name: float(c[i]) for name, c in columns.items()}, 'y': float(y[i])} for i in range(n)}},
        'expected': {'diagnostics': {'autocorrelation': {'statistic': float(dw), 'p_value': None, 'details': {'tests': {
            'durbin_watson': {'statistic': float(dw), 'p_value': None, 'ordering': 'declared_serial_key', 'ordered_element_ids': ids},
            'breusch_godfrey': {'execution_status': 'completed', 'statistic': float(lm), 'p_value': float(p), 'degrees_of_freedom': 1, 'lag': 1, 'initial_fill': 0,
                'auxiliary_observations': n, 'auxiliary_rank': k + 1, 'auxiliary_residual_df': n - k - 1, 'significance_level': SERIAL_ALPHA,
                'conditional_hypothesis_result': 'rejected' if p < SERIAL_ALPHA else 'not_rejected', 'ordered_element_ids': ids}}}}}},
    }
SERIAL_X = list(range(1, 13))
SERIAL_Y = [5.1, 6.9, 9.6, 11.2, 11.0, 12.1, 14.9, 17.2, 17.8, 18.3, 21.5, 24.6]
SERIAL_LISTING = [7, 2, 11, 0, 5, 9, 3, 10, 1, 6, 4, 8]
serial_out = {
    'provenance': 'statsmodels 0.14.6 acorr_breusch_godfrey(nlags=1) cross-checked against the lmtest::bgtest(order=1, fill=0) algorithm in NumPy; serial alpha from statistical-policy 1.2.0. No AIMOB output used.',
    'protocol': {'lag': 1, 'initial_fill': 0, 'statistic': 'n_times_auxiliary_r_squared', 'distribution': 'chi_square', 'degrees_of_freedom': 1, 'approximation': 'asymptotic',
        'comparators': {'statsmodels': '0.14.6 statsmodels.stats.diagnostic.acorr_breusch_godfrey(res, nlags=1)', 'lmtest': 'lmtest::bgtest(formula, order = 1, type = "Chisq", fill = 0) published algorithm recomputed in NumPy; derive-bgtest.R pins lmtest 0.9-40 for the R run'},
        'tolerances': {'statistic': 1e-7, 'probability': 1e-7}, 'ordering': 'declared_serial_key'},
    # One regressor, not rejected; the permuted case lists the same elements in another order.
    'worked-serial': serial_case('SERIAL', SERIAL_LISTING, {'x': SERIAL_X}, SERIAL_Y),
    'worked-serial-permuted': serial_case('SERIAL', SERIAL_LISTING[::-1], {'x': SERIAL_X}, SERIAL_Y),
    # Two regressors (worked-diagnostics data in x order), rejected at the serial alpha.
    'worked-serial-diagnostics': serial_case('SERIALD', [3, 0, 7, 1, 10, 5, 2, 11, 8, 4, 9, 6], {'x': DIAGNOSTIC_X, 'd': DIAGNOSTIC_D}, DIAGNOSTIC_Y),
}
lmtest_path = Path('test/reference/serial-lmtest.v1.json')
if lmtest_path.exists():
    lmtest = json.loads(lmtest_path.read_text(encoding='utf8'))
    for case, values in lmtest['cases'].items():
        bg_expected = serial_out[case]['expected']['diagnostics']['autocorrelation']['details']['tests']['breusch_godfrey']
        close(values['statistic'], bg_expected['statistic'], f'lmtest::bgtest {case}', 1e-7)
        close(values['p_value'], bg_expected['p_value'], f'lmtest::bgtest p {case}', 1e-7)
Path('test/reference/serial.v1.json').write_text(json.dumps(serial_out, indent=2) + '\n', encoding='utf8', newline='\n')
