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

it('gera o PDF/A-2b pelo motor, lista-o e o abre', async () => {
  const client = createMemoryClient({ reports: { [appraisalId]: [report] } });
  const openSpy = vi.spyOn(client, 'openReportPdf');
  renderPdfs(client);

  fireEvent.click(await screen.findByRole('button', { name: 'Gerar PDF' }));

  await screen.findByText('PDF do laudo, PDF/A-2b (layout 1)');
  fireEvent.click(screen.getByRole('button', { name: 'Abrir PDF' }));
  await waitFor(() => expect(openSpy).toHaveBeenCalledTimes(1));
});

it('mostra o programa que converteu os PDFs gerados antes do motor', async () => {
  const converted: ReportPdf = {
    id: '0d6f7f7e-2f1e-4f4a-9a52-5f3c1d2e9b10',
    reportId: report.id,
    docxSha256: report.artifact!.sha256,
    artifact: {
      path: `sha256/${'b'.repeat(64)}.pdf`,
      sha256: 'b'.repeat(64),
      mediaType: 'application/pdf',
      sizeBytes: 1024,
    },
    renderer: 'libreoffice',
    rendererVersion: '24.2.7.2',
    createdAt: '2026-11-21T10:20:00Z',
  };
  const client = createMemoryClient({
    reports: { [appraisalId]: [report] },
    overrides: { listReportPdfs: async () => [converted] },
  });
  renderPdfs(client);

  await screen.findByText('PDF do laudo, convertido pelo LibreOffice 24.2.7.2');
  expect(screen.getByRole('button', { name: 'Gerar PDF' }).hasAttribute('disabled')).toBe(false);
});
