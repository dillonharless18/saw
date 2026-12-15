import { FADER_STEPS } from "./faderDecibels";
import { inPercent } from "./readouts";
import { Slider, SLIDER_END_INSET } from "./Slider";

export const FADER_END_INSET = SLIDER_END_INSET;

interface FaderProps {
  name: string;
  label: string;
  title(readout: string): string;
  setBy?(readout: string): string;
  volume: number;
  restVolume: number;
  onVolume(volume: number): Promise<void>;
}

export function Fader({ name, label, title, setBy, volume, restVolume, onVolume }: FaderProps) {
  return (
    <Slider
      name={name}
      label={label}
      min={0}
      max={FADER_STEPS}
      rest={FADER_STEPS}
      value={(volume / restVolume) * FADER_STEPS}
      readout={inPercent}
      title={title}
      setBy={setBy}
      onChange={(steps) => onVolume((steps / FADER_STEPS) * restVolume)}
    />
  );
}
