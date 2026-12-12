import { TextField } from './IncomeFields';

export type ScenarioChoice<Id extends string> = {
  readonly scenario: Id;
  readonly justification: string;
  readonly professionalName: string;
  readonly professionalRegistration: string;
};

/** Cenário escolhido, com justificativa e responsável; sem escolha é um estado válido. */
export function ScenarioChoiceFields<Id extends string>({
  options,
  choice,
  onChange,
}: {
  options: readonly { id: Id; label: string }[];
  choice: ScenarioChoice<Id> | undefined;
  onChange: (choice: ScenarioChoice<Id> | undefined) => void;
}) {
  return (
    <fieldset aria-label="Escolha do cenário">
      <legend>Escolha e responsabilidade</legend>
      <label>
        Cenário escolhido
        <select
          value={choice?.scenario ?? ''}
          onChange={event => {
            const scenario = event.target.value as Id | '';
            onChange(
              scenario
                ? {
                    scenario,
                    justification: choice?.justification ?? '',
                    professionalName: choice?.professionalName ?? '',
                    professionalRegistration: choice?.professionalRegistration ?? '',
                  }
                : undefined,
            );
          }}
        >
          <option value="">Sem escolha</option>
          {options.map(option => (
            <option key={option.id} value={option.id}>
              {option.label}
            </option>
          ))}
        </select>
      </label>
      {choice && (
        <>
          <TextField
            label="Justificativa da escolha"
            value={choice.justification}
            multiline
            onChange={justification => onChange({ ...choice, justification })}
          />
          <TextField
            label="Profissional responsável"
            value={choice.professionalName}
            onChange={professionalName => onChange({ ...choice, professionalName })}
          />
          <TextField
            label="Registro profissional"
            value={choice.professionalRegistration}
            onChange={professionalRegistration => onChange({ ...choice, professionalRegistration })}
          />
        </>
      )}
    </fieldset>
  );
}
