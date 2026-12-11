import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { expect, it, vi } from '#test';
import {
  createMemoryClient,
  type AimobClient,
  type ReportPdf,
  type ReportRecord,
} from '../../../client';
import { ReportPdfs } from './ReportPdfs';
import { reportPdfLabel } from './report-pdf-label';

const appraisalId = 'c66b1bb0-e69c-40c1-974f-af4c116ae59d';
const report: ReportRecord = {
  id: '8b80ef69-f8d5-4de0-9aa6-8b282c899414',
  appraisalId,
  decisionId: '5f81b371-ff57-46cd-9d5b-88af86d7bc44',
  executionId: '4a77d372-31db-4129-8761-0dcb4a8419ff',
  assemblyHash: 'c'.repeat(64),
  status: 'ready',
  artifact: {
    path: `sha256/${'a'.repeat(64)}.docx`,
    sha256: 'a'.repeat(64),
    mediaType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    sizeBytes: 4096,
  },
  error: null,
  createdAt: '2026-12-10T00:00:00Z',
};

function renderPdfs(client: AimobClient) {
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <ReportPdfs client={client} report={report} act={action => action()} />
    </QueryClientProvider>,
  );
}

it('gera o PDF pelo conversor instalado, lista-o com o conversor e o abre', async () => {
  const client = createMemoryClient({ reports: { [appraisalId]: [report] } });
  const openSpy = vi.spyOn(client, 'openReportPdf');
  renderPdfs(client);

  const generate = await screen.findByRole('button', { name: 'Gerar PDF' });
  await waitFor(() => expect(generate.hasAttribute('disabled')).toBe(false));
  fireEvent.click(generate);

  await screen.findByText('PDF derivado (Microsoft Word 16)');
  fireEvent.click(screen.getByRole('button', { name: 'Abrir PDF' }));
  await waitFor(() => expect(openSpy).toHaveBeenCalledTimes(1));
});

it('sem conversor, explica o motivo, indica o LibreOffice e mantém só o DOCX', async () => {
  const reason = 'Nenhum conversor de PDF foi encontrado neste computador.';
  const pdfaReason = 'Instale o LibreOffice para gerar o laudo em PDF/A-2b.';
  const generateSpy = vi.fn();
  const client = createMemoryClient({
    reports: { [appraisalId]: [report] },
    overrides: {
      reportPdfConverters: async () => ({
        converters: [],
        unavailableReason: reason,
        pdfa: {
          converter: null,
          flavour: null,
          notice: pdfaReason,
          validator: null,
          validatorNotice: 'sem veraPDF',
        },
      }),
      generateReportPdf: generateSpy,
      generateReportPdfa: generateSpy,
    },
  });
  renderPdfs(client);

  await screen.findByText(reason);
  screen.getByText(pdfaReason);
  expect(screen.queryByText('sem veraPDF')).toBeNull();
  expect(screen.getByRole('button', { name: 'Gerar PDF' }).hasAttribute('disabled')).toBe(true);
  expect(screen.getByRole('button', { name: 'Gerar PDF/A' }).hasAttribute('disabled')).toBe(true);
  expect(generateSpy).not.toHaveBeenCalled();
});

it('só com o Word, oferece o PDF/A-1b com a parte exata e o rótulo de não validado', async () => {
  const client = createMemoryClient({ reports: { [appraisalId]: [report] } });
  renderPdfs(client);

  const generate = await screen.findByRole('button', { name: 'Gerar PDF/A-1b' });
  await screen.findByText(/sai como PDF\/A-1b.*Instale o LibreOffice/);
  screen.getByText(/não validado/);
  fireEvent.click(generate);

  await screen.findByText(
    'PDF/A-1b declarado pelo conversor, não validado (Microsoft Word 16)',
  );
  expect(screen.queryByRole('button', { name: 'Abrir relatório de validação' })).toBeNull();
});

const reportArtifact = {
  path: `sha256/${'d'.repeat(64)}.json`,
  sha256: 'd'.repeat(64),
  mediaType: 'application/json',
  sizeBytes: 512,
};

function pdfaPdf(result: 'conforme' | 'reprovado'): ReportPdf {
  return {
    id: result === 'conforme' ? 'a3c1f0a6-0b6d-4f43-9a35-6f9a8a1d2e01' : 'b3c1f0a6-0b6d-4f43-9a35-6f9a8a1d2e02',
    reportId: report.id,
    docxSha256: 'a'.repeat(64),
    artifact: {
      path: `sha256/${'e'.repeat(64)}.pdf`,
      sha256: 'e'.repeat(64),
      mediaType: 'application/pdf',
      sizeBytes: 2048,
    },
    converter: 'libreoffice',
    converterVersion: '24.2.7.2',
    createdAt: '2026-12-11T00:00:00Z',
    pdfa: {
      flavour: '2b',
      result,
      validator: { kind: 'verapdf', label: 'veraPDF', version: '1.26.2' },
      report: reportArtifact,
    },
  };
}

it('o PDF/A conforme diz o validador; o reprovado nunca recebe rótulo de conformidade', async () => {
  const openReport = vi.fn(async () => ({
    path: 'preview/r.json',
    fileName: 'r.json',
    mediaType: 'application/json',
    sha256: reportArtifact.sha256,
    sizeBytes: 512,
  }));
  const client = createMemoryClient({
    reports: { [appraisalId]: [report] },
    overrides: {
      listReportPdfs: async () => [pdfaPdf('reprovado'), pdfaPdf('conforme')],
      openReportPdfaReport: openReport,
    },
  });
  renderPdfs(client);

  await screen.findByText('PDF/A-2b validado pelo veraPDF 1.26.2 (LibreOffice 24.2.7.2)');
  const rejected = screen.getByText(
    'PDF reprovado na validação PDF/A pelo veraPDF 1.26.2; não é PDF/A-2b (LibreOffice 24.2.7.2)',
  );
  expect(rejected.textContent).not.toMatch(/validado pelo|conforme/);
  const reportButtons = screen.getAllByRole('button', { name: 'Abrir relatório de validação' });
  expect(reportButtons).toHaveLength(2);
  const [rejectedReport] = reportButtons;
  if (!rejectedReport) throw new Error('botão do relatório reprovado ausente');
  fireEvent.click(rejectedReport);
  await waitFor(() => expect(openReport).toHaveBeenCalledWith(pdfaPdf('reprovado').id));
});

it('rotula cada resultado de PDF/A e o PDF derivado comum', () => {
  const plain = { ...pdfaPdf('conforme'), pdfa: null };
  expect(reportPdfLabel(plain)).toBe('PDF derivado (LibreOffice 24.2.7.2)');
  expect(reportPdfLabel(pdfaPdf('reprovado'))).toMatch(/^PDF reprovado na validação PDF\/A/);
});
