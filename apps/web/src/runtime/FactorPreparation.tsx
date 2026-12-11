import {
  usableVersion,
  type FactorAssignment,
  type FactorPreparation,
  type FactorPreparationResult,
  type FactorSourceRecord,
  type RuntimeDocument,
} from "@aimob/contracts";
import { NumberInput } from "./FactorNumberInput";

/**
 * F1 (#707): preparação dos fatores sobre a amostra auditada, a partir das fontes da biblioteca.
 * O núcleo valida e congela; esta tela só declara e mostra o que foi congelado.
 */

const referenceLabel = {
  appraised_property: "Imóvel avaliando real",
  paradigm_situation: "Situação paradigma declarada no dossiê",
} as const;

const natureLabel: Record<string, string> = {
  offer: "Oferta",
  transaction: "Transação",
  assessment: "Avaliação (não admitida como dado ativo)",
  other: "Outra (não admitida como dado ativo)",
};

/** Configuração inicial: oferta neutra exige justificativa; nenhum fator é presumido. */
function initialPreparation(document: RuntimeDocument): FactorPreparation {
  const texts = document.variables.filter(
    (variable) => variable.representation === "text",
  );
  return {
    subjectId: document.subjects[0]?.id ?? "",
    reference: { kind: "appraised_property", justification: "" },
    contextKeys: {
      typologyKey: texts[0]?.key ?? "",
      regionKey: texts[1]?.key ?? texts[0]?.key ?? "",
    },
    assignments: document.sample
      .filter((element) => !element.excluded)
      .map((element) => ({
        elementId: element.id,
        offer: { value: 1, justification: "" },
        factors: [],
      })),
  };
}

