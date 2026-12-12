import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  usableVersion,
  type FactorSourceDocument,
  type FactorSourceRecord,
} from "@aimob/contracts";
import { integrityIncidents, verifiedRecords, type AimobClient } from "./api";
import { NumberInput } from "./FactorNumberInput";
import { IntegrityIncidentNote } from "./workbench/shared/IntegrityIncidentNote";

/**
 * F1 (#707): biblioteca versionada de fontes de fatores. A preparação sobre a amostra auditada está em
 * `FactorPreparation.tsx`.
 * Toda avaliação documental, prazo de revisão e domínio é feita pelo núcleo; esta tela só
 * declara e mostra o que foi congelado. Nada aqui homogeneíza, calcula intervalo ou adota valor.
 */

const originLabel = {
  technical_entity: "Entidade técnica",
  author_study: "Estudo de autor",
} as const;

function list(text: string): string[] {
  return text
    .split(";")
    .map((item) => item.trim())
    .filter(Boolean);
}

function emptySourceDocument(): FactorSourceDocument {
  return {
    title: "",
    origin: "technical_entity",
    authorEntity: "",
    methodology: "",
    sampling: "",
    calculations: "",
    composition: "additive_with_separate_offer",
    applicationField: {
      characteristics: [],
      typologies: [],
      regions: [],
      validFrom: "",
      validUntil: "",
    },
    ascertainedAt: "",
    reviewedAt: "",
    conditions: "",
    limitations: "",
    evidenceRefs: [],
  };
}

type Characteristic =
  FactorSourceDocument["applicationField"]["characteristics"][number];

