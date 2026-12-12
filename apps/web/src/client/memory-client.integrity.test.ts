import type { RuntimeAppraisal, RuntimeExecution } from '@aimob/contracts';
import { describe, expect, it } from '#test';
import { newDocument } from '../runtime/document';
import { createMemoryClient } from './memory-client';
import { integrityIncidents, verifiedRecords } from './types';

/**
 * O dublê recusa o que a leitura selada do núcleo recusa. O lado do núcleo é
 * `crates/aimob-core/tests/sealed_read_integration.rs`.
 */
const base = newDocument(true);
const subjectId = base.subjects[0]!.id;
const evidenceId = 'a3c1f9de-7a52-4a4c-8d7e-0c5d8c1f2b34';
const appraisal: RuntimeAppraisal = {
  id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
  revision: 2,
  documentHash: 'b'.repeat(64),
  updatedAt: '2026-12-11T00:00:00Z',
  document: {
    ...base,
    evidence: [
      {
        id: evidenceId,
        appraisalId: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
        subjectIds: [subjectId],
        createdRevision: 1,
        originalName: 'fachada.png',
        origin: 'Vistoria',
        recordedAt: '2026-12-11T00:00:00Z',
        artifact: {
          path: `sha256/${'c'.repeat(64)}`,
          sha256: 'c'.repeat(64),
          mediaType: 'image/png',
          sizeBytes: 4,
        },
      },
    ],
  },
};
const ids = {
  first: '4a77d372-31db-4129-8761-0dcb4a8419ff',
  search: '5b88e483-42ec-4a3a-9872-1edc5b9520aa',
  second: '6c99f594-53fd-4b4b-a983-2fed6ca631bb',
};
const execution = (id: string, revision: number, method: string) =>
  ({ id, appraisalId: appraisal.id, revision, method, status: 'completed' }) as RuntimeExecution;

const marked = () =>
  createMemoryClient({
    appraisals: [appraisal],
    executions: {
      [appraisal.id]: [
        execution(ids.second, 2, 'regression'),
        execution(ids.search, 1, 'model-search'),
        execution(ids.first, 1, 'regression'),
      ],
    },
    revisionIntegrityIncidents: { [appraisal.id]: [1] },
  });

describe('memory client diante de uma revisão divergente do selo', () => {
  const refused = { code: 'integrity', message: 'Integridade da revisão 1 divergente do selo.' };

  it('recusa abrir o dossiê da revisão marcada e abre o da íntegra', async () => {
    const client = marked();
    await expect(client.openEvidence(appraisal.id, 1, subjectId, evidenceId)).rejects.toMatchObject(
      refused,
    );
    const opened = await client.openEvidence(appraisal.id, 2, subjectId, evidenceId);
    expect(opened.fileName).toBe('fachada.png');
  });

  it('recusa todo cálculo sobre a revisão marcada', async () => {
    const client = marked();
    const reads = [
      (revision: number) => client.incomeSchedule(appraisal.id, revision),
      (revision: number) => client.incomeCapitalization(appraisal.id, revision),
      (revision: number) => client.incomeDcf(appraisal.id, revision),
      (revision: number) => client.involutive(appraisal.id, revision),
      (revision: number) => client.incomeScenarios(appraisal.id, revision),
      (revision: number) => client.exportIncomeScenariosDocx(appraisal.id, revision),
      (revision: number) => client.costReproduction(appraisal.id, revision),
      (revision: number) => client.costReedition(appraisal.id, revision),
      (revision: number) => client.exportCostReeditionDocx(appraisal.id, revision),
      (revision: number) => client.costEvolutive(appraisal.id, revision),
      (revision: number) => client.exportCostEvolutiveDocx(appraisal.id, revision),
    ];
    for (const read of reads) {
      await expect(read(1)).rejects.toMatchObject(refused);
      await expect(read(2)).rejects.toMatchObject({ code: 'unavailable' });
    }
  });

  it('lista como incidente a execução que estima sobre a revisão marcada, e só ela', async () => {
    const listed = await marked().listExecutions(appraisal.id);
    expect(verifiedRecords(listed).map(item => item.id)).toEqual([ids.second, ids.search]);
    expect(integrityIncidents(listed)).toEqual([
      { kind: 'integrityIncident', id: ids.first, reason: refused.message },
    ]);
  });
});

it('um ato ou resultado divergente recusa a conclusão inteira, como no núcleo', async () => {
  const client = createMemoryClient({
    appraisals: [appraisal],
    executions: { [appraisal.id]: [execution(ids.first, 2, 'regression')] },
    integrityIncidents: [ids.first],
  });
  await expect(client.conclusionState(appraisal.id)).rejects.toMatchObject({ code: 'integrity' });
});
