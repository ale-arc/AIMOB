import {
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type {
  FactorPreparation,
  FactorPreparationResult,
  FactorSourceRecord,
  RuntimeDocument,
} from "@aimob/contracts";
import { expect, it, vi } from "#test";
import { createMemoryClient, verifiedRecords } from "../client";
import { newDocument } from "./document";
import { FactorPreparationEditor, FactorPreparationView } from "./FactorPreparation";
import { FactorSourceLibrary } from "./FactorSources";

const subjectId = "12345678-1234-4234-8234-123456789abc";
const hash = "a".repeat(64);

function document(paradigm = false): RuntimeDocument {
  const base = newDocument();
  return {
    ...base,
    variables: [
      {
        key: "area",
        label: "Área",
        unit: "m²",
        representation: "quantitative",
      },
      { key: "region", label: "Região", unit: "", representation: "text" },
      { key: "typology", label: "Tipologia", unit: "", representation: "text" },
    ],
    subjects: [
      {
        id: subjectId,
        designation: "Avaliando DEMO",
        values: { area: 10 },
        ...(paradigm
          ? {
              dossier: {
                characterization: {
                  address: "Rua DEMO",
                  registration: "Matrícula DEMO",
                  documentaryDescription: "Documental",
                  physicalDescription: "Física",
                  occupation: "Desocupado",
                },
                paradigm: {
                  kind: "hypothetical",
                  justification: "Hipótese pedida pelo contratante.",
                },
                assumptions: "Pressupostos",
                limitations: "Limitações",
              },
            }
          : {}),
      } as RuntimeDocument["subjects"][number],
    ],
    sample: [
      {
        id: "A",
        values: { area: 10 },
        excluded: false,
        justification: "",
        source: "DEMO",
        dataNature: "offer",
      },
      {
        id: "D",
        values: { area: 10 },
        excluded: true,
        justification: "Excluído",
        source: "DEMO",
      },
    ],
  };
}

const source: FactorSourceRecord = {
  id: "source-1",
  scope: "organization",
  appraisalId: null,
  createdAt: "2026-10-06T00:00:00Z",
  versions: [
    {
      sourceId: "source-1",
      version: 2,
      scope: "organization",
      appraisalId: null,
      document: {
        title: "Estudo DEMO",
        origin: "technical_entity",
        authorEntity: "Entidade DEMO",
        methodology: "M",
        sampling: "S",
        calculations: "C",
        composition: "additive_with_separate_offer",
        applicationField: {
          characteristics: [
            { key: "area", minimum: 0.5, maximum: 2, inputField: null },
          ],
          typologies: ["DEMO"],
          regions: ["DEMO"],
          validFrom: "2022-01-01",
          validUntil: "2028-12-31",
        },
        ascertainedAt: "2022-01-01",
        reviewedAt: "2024-01-01",
        conditions: "Cond",
        limitations: "Lim",
        evidenceRefs: [],
      },
      evidenceSnapshots: [],
      actorId: "local",
      recordedAt: "2026-10-06T00:00:00Z",
      hash,
      application: { state: "documented", reasons: [] },
      scientificQualification: { status: "not_established", reasons: [] },
    },
  ],
  withdrawals: [],
};

function editor(doc: RuntimeDocument, sources: FactorSourceRecord[]) {
  let current: FactorPreparation | undefined;
  const onChange = vi.fn((next: FactorPreparation) => {
    current = next;
  });
  const view = render(
    <FactorPreparationEditor
      document={doc}
      sources={sources}
      disabled={false}
      onChange={onChange}
      onRemove={() => {}}
    />,
  );
  return { view, onChange, current: () => current };
}

it("prepara só elementos ativos, com oferta a justificar e nenhum fator presumido", () => {
  const { current } = editor(document(), [source]);
  fireEvent.click(
    screen.getByRole("button", {
      name: "Preparar fatores sobre a amostra auditada",
    }),
  );
  expect(current()?.assignments).toEqual([
    { elementId: "A", offer: { value: 1, justification: "" }, factors: [] },
  ]);
  expect(current()?.reference.kind).toBe("appraised_property");
  expect(current()?.contextKeys).toEqual({
    typologyKey: "region",
    regionKey: "typology",
  });
});

it("só oferece a situação paradigma quando declarada no dossiê", () => {
  const preparation: FactorPreparation = {
    subjectId,
    reference: { kind: "appraised_property", justification: "" },
    contextKeys: { typologyKey: "typology", regionKey: "region" },
    assignments: [],
  };
  const undeclared = editor(
    { ...document(), factorPreparation: preparation },
    [],
  );
  const option = within(
    screen.getByLabelText("Referência dos fatores"),
  ).getByRole("option", {
    name: "Situação paradigma declarada no dossiê",
  }) as HTMLOptionElement;
  expect(option.disabled).toBe(true);
  undeclared.view.unmount();
  editor({ ...document(true), factorPreparation: preparation }, []);
  const declared = within(
    screen.getByLabelText("Referência dos fatores"),
  ).getByRole("option", {
    name: "Situação paradigma declarada no dossiê",
  }) as HTMLOptionElement;
  expect(declared.disabled).toBe(false);
});

it("a tabela de atribuições tem o elemento ativo como cabeçalho da linha", () => {
  const preparation: FactorPreparation = {
    subjectId,
    reference: { kind: "appraised_property", justification: "" },
    contextKeys: { typologyKey: "typology", regionKey: "region" },
    assignments: [],
  };
  editor({ ...document(), factorPreparation: preparation }, []);
  const table = screen.getByRole("table", { name: "Atribuições por elemento" });
  expect(
    within(table).getAllByRole("rowheader").map((cell) => cell.textContent),
  ).toEqual(["A"]);
});

it("cita a versão aberta da fonte por versão e hash, e não oferece fonte retirada", () => {
  const preparation: FactorPreparation = {
    subjectId,
    reference: { kind: "appraised_property", justification: "" },
    contextKeys: { typologyKey: "typology", regionKey: "region" },
    assignments: [
      {
        elementId: "A",
        offer: { value: 1, justification: "Oferta" },
        factors: [],
      },
    ],
  };
  const { current, view } = editor(
    { ...document(), factorPreparation: preparation },
    [source],
  );
  fireEvent.click(screen.getByRole("button", { name: "Adicionar fator" }));
  expect(current()?.assignments[0]?.factors[0]).toEqual({
    characteristicKey: "area",
    value: 1,
    sourceRef: { sourceId: "source-1", version: 2, hash },
  });
  view.unmount();
  const withdrawn = {
    ...source,
    withdrawals: [
      {
        id: "w",
        sourceId: "source-1",
        justification: "Superada",
        actorId: "local",
        recordedAt: "",
        hash,
      },
    ],
  };
  editor({ ...document(), factorPreparation: preparation }, [withdrawn]);
  expect(
    (
      screen.getByRole("button", {
        name: "Adicionar fator",
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
});

it("publica e retira fonte da biblioteca sem apagar a versão", async () => {
  const client = createMemoryClient();
  render(
    <QueryClientProvider
      client={
        new QueryClient({ defaultOptions: { queries: { retry: false } } })
      }
    >
      <FactorSourceLibrary
        client={client}
        appraisalId="case-1"
        evidence={[]}
        disabled={false}
      />
    </QueryClientProvider>,
  );
  await screen.findByText("Nenhuma fonte publicada.");
  fireEvent.click(
    screen.getByRole("button", { name: "Nova fonte da biblioteca" }),
  );
  fireEvent.change(screen.getByLabelText("Título"), {
    target: { value: "Estudo de oferta" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Publicar versão 1" }));
  await screen.findByText("Estudo de oferta");
  fireEvent.change(
    screen.getByLabelText("Justificativa da retirada de Estudo de oferta"),
    {
      target: { value: "Superada por pesquisa nova" },
    },
  );
  fireEvent.click(screen.getByRole("button", { name: "Retirar" }));
  await screen.findByText("Retirada de novo uso");
  const [record] = verifiedRecords(await client.listFactorSources());
  expect(record?.versions).toHaveLength(1);
});

it("fonte sem pendência diz que não há pendência em vez de \"—\"", async () => {
  const client = createMemoryClient();
  const list = client.listFactorSources.bind(client);
  Object.assign(client, {
    listFactorSources: async (...args: Parameters<typeof list>) =>
      verifiedRecords(await list(...args)).map((record) => ({
        kind: "verified" as const,
        record: {
          ...record,
          versions: record.versions.map((version) => ({
            ...version,
            application: { ...version.application, reasons: [] },
          })),
        },
      })),
  });
  render(
    <QueryClientProvider
      client={
        new QueryClient({ defaultOptions: { queries: { retry: false } } })
      }
    >
      <FactorSourceLibrary
        client={client}
        appraisalId="case-1"
        evidence={[]}
        disabled={false}
      />
    </QueryClientProvider>,
  );
  await screen.findByText("Nenhuma fonte publicada.");
  fireEvent.click(
    screen.getByRole("button", { name: "Nova fonte da biblioteca" }),
  );
  fireEvent.change(screen.getByLabelText("Título"), {
    target: { value: "Estudo de oferta" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Publicar versão 1" }));
  const title = await screen.findByText("Estudo de oferta");
  const row = title.closest("tr")!;
  expect(row).toHaveTextContent("Sem pendências");
  expect(row).not.toHaveTextContent("—");
});

it("marca a fonte divergente do selo como incidente, sem ação, e mantém as outras", async () => {
  const divergent: FactorSourceRecord = {
    ...source,
    id: "0b6f1c52-5a1c-4c0e-9d0a-3f7e2b1a9c11",
    versions: source.versions.map((version) => ({
      ...version,
      document: { ...version.document, title: "Estudo adulterado" },
    })),
  };
  const client = createMemoryClient({
    factorSources: [source, divergent],
    integrityIncidents: [divergent.id],
  });
  render(
    <QueryClientProvider
      client={
        new QueryClient({ defaultOptions: { queries: { retry: false } } })
      }
    >
      <FactorSourceLibrary
        client={client}
        appraisalId="case-1"
        evidence={[]}
        disabled={false}
      />
    </QueryClientProvider>,
  );
  const incident = await screen.findByRole("note", {
    name: "Incidente de integridade da fonte 0b6f1c52, versão 1",
  });
  expect(incident).toHaveTextContent("Publicação da fonte diverge do seu selo.");
  expect(within(incident).queryByRole("button")).toBeNull();
  expect(screen.queryByText(/Estudo adulterado/)).toBeNull();
  // Só a fonte conferida continua com as ações.
  expect(screen.getByRole("rowheader", { name: "Estudo DEMO" })).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "Nova versão" })).toHaveLength(1);
  expect(screen.getAllByRole("button", { name: "Retirar" })).toHaveLength(1);
});

it("mostra a preparação congelada sem estimativa adotável", () => {
  const result = {
    sources_contract: { version: "1.0.0", sha256: hash },
    engine_version: "2.0.0",
    input_hash: hash,
    subject_property_id: subjectId,
    classification: "source_preparation",
    preparation: {
      subjectId,
      referenceDate: "2026-10-06",
      canonicalSampleHash: hash,
      reference: {
        kind: "appraised_property",
        id: subjectId,
        designation: "Avaliando DEMO",
        justification: "J",
      },
      contextKeys: { typologyKey: "typology", regionKey: "region" },
      priceBasis: {
        dependentKey: "price",
        label: "Preço",
        unit: "R$/m²",
        baseLabel: "Área",
        referenceBase: 10,
        source: "amostra",
        category: {
          kind: "unit",
          baseKey: "area",
          currencyUnit: "R$",
          baseUnit: "m²",
        },
      },
      elements: [
        {
          id: "A",
          observedValue: 100,
          dataNature: "offer",
          collectedAt: "2026-10-01",
          source: "DEMO",
          excluded: false,
          justification: "",
          baseValue: 10,
          assignment: null,
        },
        {
          id: "B",
          observedValue: null,
          dataNature: null,
          collectedAt: null,
          source: "DEMO",
          excluded: true,
          justification: "",
          baseValue: 12.5,
          assignment: null,
        },
      ],
      sourceVersions: source.versions,
    },
    scientificQualification: { status: "not_established", reasons: [] },
    eligibility: {
      homogenization: false,
      precision: false,
      adoption: false,
      reasons: ["A preparação não produz estimativa adotável."],
    },
  } as FactorPreparationResult;
  const { container } = render(<FactorPreparationView result={result} />);
  const versions = screen.getByRole("table", {
    name: "Versões de fonte congeladas",
  });
  expect(within(versions).getByRole("cell", { name: "Estudo DEMO" })).toBeTruthy();
  const elements = screen.getByRole("table", {
    name: "Elementos congelados na preparação",
  });
  const missing = within(elements)
    .getByRole("rowheader", { name: "B" })
    .closest("tr")!;
  expect(missing.textContent).toContain("Excluído");
  expect(missing.textContent).toContain("Não registrado na amostra auditada");
  expect(missing.textContent).toContain("12,5");
  expect(container.textContent).not.toContain("—");
  for (const header of container.querySelectorAll("th"))
    expect(header.getAttribute("scope")).toBeTruthy();
  expect(screen.getByRole("note").textContent).toContain(
    "não produz estimativa adotável",
  );
});