/** Declaração de uma versão da fonte: origem, metodologia, campo de aplicação e evidências. */
export function FactorSourceForm({
  initial,
  appraisalId,
  evidence,
  disabled,
  submitLabel,
  onSubmit,
}: {
  initial: FactorSourceDocument;
  appraisalId: string;
  evidence: readonly { id: string; originalName: string }[];
  disabled: boolean;
  submitLabel: string;
  onSubmit: (document: FactorSourceDocument) => Promise<void>;
}) {
  const [draft, setDraft] = useState<FactorSourceDocument>(initial);
  const [typologies, setTypologies] = useState(
    initial.applicationField.typologies.join("; "),
  );
  const [regions, setRegions] = useState(
    initial.applicationField.regions.join("; "),
  );
  const [error, setError] = useState("");
  const set = (patch: Partial<FactorSourceDocument>) =>
    setDraft((previous) => ({ ...previous, ...patch }));
  const field = draft.applicationField;
  const setField = (patch: Partial<FactorSourceDocument["applicationField"]>) =>
    set({ applicationField: { ...field, ...patch } });
  const setCharacteristic = (index: number, next: Characteristic) =>
    setField({
      characteristics: field.characteristics.map((item, i) =>
        i === index ? next : item,
      ),
    });
  const text = (
    label: string,
    key: keyof FactorSourceDocument,
    long = false,
  ) => (
    <label>
      {label}
      {long ? (
        <textarea
          value={String(draft[key])}
          disabled={disabled}
          onChange={(e) =>
            set({ [key]: e.target.value } as Partial<FactorSourceDocument>)
          }
        />
      ) : (
        <input
          value={String(draft[key])}
          disabled={disabled}
          onChange={(e) =>
            set({ [key]: e.target.value } as Partial<FactorSourceDocument>)
          }
        />
      )}
    </label>
  );
  const date = (
    label: string,
    value: string,
    apply: (value: string) => void,
  ) => (
    <label>
      {label}
      <input
        type="date"
        value={value}
        disabled={disabled}
        onChange={(e) => apply(e.target.value)}
      />
    </label>
  );
  const cited = new Set(
    draft.evidenceRefs
      .filter((ref) => ref.appraisalId === appraisalId)
      .map((ref) => ref.evidenceId),
  );

  return (
    <form
      className="runtime-form-grid"
      aria-label="Declaração da fonte de fatores"
      onSubmit={(e) => {
        e.preventDefault();
        setError("");
        void onSubmit({
          ...draft,
          applicationField: {
            ...field,
            typologies: list(typologies),
            regions: list(regions),
          },
        }).catch((cause: unknown) =>
          setError(
            cause instanceof Error ? cause.message : "Publicação recusada.",
          ),
        );
      }}
    >
      {text("Título", "title")}
      <label>
        Origem
        <select
          value={draft.origin}
          disabled={disabled}
          onChange={(e) =>
            set({ origin: e.target.value as FactorSourceDocument["origin"] })
          }
        >
          {Object.entries(originLabel).map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {text("Entidade ou autor", "authorEntity")}
      {text("Metodologia", "methodology", true)}
      {text("Amostragem", "sampling", true)}
      {text("Cálculos", "calculations", true)}
      {text("Condições de uso", "conditions", true)}
      {text("Limitações", "limitations", true)}
      {date("Data de apuração", draft.ascertainedAt, (value) =>
        set({ ascertainedAt: value }),
      )}
      {date("Data da revisão", draft.reviewedAt, (value) =>
        set({ reviewedAt: value }),
      )}
      {date("Período: início", field.validFrom, (value) =>
        setField({ validFrom: value }),
      )}
      {date("Período: fim", field.validUntil, (value) =>
        setField({ validUntil: value }),
      )}
      <label>
        Tipologias abrangidas (separadas por ;)
        <input
          value={typologies}
          disabled={disabled}
          onChange={(e) => setTypologies(e.target.value)}
        />
      </label>
      <label>
        Regiões abrangidas (separadas por ;)
        <input
          value={regions}
          disabled={disabled}
          onChange={(e) => setRegions(e.target.value)}
        />
      </label>
      <fieldset>
        <legend>Características e campo de cada fator</legend>
        {field.characteristics.map((item, index) => (
          <CharacteristicRow
            key={index}
            item={item}
            disabled={disabled}
            onChange={(next) => setCharacteristic(index, next)}
            onRemove={() =>
              setField({
                characteristics: field.characteristics.filter(
                  (_, i) => i !== index,
                ),
              })
            }
          />
        ))}
        <button
          type="button"
          disabled={disabled}
          onClick={() =>
            setField({
              characteristics: [
                ...field.characteristics,
                { key: "", minimum: 1, maximum: 1, inputField: null },
              ],
            })
          }
        >
          Adicionar característica
        </button>
      </fieldset>
      <fieldset>
        <legend>Evidências deste caso citadas pela fonte</legend>
        {evidence.length === 0 && <p>Nenhuma evidência anexada a este caso.</p>}
        {evidence.map((item) => (
          <label key={item.id}>
            <input
              type="checkbox"
              checked={cited.has(item.id)}
              disabled={disabled}
              onChange={(e) =>
                set({
                  evidenceRefs: e.target.checked
                    ? [
                        ...draft.evidenceRefs,
                        { appraisalId, evidenceId: item.id },
                      ]
                    : draft.evidenceRefs.filter(
                        (ref) =>
                          !(
                            ref.appraisalId === appraisalId &&
                            ref.evidenceId === item.id
                          ),
                      ),
                })
              }
            />
            {item.originalName}
          </label>
        ))}
      </fieldset>
      {error && <p role="alert">{error}</p>}
      <button type="submit" disabled={disabled}>
        {submitLabel}
      </button>
    </form>
  );
}

function CharacteristicRow({
  item,
  disabled,
  onChange,
  onRemove,
}: {
  item: Characteristic;
  disabled: boolean;
  onChange: (next: Characteristic) => void;
  onRemove: () => void;
}) {
  const input = item.inputField;
  return (
    <div
      className="runtime-form-grid"
      aria-label={`Característica ${item.key || "nova"}`}
    >
      <label>
        Variável do caso
        <input
          value={item.key}
          disabled={disabled}
          onChange={(e) => onChange({ ...item, key: e.target.value })}
        />
      </label>
      <NumberInput
        label="Fator mínimo"
        value={item.minimum}
        disabled={disabled}
        onChange={(minimum) => onChange({ ...item, minimum })}
      />
      <NumberInput
        label="Fator máximo"
        value={item.maximum}
        disabled={disabled}
        onChange={(maximum) => onChange({ ...item, maximum })}
      />
      <label>
        Domínio da característica
        <select
          value={input?.kind ?? ""}
          disabled={disabled}
          onChange={(e) =>
            onChange({
              ...item,
              inputField:
                e.target.value === "numeric"
                  ? { kind: "numeric", unit: "", minimum: 0, maximum: 0 }
                  : e.target.value === "text"
                    ? { kind: "text", values: [] }
                    : null,
            })
          }
        >
          <option value="">Não declarado (fonte pendente)</option>
          <option value="numeric">Numérico</option>
          <option value="text">Categorias</option>
        </select>
      </label>
      {input?.kind === "numeric" && (
        <>
          <label>
            Unidade
            <input
              value={input.unit}
              disabled={disabled}
              onChange={(e) =>
                onChange({
                  ...item,
                  inputField: { ...input, unit: e.target.value },
                })
              }
            />
          </label>
          <NumberInput
            label="Domínio mínimo"
            value={input.minimum}
            disabled={disabled}
            onChange={(minimum) =>
              onChange({ ...item, inputField: { ...input, minimum } })
            }
          />
          <NumberInput
            label="Domínio máximo"
            value={input.maximum}
            disabled={disabled}
            onChange={(maximum) =>
              onChange({ ...item, inputField: { ...input, maximum } })
            }
          />
        </>
      )}
      {input?.kind === "text" && (
        <label>
          Categorias (separadas por ;)
          <input
            defaultValue={input.values.join("; ")}
            disabled={disabled}
            onBlur={(e) =>
              onChange({
                ...item,
                inputField: { kind: "text", values: list(e.target.value) },
              })
            }
          />
        </label>
      )}
      <button type="button" disabled={disabled} onClick={onRemove}>
        Remover característica
      </button>
    </div>
  );
}

function sourceStatus(record: FactorSourceRecord): string {
  if (record.withdrawals.length) return "Retirada de novo uso";
  const last = record.versions.at(-1);
  return last?.application.state === "documented" ? "Documentada" : "Pendente";
}

/** Biblioteca do escritório e estudos do caso: publicar, versionar e retirar, sem apagar. */
export function FactorSourceLibrary({
  client,
  appraisalId,
  evidence,
  disabled,
}: {
  client: AimobClient;
  appraisalId: string;
  evidence: readonly { id: string; originalName: string }[];
  disabled: boolean;
}) {
  const sources = useQuery({
    queryKey: ["factor-sources"],
    queryFn: () => client.listFactorSources(),
  });
  const [creating, setCreating] = useState<"organization" | "case" | null>(
    null,
  );
  const [revising, setRevising] = useState<string | null>(null);
  const [withdrawal, setWithdrawal] = useState<Record<string, string>>({});
  const [error, setError] = useState("");
  const visible = verifiedRecords(sources.data ?? []).filter(
    (record) =>
      record.scope === "organization" || record.appraisalId === appraisalId,
  );
  // O incidente não diz o escopo da fonte: aparece em toda avaliação, sem ação.
  const incidents = integrityIncidents(sources.data ?? []);

  return (
    <section className="runtime-card" aria-label="Fontes de fatores">
      <h2>Fontes de fatores</h2>
      <p>
        Cada versão é congelada com suas evidências. Uma nova versão não altera
        os usos anteriores; a retirada impede novo uso e preserva o histórico. A
        fonte documentada não estabelece qualificação científica.
      </p>
      {error && <p role="alert">{error}</p>}
      {sources.isSuccess && visible.length === 0 && incidents.length === 0 && (
        <p>Nenhuma fonte publicada.</p>
      )}
      {incidents.map((incident) => (
        <IntegrityIncidentNote
          key={incident.id}
          record="Fonte"
          identity={`${incident.id.slice(0, 8)}, versão ${incident.version}`}
          reason={incident.reason}
        />
      ))}
      <table>
        <thead>
          <tr>
            <th scope="col">Fonte</th>
            <th scope="col">Escopo</th>
            <th scope="col">Versão</th>
            <th scope="col">Situação</th>
            <th scope="col">Pendências</th>
            <th scope="col">Ações</th>
          </tr>
        </thead>
        <tbody>
          {visible.map((record) => {
            const last = record.versions.at(-1);
            const open = usableVersion(record);
            return (
              <tr key={record.id}>
                <th scope="row" className="runtime-row-header">{last?.document.title}</th>
                <td>
                  {record.scope === "case" ? "Estudo deste caso" : "Biblioteca"}
                </td>
                <td>{last?.version}</td>
                <td>{sourceStatus(record)}</td>
                <td>{last?.application.reasons.join(" ") || "Sem pendências"}</td>
                <td>
                  {open && (
                    <>
                      <button
                        type="button"
                        disabled={disabled}
                        onClick={() => setRevising(record.id)}
                      >
                        Nova versão
                      </button>
                      <input
                        aria-label={`Justificativa da retirada de ${last?.document.title}`}
                        placeholder="Justificativa da retirada"
                        value={withdrawal[record.id] ?? ""}
                        disabled={disabled}
                        onChange={(e) =>
                          setWithdrawal({
                            ...withdrawal,
                            [record.id]: e.target.value,
                          })
                        }
                      />
                      <button
                        type="button"
                        disabled={
                          disabled || !(withdrawal[record.id] ?? "").trim()
                        }
                        onClick={() =>
                          void client
                            .withdrawFactorSource(
                              record.id,
                              withdrawal[record.id] ?? "",
                            )
                            .then(() => sources.refetch())
                            .catch((cause: unknown) =>
                              setError(
                                cause instanceof Error
                                  ? cause.message
                                  : "Retirada recusada.",
                              ),
                            )
                        }
                      >
                        Retirar
                      </button>
                    </>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {revising &&
        (() => {
          const record = visible.find((item) => item.id === revising);
          const last = record?.versions.at(-1);
          if (!record || !last) return null;
          return (
            <FactorSourceForm
              key={`${record.id}:${last.version}`}
              initial={last.document}
              appraisalId={appraisalId}
              evidence={evidence}
              disabled={disabled}
              submitLabel={`Publicar versão ${last.version + 1}`}
              onSubmit={async (document) => {
                await client.addFactorSourceVersion(
                  record.id,
                  last.version,
                  document,
                );
                setRevising(null);
                await sources.refetch();
              }}
            />
          );
        })()}
      <div>
        <button
          type="button"
          disabled={disabled}
          onClick={() => setCreating("organization")}
        >
          Nova fonte da biblioteca
        </button>
        <button
          type="button"
          disabled={disabled}
          onClick={() => setCreating("case")}
        >
          Novo estudo deste caso
        </button>
      </div>
      {creating && (
        <FactorSourceForm
          key={creating}
          initial={emptySourceDocument()}
          appraisalId={appraisalId}
          evidence={evidence}
          disabled={disabled}
          submitLabel="Publicar versão 1"
          onSubmit={async (document) => {
            await client.createFactorSource({
              scope: creating,
              appraisalId: creating === "case" ? appraisalId : null,
              document,
            });
            setCreating(null);
            await sources.refetch();
          }}
        />
      )}
    </section>
  );
}
