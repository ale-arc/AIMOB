import type { RuntimeDocument } from '@aimob/contracts';

type Element = RuntimeDocument['sample'][number];
type Props = {
  row: Element;
  evidenceFiles: NonNullable<RuntimeDocument['evidence']>;
  disabled: boolean;
  onChange: (next: Element) => void;
};

const photoTypes = ['image/png', 'image/jpeg'];

/** Local identification of a market datum, recorded once on the element and outside the calculation. */
export function ElementIdentification({ row, evidenceFiles, disabled, onChange }: Props) {
  const photos = evidenceFiles.filter(file => photoTypes.includes(file.artifact.mediaType));
  const selected = row.photoEvidenceIds ?? [];
  const update = (patch: Partial<Element>) => {
    const next = { ...row, ...patch };
    if (!next.address) delete next.address;
    if (!next.observedLocally) delete next.observedLocally;
    if (!next.photoEvidenceIds?.length) delete next.photoEvidenceIds;
    onChange(next);
  };
  return (
    <details>
      <summary>Identificação local</summary>
      <label>
        Endereço do elemento {row.id}
        <input
          maxLength={1000}
          disabled={disabled}
          value={row.address ?? ''}
          onChange={e => update({ address: e.target.value })}
        />
      </label>
      <label className="runtime-checkbox">
        <input
          type="checkbox"
          disabled={disabled}
          checked={row.observedLocally ?? false}
          onChange={e => update({ observedLocally: e.target.checked })}
        />
        Características observadas no local pelo autor do laudo · {row.id}
      </label>
      <fieldset disabled={disabled}>
        <legend>Fotografias do elemento {row.id}</legend>
        {photos.length ? (
          photos.map(file => (
            <label className="runtime-checkbox" key={file.id}>
              <input
                type="checkbox"
                checked={selected.includes(file.id)}
                onChange={e =>
                  update({
                    photoEvidenceIds: e.target.checked
                      ? [...selected, file.id]
                      : selected.filter(id => id !== file.id),
                  })
                }
              />
              {file.originalName} · {file.origin}
            </label>
          ))
        ) : (
          <small>Anexe fotografias (PNG ou JPEG) nas evidências desta revisão para vinculá-las.</small>
        )}
      </fieldset>
    </details>
  );
}
