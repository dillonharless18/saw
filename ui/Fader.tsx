import { Slider, SLIDER_END_INSET } from "./Slider";

const FADER_STEPS = 100;

export const FADER_END_INSET = SLIDER_END_INSET;

interface FaderProps {
  name: string;
  title: string;
  volume: number;
  restVolume: number;
  onVolume(volume: number): Promise<void>;
}

export function Fader({ name, title, volume, restVolume, onVolume }: FaderProps) {
  return (
    <Slider
      name={name}
      min={0}
      max={FADER_STEPS}
      rest={FADER_STEPS}
      value={(volume / restVolume) * FADER_STEPS}
      readout={(steps) => `${steps}%`}
      title={() => title}
      onChange={(steps) => onVolume((steps / FADER_STEPS) * restVolume)}
    />
  );
}
