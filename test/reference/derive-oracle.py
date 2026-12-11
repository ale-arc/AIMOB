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