/** Atribuição por elemento ativo: natureza do dado, fator de oferta e fatores por fonte. */
export function FactorPreparationEditor({
  document,
  sources,
  disabled,
  onChange,
  onRemove,
}: {
  document: RuntimeDocument;
  sources: readonly FactorSourceRecord[];
  disabled: boolean;
  onChange: (preparation: FactorPreparation) => void;
  onRemove: () => void;
}) {
  const preparation = document.factorPreparation;
  if (!preparation) {
    return (
      <button
        type="button"
        disabled={disabled}
        onClick={() => onChange(initialPreparation(document))}
      >
        Preparar fatores sobre a amostra auditada
      </button>
    );
  }
  const subject = document.subjects.find(
    (item) => item.id === preparation.subjectId,
  );
  const hasParadigm = Boolean(subject?.dossier?.paradigm);
  const textVariables = document.variables.filter(
    (variable) => variable.representation === "text",
  );
  const open = sources.flatMap((record) => {
    const version = usableVersion(record);
    return version ? [version] : [];
  });
  const set = (patch: Partial<FactorPreparation>) =>
    onChange({ ...preparation, ...patch });
  const assignmentFor = (elementId: string): FactorAssignment =>
    preparation.assignments.find((item) => item.elementId === elementId) ?? {
      elementId,
      offer: { value: 1, justification: "" },
      factors: [],
    };
  const setAssignment = (next: FactorAssignment) =>
    set({
      assignments: preparation.assignments.some(
        (item) => item.elementId === next.elementId,
      )
        ? preparation.assignments.map((item) =>
            item.elementId === next.elementId ? next : item,
          )
        : [...preparation.assignments, next],
    });

  return (
    <div aria-label="Preparação de fatores">
      <div className="runtime-form-grid">
        <label>
          Avaliando
          <select
            value={preparation.subjectId}
            disabled={disabled}
            onChange={(e) => set({ subjectId: e.target.value })}
          >
            {document.subjects.map((item) => (
              <option key={item.id} value={item.id}>
                {item.designation}
              </option>
            ))}
          </select>
        </label>
        <label>
          Referência dos fatores
          <select
            value={preparation.reference.kind}
            disabled={disabled}
            onChange={(e) =>
              set({
                reference: {
                  ...preparation.reference,
                  kind: e.target
                    .value as FactorPreparation["reference"]["kind"],
                },
              })
            }
          >
            <option value="appraised_property">
              {referenceLabel.appraised_property}
            </option>
            <option value="paradigm_situation" disabled={!hasParadigm}>
              {referenceLabel.paradigm_situation}
            </option>
          </select>
        </label>
        {!hasParadigm && (
          <p>
            A situação paradigma só é escolhível quando declarada no dossiê do
            avaliando.
          </p>
        )}
        <label>
          Justificativa da referência
          <textarea
            value={preparation.reference.justification}
            disabled={disabled}
            onChange={(e) =>
              set({
                reference: {
                  ...preparation.reference,
                  justification: e.target.value,
                },
              })
            }
          />
        </label>
        {(["typologyKey", "regionKey"] as const).map((key) => (
          <label key={key}>
            {key === "typologyKey"
              ? "Variável de tipologia"
              : "Variável de região"}
            <select
              value={preparation.contextKeys[key]}
              disabled={disabled}
              onChange={(e) =>
                set({
                  contextKeys: {
                    ...preparation.contextKeys,
                    [key]: e.target.value,
                  },
                })
              }
            >
              <option value="">Selecione uma variável de texto</option>
              {textVariables.map((variable) => (
                <option key={variable.key} value={variable.key}>
                  {variable.label}
                </option>
              ))}
            </select>
          </label>
        ))}
      </div>
      <table aria-label="Atribuições por elemento">
        <thead>
          <tr>
            <th>Elemento</th>
            <th>Natureza do dado</th>
            <th>Fator de oferta</th>
            <th>Justificativa da oferta</th>
            <th>Fatores por fonte</th>
          </tr>
        </thead>
        <tbody>
          {document.sample
            .filter((element) => !element.excluded)
            .map((element) => {
              const assignment = assignmentFor(element.id);
              return (
                <tr key={element.id}>
                  <td>{element.id}</td>
                  <td>
                    {element.dataNature
                      ? natureLabel[element.dataNature]
                      : "Não declarada"}
                  </td>
                  <td>
                    <NumberInput
                      label={`Fator de oferta de ${element.id}`}
                      value={assignment.offer.value}
                      disabled={disabled}
                      onChange={(value) =>
                        setAssignment({
                          ...assignment,
                          offer: { ...assignment.offer, value },
                        })
                      }
                    />
                  </td>
                  <td>
                    <textarea
                      aria-label={`Justificativa da oferta de ${element.id}`}
                      value={assignment.offer.justification}
                      disabled={disabled}
                      onChange={(e) =>
                        setAssignment({
                          ...assignment,
                          offer: {
                            ...assignment.offer,
                            justification: e.target.value,
                          },
                        })
                      }
                    />
                  </td>
                  <td>
                    {assignment.factors.map((factor, index) => {
                      const source = open.find(
                        (item) => item.sourceId === factor.sourceRef.sourceId,
                      );
                      const replace = (
                        next: FactorAssignment["factors"][number] | null,
                      ) =>
                        setAssignment({
                          ...assignment,
                          factors: next
                            ? assignment.factors.map((item, i) =>
                                i === index ? next : item,
                              )
                            : assignment.factors.filter((_, i) => i !== index),
                        });
                      return (
                        <div key={index} className="runtime-form-grid">
                          <label>
                            Fonte
                            <select
                              value={factor.sourceRef.sourceId}
                              disabled={disabled}
                              onChange={(e) => {
                                const chosen = open.find(
                                  (item) => item.sourceId === e.target.value,
                                );
                                if (chosen)
                                  replace({
                                    characteristicKey:
                                      chosen.document.applicationField
                                        .characteristics[0]?.key ?? "",
                                    value: factor.value,
                                    sourceRef: {
                                      sourceId: chosen.sourceId,
                                      version: chosen.version,
                                      hash: chosen.hash,
                                    },
                                  });
                              }}
                            >
                              {!source && (
                                <option value={factor.sourceRef.sourceId}>
                                  Versão {factor.sourceRef.version} indisponível
                                  para novo uso
                                </option>
                              )}
                              {open.map((item) => (
                                <option
                                  key={item.sourceId}
                                  value={item.sourceId}
                                >
                                  {item.document.title} · v{item.version}
                                </option>
                              ))}
                            </select>
                          </label>
                          <label>
                            Característica
                            <select
                              value={factor.characteristicKey}
                              disabled={disabled}
                              onChange={(e) =>
                                replace({
                                  ...factor,
                                  characteristicKey: e.target.value,
                                })
                              }
                            >
                              {(
                                source?.document.applicationField
                                  .characteristics ?? []
                              ).map((item) => (
                                <option key={item.key} value={item.key}>
                                  {item.key} ({item.minimum}–{item.maximum})
                                </option>
                              ))}
                            </select>
                          </label>
                          <NumberInput
                            label="Fator"
                            value={factor.value}
                            disabled={disabled}
                            onChange={(value) => replace({ ...factor, value })}
                          />
                          <button
                            type="button"
                            disabled={disabled}
                            onClick={() => replace(null)}
                          >
                            Remover fator
                          </button>
                        </div>
                      );
                    })}
                    <button
                      type="button"
                      disabled={disabled || open.length === 0}
                      onClick={() => {
                        const first = open[0];
                        if (!first) return;
                        setAssignment({
                          ...assignment,
                          factors: [
                            ...assignment.factors,
                            {
                              characteristicKey:
                                first.document.applicationField
                                  .characteristics[0]?.key ?? "",
                              value: 1,
                              sourceRef: {
                                sourceId: first.sourceId,
                                version: first.version,
                                hash: first.hash,
                              },
                            },
                          ],
                        });
                      }}
                    >
                      Adicionar fator
                    </button>
                  </td>
                </tr>
              );
            })}
        </tbody>
      </table>
      <button type="button" disabled={disabled} onClick={onRemove}>
        Descartar preparação
      </button>
    </div>
  );
}

