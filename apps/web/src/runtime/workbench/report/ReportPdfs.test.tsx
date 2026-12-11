import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { expect, it, vi } from '#test';
import { createMemoryClient, type AimobClient, type ReportRecord } from '../../../client';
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

it('sem conversor, explica o motivo e mantém só o DOCX', async () => {
  const reason = 'Nenhum conversor de PDF foi encontrado neste computador.';
  const generateSpy = vi.fn();
  const client = createMemoryClient({
    reports: { [appraisalId]: [report] },
    overrides: {
      reportPdfConverters: async () => ({ converters: [], unavailableReason: reason }),
      generateReportPdf: generateSpy,
    },
  });
  renderPdfs(client);

  await screen.findByText(reason);
  expect(screen.getByRole('button', { name: 'Gerar PDF' }).hasAttribute('disabled')).toBe(true);
  expect(generateSpy).not.toHaveBeenCalled();
});
