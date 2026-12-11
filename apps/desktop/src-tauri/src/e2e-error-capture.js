// Captura de erros da WebView para o teste de fumaça (build `--features e2e` apenas).
// Roda antes de qualquer script da página; o roteiro lê `window.__AIMOB_E2E_ERRORS__` no fim.
(() => {
  if (window.__AIMOB_E2E_ERRORS__) return;
  const errors = [];
  Object.defineProperty(window, '__AIMOB_E2E_ERRORS__', { value: errors });
  const describe = value => {
    if (value instanceof Error) return value.stack || value.message;
    if (typeof value === 'string') return value;
    try {
      return JSON.stringify(value);
    } catch {
      return String(value);
    }
  };
  const record = (kind, detail) => errors.push({ kind, detail: describe(detail) });

  const consoleError = console.error.bind(console);
  console.error = (...args) => {
    record('console.error', args.map(describe).join(' '));
    consoleError(...args);
  };
  window.addEventListener(
    'error',
    event => {
      const target = event.target;
      const resource = target && target !== window && (target.src || target.href);
      record(resource ? 'resource' : 'error', resource || event.error || event.message);
    },
    true,
  );
  window.addEventListener('unhandledrejection', event => record('unhandledrejection', event.reason));
  document.addEventListener('securitypolicyviolation', event =>
    record('csp', `${event.violatedDirective} bloqueou ${event.blockedURI || 'inline'}`),
  );
})();
