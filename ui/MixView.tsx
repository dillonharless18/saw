import { useState } from "react";

import type { LevelView, PluginsView, Tick, TrackSetting, TrackView } from "./bridge";
import { MasterRow, type MasterRowProps } from "./MasterRow";
import { ReverbRow, type ReverbRowProps } from "./ReverbRow";
import { EffectsList, EffectsMenu, type EffectActions } from "./TrackEffects";
import { clickGivingKeysBack } from "./givingKeysBack";
import { MuteAndSolo, PanControl, SendControl, TrackMix } from "./trackMixControls";
import type { TrackSliders } from "./trackSliders";

export interface MixViewProps {
  tracks: readonly TrackView[];
  levels: readonly LevelView[];
  restVolume: number;
  playheadTick: Tick;
  plugins: PluginsView;
  effectActions: EffectActions;
  sliders: TrackSliders;
  master: MasterRowProps;
  reverb: ReverbRowProps;
  onTrackSetting(trackId: number, setting: TrackSetting): Promise<void>;
  onWrite(trackId: number): void;
}

interface Carried {
  from: TrackView;
  place: number;
}

interface Carrying {
  carried: Carried | null;
  onCarry(carried: Carried | null): void;
  onDrop(onto: TrackView): void;
}

type StripProps = Omit<MixViewProps, "tracks" | "levels" | "master" | "reverb"> & { track: TrackView; heard: LevelView | undefined; carrying: Carrying };

const takesTheDrop = (carrying: Carrying, setOver: (over: boolean) => void) => (event: React.DragEvent) => {
  if (carrying.carried === null) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
  setOver(true);
};

function ChannelStrip({ track, heard, restVolume, playheadTick, plugins, effectActions, sliders, onTrackSetting, onWrite, carrying }: StripProps) {
  const [over, setOver] = useState(false);
  return (
    <div
      className={over ? "mix-strip is-drop-target" : "mix-strip"}
      role="group"
      aria-label={`${track.name} strip`}
      onDragOver={takesTheDrop(carrying, setOver)}
      onDragLeave={() => setOver(false)}
      onDrop={(event) => {
        event.preventDefault();
        setOver(false);
        carrying.onDrop(track);
      }}
    >
      <button
        type="button"
        className="quiet mix-strip-name"
        title={`Show ${track.name} in the piano roll, in Write (⌘1).`}
        onClick={clickGivingKeysBack(() => onWrite(track.id))}
      >
        {track.name}
      </button>
      <div className="mix-strip-effects">
        <EffectsList track={track} plugins={plugins} effectActions={effectActions} onCarry={(place) => carrying.onCarry({ from: track, place })} />
        <EffectsMenu track={track} plugins={plugins} onEffect={effectActions.onEffect} />
      </div>
      <div className="mix-strip-knobs">
        <PanControl track={track} playheadTick={playheadTick} sliders={sliders} />
        <SendControl track={track} playheadTick={playheadTick} sliders={sliders} />
      </div>
      <TrackMix track={track} heard={heard} restVolume={restVolume} playheadTick={playheadTick} onTrackSetting={onTrackSetting} />
      <div className="mix-strip-switches">
        <MuteAndSolo track={track} onTrackSetting={onTrackSetting} />
      </div>
    </div>
  );
}

function useCarrying(onMoveEffect: EffectActions["onMoveEffect"]): Carrying {
  const [carried, setCarried] = useState<Carried | null>(null);
  return {
    carried,
    onCarry: setCarried,
    onDrop(onto) {
      if (carried !== null) onMoveEffect(carried.from, carried.place, onto);
      setCarried(null);
    },
  };
}

export function MixView({ tracks, levels, master, reverb, ...strip }: MixViewProps) {
  const carrying = useCarrying(strip.effectActions.onMoveEffect);
  return (
    <section className="mixer" aria-label="Mixer" onDragEnd={() => carrying.onCarry(null)}>
      {tracks.map((track) => (
        <ChannelStrip key={track.id} track={track} heard={levels.find((level) => level.track === track.id)} carrying={carrying} {...strip} />
      ))}
      <div className="mix-strip is-bus" role="group" aria-label="Reverb strip">
        <ReverbRow {...reverb} />
      </div>
      <div className="mix-strip is-bus" role="group" aria-label="Master strip">
        <MasterRow {...master} />
      </div>
    </section>
  );
}
