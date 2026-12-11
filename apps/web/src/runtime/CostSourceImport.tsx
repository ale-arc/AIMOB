/**
 * Importação de planilha para uma fonte de custo: lê a planilha, mapeia as colunas, confere a
 * prévia do núcleo (linhas aceitas e recusadas, preços ausentes, duplicidades e totais) e só
 * então aplica as linhas à fonte em edição. Nada muda no caso até a revisão ser confirmada.
 */
import type {
  CostImportPreview,
  CostImportRequest,
  CostSource,
  CostSourceData,
  RuntimeWorkbook,
} from '@aimob/contracts';
import { useState } from 'react';
import { formatExact } from './income-schedule';
import { importFields, importIssueLabels } from './cost-composition';
import { firstFilledRow, sha256Hex } from './workbook';

type Loaded = { fileName: string; sha256: string; workbook: RuntimeWorkbook };
type Locale = CostImportRequest['locale'];

const message = (error: unknown) => (error instanceof Error ? error.message : 'Falha na importação.');

export function CostSourceImport({
  kind,
  disabled,
  onReadWorkbook,
  onPreview,
  onApply,
}: {
  kind: CostSourceData['kind'];
  disabled: boolean;
  onReadWorkbook: (bytes: Uint8Array) => Promise<RuntimeWorkbook>;
  onPreview: (request: CostImportRequest) => Promise<CostImportPreview>;
  onApply: (data: CostSourceData, provenance: NonNullable<CostSource['import']>) => void;
}) {
  const [loaded, setLoaded] = useState<Loaded>();
  const [sheet, setSheet] = useState('');
  const [mapping, setMapping] = useState<Record<string, string>>({});
  const [locale, setLocale] = useState<Locale>('pt_br');
  const [justification, setJustification] = useState('');
  const [preview, setPreview] = useState<CostImportPreview>();
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  const rows = loaded?.workbook.sheets.find(entry => entry.name === sheet)?.rows ?? [];
  const start = firstFilledRow(rows);
  const table = rows.slice(start);
  const headers = (table[0] ?? []).filter(cell => cell.trim());
  const fields = importFields[kind];

  async function read(file: File) {
    setBusy(true);
    setError('');
    setPreview(undefined);
    try {
      const bytes = await file.arrayBuffer();
      const [workbook, sha256] = await Promise.all([
        onReadWorkbook(new Uint8Array(bytes)),
        sha256Hex(bytes),
      ]);
      setLoaded({ fileName: file.name, sha256, workbook });
      setSheet(workbook.sheets.length === 1 ? workbook.sheets[0]!.name : '');
      setMapping({});
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  }

  async function check() {
    setBusy(true);
    setError('');
    try {
      setPreview(await onPreview({ kind, locale, rows: table, mapping }));
    } catch (e) {
      setPreview(undefined);
      setError(message(e));
    } finally {
      setBusy(false);
    }
  }

  function apply() {
    if (!loaded || !preview) return;
    onApply(preview.data, {
      fileName: loaded.fileName,
      sha256: loaded.sha256,
      sheet,
      locale,
      mapping,
      justification,
    });
    setLoaded(undefined);
    setPreview(undefined);
    setJustification('');
  }

  const change = (update: () => void) => {
    update();
    setPreview(undefined);
  };

  return (
    <details>
      <summary>Importar linhas de planilha (XLSX ou .xls)</summary>
      <label>
        Arquivo da publicação
        <input
          type="file"
          accept=".xlsx,.xls"
          disabled={disabled || busy}
          onChange={event => {
            const file = event.target.files?.[0];
            if (file) void read(file);
          }}
        />
      </label>
      {error && <p role="alert">{error}</p>}
      {loaded && (
        <>
          <p>
            Arquivo {loaded.fileName} (SHA-256 {loaded.sha256.slice(0, 12)}…).
          </p>
          <label>
            Aba
            <select value={sheet} onChange={event => change(() => setSheet(event.target.value))}>
              <option value="">Escolha a aba</option>
              {loaded.workbook.sheets.map(entry => (
                <option key={entry.name} value={entry.name}>
                  {entry.name}
                </option>
              ))}
            </select>
          </label>
          <label>
            Escrita dos números
            <select value={locale} onChange={event => change(() => setLocale(event.target.value as Locale))}>
              <option value="pt_br">pt-BR (1.234,56)</option>
              <option value="canonical">Decimal com ponto (1234.56)</option>
            </select>
          </label>
          {sheet &&
            fields.map(([field, label, required]) => (
              <label key={field}>
                Coluna de {label.toLowerCase()}
                {required ? '' : ' (opcional)'}
                <select
                  value={mapping[field] ?? ''}
                  onChange={event =>
                    change(() => {
                      const { [field]: _, ...rest } = mapping;
                      setMapping(event.target.value ? { ...rest, [field]: event.target.value } : rest);
                    })
                  }
                >
                  <option value="">Sem coluna</option>
                  {headers.map(header => (
                    <option key={header} value={header}>
                      {header}
                    </option>
                  ))}
                </select>
              </label>
            ))}
          <label>
            Justificativa da importação
            <textarea value={justification} onChange={event => setJustification(event.target.value)} />
          </label>
          <button type="button" disabled={disabled || busy || !sheet} onClick={() => void check()}>
            Conferir prévia
          </button>
        </>
      )}
      {preview && (
        <section aria-label="Prévia da importação">
          <p>
            Lidas {preview.totals.read}; aceitas {preview.totals.accepted}; recusadas{' '}
            {preview.totals.rejected}; em branco {preview.totals.blank}; preços pendentes{' '}
            {preview.totals.pendingPrices}. Soma dos preços declarados:{' '}
            {formatExact(preview.totals.declaredUnitCostSum)}.
          </p>
          {preview.issues.length > 0 && (
            <ul aria-label="Apontamentos da prévia">
              {preview.issues.map(issue => (
                <li key={`${issue.row}-${issue.code}`}>
                  Linha {issue.row}: {importIssueLabels[issue.code]} — {issue.message}
                </li>
              ))}
            </ul>
          )}
          <button
            type="button"
            disabled={disabled || preview.totals.accepted === 0 || !justification.trim()}
            onClick={apply}
          >
            Aplicar {preview.totals.accepted} linha(s) à fonte
          </button>
          {!justification.trim() && <p>Justifique a importação antes de aplicar.</p>}
        </section>
      )}
    </details>
  );
}