/** Preparação congelada: o que entrou, de onde veio e por que ainda não é estimativa. */
export function FactorPreparationView({
  result,
}: {
  result: FactorPreparationResult;
}) {
  const preparation = result.preparation;
  return (
    <section aria-label="Preparação de fatores congelada">
      <h3>Preparação de fatores</h3>
      <p>
        Referência: {referenceLabel[preparation.reference.kind]} —{" "}
        {preparation.reference.designation}. Data de referência{" "}
        {preparation.referenceDate}. Base de preço:{" "}
        {preparation.priceBasis.label} ({preparation.priceBasis.unit}).
      </p>
      <table>
        <thead>
          <tr>
            <th>Elemento</th>
            <th>Valor observado</th>
            <th>Natureza</th>
            <th>Oferta</th>
            <th>Fatores</th>
          </tr>
        </thead>
        <tbody>
          {preparation.elements.map((element) => (
            <tr key={element.id}>
              <td>
                {element.id}
                {element.excluded ? " (excluído)" : ""}
              </td>
              <td>{element.observedValue ?? "—"}</td>
              <td>
                {element.dataNature ? natureLabel[element.dataNature] : "—"}
              </td>
              <td>{element.assignment?.offer.value ?? "—"}</td>
              <td>
                {element.assignment?.factors
                  .map(
                    (factor) =>
                      `${factor.characteristicKey} ${factor.value} (v${factor.sourceRef.version})`,
                  )
                  .join("; ") || "—"}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <h4>Versões de fonte congeladas</h4>
      <ul>
        {preparation.sourceVersions.map((version) => (
          <li key={`${version.sourceId}:${version.version}`}>
            {version.document.title} · v{version.version} ·{" "}
            {version.hash.slice(0, 12)}
          </li>
        ))}
      </ul>
      <p role="note">
        Qualificação científica não estabelecida.{" "}
        {result.eligibility.reasons.join(" ")}
      </p>
    </section>
  );
}
