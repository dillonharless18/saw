import { useState } from "react";

export interface ColourThemeNameFormProps {
  label: string;
  start: string;
  submit: string;
  onName(name: string): void;
  onCancel(): void;
}

export function ColourThemeNameForm({ label, start, submit, onName, onCancel }: ColourThemeNameFormProps) {
  const [name, setName] = useState(start);
  return (
    <form
      className="colour-theme-name-form"
      onSubmit={(event) => {
        event.preventDefault();
        onName(name);
      }}
    >
      <input aria-label={label} value={name} onChange={(event) => setName(event.target.value)} autoFocus onFocus={(event) => event.target.select()} />
      <button type="submit">{submit}</button>
      <button type="button" className="quiet" onClick={onCancel}>
        Cancel
      </button>
    </form>
  );
}
