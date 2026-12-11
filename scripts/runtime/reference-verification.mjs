import { isDeepStrictEqual } from 'node:util';
export const atPath = (record, path) => path.split('.').reduce((value, key) => value?.[key], record);
export function verifyCase(testCase, record, tolerances) {
    if (!record)
        throw new Error(`Resultado ausente: ${testCase.id}`);
    const checks = testCase.checks.map(check => {
        const actual = atPath(record, check.path);
        const tolerance = check.tolerance ? tolerances[check.tolerance] : null;
        if (check.tolerance && (!Number.isFinite(tolerance) || tolerance < 0))
            throw new Error(`Tolerância inválida: ${check.tolerance}`);
        const passed = tolerance === null ? actual !== undefined && isDeepStrictEqual(actual, check.expected) : Number.isFinite(actual) && Number.isFinite(check.expected) && Math.abs(actual - check.expected) <= tolerance;
        return { ...check, actual: actual ?? null, tolerance, passed };
    });
    return { ...record, status: checks.every(check => check.passed) ? 'passed' : 'failed', executionStatus: record.status, adaptation: testCase.adaptation, checks };
}
// 'different' requires the values to differ; 'equal' requires them to agree, within the named
// policy tolerance when the relation declares one (a permutation reorders floating sums).
export function verifyRelations(relations, records, tolerances = {}) {
    return relations.map(check => {
        const left = atPath(records.find(record => record.id === check.left), check.path);
        const right = atPath(records.find(record => record.id === check.right), check.path);
        const tolerance = check.tolerance ? tolerances[check.tolerance] : null;
        if (check.tolerance && (!Number.isFinite(tolerance) || tolerance < 0))
            throw new Error(`Tolerância inválida: ${check.tolerance}`);
        const equal = tolerance === null ? isDeepStrictEqual(left, right) : Number.isFinite(left) && Number.isFinite(right) && Math.abs(left - right) <= tolerance;
        return { ...check, leftValue: left ?? null, rightValue: right ?? null, tolerance, passed: left !== undefined && right !== undefined && equal === (check.comparison === 'equal') };
    });
}
export function exactCheck(path, actual, expected) {
    return { path, actual: actual ?? null, expected: expected ?? null, passed: actual !== undefined && expected !== undefined && isDeepStrictEqual(actual, expected) };
}
// Differential transport evidence, separate from independent scientific oracles.
// Windows/Linux libm differences need not produce the same result hash.
export function compareTransport(local, worker, tolerance, path = 'result') {
    if (local !== null && typeof local === 'object') {
        if (worker === null || typeof worker !== 'object' || Array.isArray(local) !== Array.isArray(worker))
            return [{ path, passed: false, reason: 'Estruturas diferentes.' }];
        const keys = Object.keys(local).sort(), workerKeys = Object.keys(worker).sort();
        return [{ path: `${path}.keys`, local: keys, worker: workerKeys, passed: isDeepStrictEqual(keys, workerKeys) }, ...keys.flatMap(key => compareTransport(local[key], worker[key], tolerance, `${path}.${key}`))];
    }
    const exact = typeof local !== 'number' || /(?:count|candidates|freedom|Freedom|position|rank|budget)$/.test(path);
    return [{ path, local, worker, tolerance: exact ? null : tolerance, passed: exact ? isDeepStrictEqual(local, worker) : Number.isFinite(local) && Number.isFinite(worker) && Math.abs(local - worker) <= tolerance }];
}
