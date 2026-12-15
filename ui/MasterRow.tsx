import type { MasterSideView, PluginsView } from "./bridge";
import { FADER_STEPS, stepsInDecibels } from "./faderDecibels";
import { MasterMeter } from "./LevelMeter";
import { Slider } from "./Slider";
import { EffectsList, EffectsMenu, type MasterEffects } from "./TrackEffects";

export const MASTER_AT_REST = FADER_STEPS;

export interface MasterRowProps {
  volume: number;
  setBy?(readout: string): string;
  onVolume(percent: number): Promise<void>;
  onDragStart(): void;
  onDragEnd(): void;
}

export type MasterShownProps = MasterRowProps & { heard: readonly MasterSideView[] };

export const masterTitle = () =>
  "The master volume turns everything you hear down: all the way up is as written. Option-click to put it back there.";

type MasterRowShownProps = MasterShownProps & { plugins: PluginsView; effects: MasterEffects };

export function MasterRow({ volume, setBy, heard, onVolume, onDragStart, onDragEnd, plugins, effects }: MasterRowShownProps) {
  return (
    <div className="bus-row" role="group" aria-label="Master">
      <span className="bus-name">Master</span>
      <Slider
        name="Master: volume"
        label="Vol"
        min={0}
        max={MASTER_AT_REST}
        rest={MASTER_AT_REST}
        value={volume}
        readout={stepsInDecibels}
        title={masterTitle}
        setBy={setBy}
        onChange={onVolume}
        onDragStart={onDragStart}
        onDragEnd={onDragEnd}
      />
      <MasterMeter heard={heard} />
      <EffectsMenu name={effects.chain.name} plugins={plugins} onEffect={effects.actions.onEffect} />
      <EffectsList chain={effects.chain} actions={effects.actions} />
    </div>
  );
}
