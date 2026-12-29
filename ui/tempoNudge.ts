import { refusedWords } from "./refusedEdit";
import type { LiveSlider } from "./useLiveSlider";

export interface TempoNudge {
  onStep(bpm: number): void;
  onStepsEnd(): void;
}

export function tempoNudge(slider: LiveSlider): TempoNudge {
  return {
    onStep: (bpm) => {
      const step = { type: "setTempo", bpm } as const;
      slider.onDragStart();
      void slider.move({ live: { type: "tempo", bpm }, step, refused: refusedWords(step) });
    },
    onStepsEnd: slider.onDragEnd,
  };
}
