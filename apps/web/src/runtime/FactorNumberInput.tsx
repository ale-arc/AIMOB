import { useState } from "react";
import { readNumber } from "./decimal";

/** Campo decimal em pt-BR: grava só valores legíveis; a validação do campo é do núcleo. */
export function NumberInput({
  label,
  value,
  disabled,
  onChange,
}: {
  label: string;
  value: number;
  disabled: boolean;
  onChange: (value: number) => void;
}) {
  const [text, setText] = useState(String(value).replace(".", ","));
  return (
    <label>
      {label}
      <input
        inputMode="decimal"
        value={text}
        disabled={disabled}
        onChange={(e) => {
          setText(e.target.value);
          try {
            onChange(readNumber(e.target.value));
          } catch {
            // O valor só é gravado quando legível; o núcleo valida o campo.
          }
        }}
      />
    </label>
  );
}
