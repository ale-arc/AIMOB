import { describe, expect, it } from '#test';
import type { RuntimeAppraisal } from '@aimob/contracts';
import { newDocument } from './document';
import { changedSteps, journey, type JourneyInput } from './journey';

function input(overrides: Partial<JourneyInput> = {}): JourneyInput {
  const document = newDocument(true);
  const confirmed: RuntimeAppraisal = {
    id: 'c66b1bb0-e69c-40c1-974f-af4c116ae59d',
    revision: 3,
    documentHash: 'hash-3',
    updatedAt: '2026-12-10T00:00:00Z',
    document,
  };
  return { confirmed, draft: document, executions: [], decisions: [], reports: [], ...overrides };
}

const stateOf = (result: ReturnType<typeof journey>, step: string) =>
  result.steps.find(item => item.step === step)?.state;

describe('jornada de avaliação', () => {
  it('distingue dados em edição dos confirmados e aponta para a confirmação', () => {
    const base = input();
    const draft = { ...base.draft, title: 'Título em edição' };
    const result = journey({ ...base, draft });

    expect(result.editedSteps).toEqual(['Caso']);
    expect(stateOf(result, 'Caso')).toBe('editing');
    expect(stateOf(result, 'Variáveis')).toBe('confirmed');
    expect(result.pending[0]).toMatchObject({
      kind: 'editing',
      target: { step: 'Caso', focus: 'journey-confirm' },
    });
  });

  it('pede execução sobre a revisão atual e marca a execução anterior como histórica', () => {
    const fresh = journey(input());
    expect(stateOf(fresh, 'Modelos')).toBe('needs-execution');
    expect(fresh.pending.find(item => item.kind === 'execution')?.target).toEqual({
      step: 'Modelos',
      focus: 'journey-run-regression',
    });

    const old = journey(
      input({ executions: [{ id: 'run-1', method: 'regression', revision: 2 }] }),
    );
    expect(stateOf(old, 'Resultado')).toBe('historical');
    expect(old.pending.find(item => item.id === 'historical-execution')?.target).toEqual({
      step: 'Resultado',
      executionId: 'run-1',
    });
  });

  it('conserva o avaliando em cada pendência profissional e nunca a resolve sozinho', () => {
    const base = input();
    const [first] = base.draft.subjects;
    const second = { ...first!, id: '4b0b4a2e-8f1f-4f3a-9a77-1f1b8f0d7b10', designation: 'Lote 2' };
    const draft = { ...base.draft, subjects: [first!, second] };
    const result = journey({
      ...base,
      confirmed: { ...base.confirmed, document: draft },
      draft,
      executions: [{ id: 'run-3', method: 'regression', revision: 3 }],
      decisions: [{ subjectId: first!.id }],
    });

    const professional = result.pending.filter(item => item.kind === 'professional');
    expect(professional).toHaveLength(1);
    expect(professional[0]!.target).toEqual({
      step: 'Laudo',
      subjectId: second.id,
      focus: 'journey-decision-reason',
    });
    expect(professional[0]!.message).toContain('Lote 2');
    expect(stateOf(result, 'Laudo')).toBe('professional');
  });

  it('declara a conclusão documental só com laudo pronto', () => {
    const base = input();
    const subjects = base.draft.subjects.map(subject => ({ subjectId: subject.id }));
    const run = { id: 'run-3', method: 'regression', revision: 3 };
    const withoutReport = journey({ ...base, executions: [run], decisions: subjects });
    expect(withoutReport.pending.find(item => item.kind === 'documental')?.target.focus).toBe(
      'journey-report-modality',
    );

    const done = journey({ ...base, executions: [run], decisions: subjects, reports: [{ status: 'ready' }] });
    expect(stateOf(done, 'Laudo')).toBe('documental');
    expect(done.pending).toEqual([]);
  });

  it('segue o método de fatores quando é ele o método ativo', () => {
    const base = input();
    const result = journey({
      ...base,
      executions: [{ id: 'f-1', method: 'factors', revision: 3 }],
    });
    expect(result.method).toBe('factors');
    expect(result.pending.some(item => item.id === 'independent-variables')).toBe(false);
  });

  it('trata a preparação de fatores pela bancada como fatores configurados', () => {
    const base = input();
    const draft = {
      ...base.draft,
      independentVariables: [],
      factors: null,
      factorPreparation: {
        subjectId: base.draft.subjects[0]!.id,
        reference: { kind: 'appraised_property' as const, justification: '' },
        contextKeys: { typologyKey: 'typology', regionKey: 'region' },
        assignments: [],
      },
    };
    const result = journey({ ...base, confirmed: { ...base.confirmed, document: draft }, draft });
    expect(result.method).toBe('factors');
    expect(result.pending.some(item => item.id === 'factors')).toBe(false);
    expect(result.pending.find(item => item.kind === 'execution')?.target.focus).toBe('journey-run-factors');
  });

  it('pede os dados que faltam no campo de origem', () => {
    const base = input();
    const draft = { ...base.draft, title: ' ', subjects: [], sample: [] };
    const result = journey({ ...base, confirmed: { ...base.confirmed, document: draft }, draft });
    expect(result.pending.map(item => item.target)).toEqual(
      expect.arrayContaining([
        { step: 'Caso', focus: 'journey-case-title' },
        { step: 'Avaliandos', focus: 'journey-add-subject' },
        { step: 'Amostra' },
      ]),
    );
    expect(stateOf(result, 'Amostra')).toBe('needs-data');
  });

  it('compara documentos por seção da jornada', () => {
    const document = newDocument(true);
    expect(changedSteps(document, document)).toEqual([]);
    expect(
      changedSteps(document, { ...document, confidenceLevel: 0.9, sample: [], subjects: [] }),
    ).toEqual(['Avaliandos', 'Amostra', 'Modelos']);
  });
});
