import type { TimeSignature } from "./bridge";
import { timeSignatureOf, timeSignaturesFor, timeSignatureText } from "./model/timeSignatures";

export interface TimeSignaturePickerProps {
  timeSignature: TimeSignature;
  onChange(timeSignature: TimeSignature): void;
}

export function TimeSignaturePicker({ timeSignature, onChange }: TimeSignaturePickerProps) {
  return (
    <select
      aria-label="Time signature"
      title="The song's time signature. Changing it moves nothing: the bars are counted afresh."
      value={timeSignatureText(timeSignature)}
      onChange={(event) => {
        event.target.blur();
        onChange(timeSignatureOf(event.target.value));
      }}
    >
      {timeSignaturesFor(timeSignature).map((text) => (
        <option key={text} value={text}>
          {text}
        </option>
      ))}
    </select>
  );
}
