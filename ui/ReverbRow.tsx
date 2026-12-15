import type { ReverbPart } from "./bridge";
import { Slider } from "./Slider";
import { MOST_REVERB, REVERB_AT_REST, REVERB_PARTS } from "./reverbSettings";

export interface ReverbRowProps {
  size: number;
  mix: number;
  onReverb(part: ReverbPart, percent: number): Promise<void>;
  onDragStart(): void;
  onDragEnd(): void;
}

const LABEL: Record<ReverbPart, string> = { size: "Size", mix: "Mix" };

const TITLE: Record<ReverbPart, (readout: string) => string> = {
  size: (readout) => `The reverb's size: ${readout}, from a small room at 0 to a large hall at 100. Option-click to put it back at 50.`,
  mix: (readout) => `The reverb's mix: ${readout}, how loud the reverb is heard, from none at 0 to 100. Option-click to put it back at 50.`,
};

export function ReverbSliders({ size, mix, onReverb, onDragStart, onDragEnd }: ReverbRowProps) {
  const value: Record<ReverbPart, number> = { size, mix };
  return (
    <>
      {REVERB_PARTS.map((part) => (
        <Slider
          key={part}
          name={`Reverb: ${part}`}
          label={LABEL[part]}
          min={0}
          max={MOST_REVERB}
          rest={REVERB_AT_REST}
          value={value[part]}
          readout={String}
          title={TITLE[part]}
          onChange={(percent) => onReverb(part, percent)}
          onDragStart={onDragStart}
          onDragEnd={onDragEnd}
        />
      ))}
    </>
  );
}

export function ReverbRow(props: ReverbRowProps) {
  return (
    <div className="bus-row" role="group" aria-label="Reverb">
      <span className="bus-name">Reverb</span>
      <ReverbSliders {...props} />
    </div>
  );
}
