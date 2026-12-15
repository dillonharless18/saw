import { useState } from "react";

import { followed } from "./automation";
import type { LevelView, MasterSideView, PluginsView, Tick, TrackSetting, TrackView } from "./bridge";
import { EffectSlots } from "./EffectSlots";
import { LevelMeter, MasterMeter } from "./LevelMeter";
import { MASTER_AT_REST, masterTitle, type MasterRowProps, type MasterShownProps } from "./MasterRow";
import { ReverbSliders, type ReverbRowProps } from "./ReverbRow";
import { StripLayout } from "./StripLayout";
import { MENU_KEYS, TrackColourMenu, useMenuOpener } from "./TrackMenu";
import { trackColourStyle, type TrackColour } from "./trackColours";
import { chainActionsOf, type EffectActions } from "./TrackEffects";
import { trackChainOf } from "./effectsMenu";
import { UprightFader } from "./UprightFader";
import { clickGivingKeysBack } from "./givingKeysBack";
import { MuteAndSolo, PanControl, SendSlider, setByCurve } from "./trackMixControls";
import type { TrackSliders } from "./trackSliders";

export interface MixViewProps {
  tracks: readonly TrackView[];
  levels: readonly LevelView[];
  masterLevel: readonly MasterSideView[];
  restVolume: number;
  playheadTick: Tick;
  plugins: PluginsView;
  effectActions: EffectActions;
  sliders: TrackSliders;
  master: MasterRowProps;
  reverb: ReverbRowProps;
  onTrackSetting(trackId: number, setting: TrackSetting): Promise<void>;
  onColour(trackId: number, colour: TrackColour): void;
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

type StripProps = Omit<MixViewProps, "tracks" | "levels" | "masterLevel" | "master" | "reverb"> & { track: TrackView; heard: LevelView | undefined; carrying: Carrying };

const takesTheDrop = (carrying: Carrying, setOver: (over: boolean) => void) => (event: React.DragEvent) => {
  if (carrying.carried === null) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
  setOver(true);
};

type TrackFaderProps = Pick<StripProps, "track" | "heard" | "restVolume" | "playheadTick" | "onTrackSetting">;

function TrackFader({ track, heard, restVolume, playheadTick, onTrackSetting }: TrackFaderProps) {
  const volume = followed(track.volume, track.volumeCurve, playheadTick);
  return (
    <UprightFader
      name={`${track.name}: volume`}
      title={(readout) => `${track.name}\u2019s volume: ${readout}. All the way up is as written. Option-click to put it back there.`}
      setBy={setByCurve(volume, track, "volume")}
      volume={volume.value}
      restVolume={restVolume}
      meter={<LevelMeter name={track.name} heard={heard} upright />}
      onVolume={(volume) => onTrackSetting(track.id, { type: "volume", volume })}
    />
  );
}

function ReverbStrip(reverb: ReverbRowProps) {
  return (
    <div className="mix-strip is-bus" role="group" aria-label="Reverb strip">
      <StripLayout heading="Reverb" effects={<ReverbSliders {...reverb} />} name={<span className="mix-strip-name">Reverb</span>} />
    </div>
  );
}

function MasterStrip({ volume, setBy, heard, onVolume, onDragStart, onDragEnd }: MasterShownProps) {
  return (
    <div className="mix-strip is-bus is-master" role="group" aria-label="Master strip">
      <StripLayout
        heading=""
        fader={
          <UprightFader
            name="Master: volume"
            title={masterTitle}
            setBy={setBy}
            volume={volume}
            restVolume={MASTER_AT_REST}
            meter={<MasterMeter heard={heard} upright />}
            onVolume={onVolume}
            onDragStart={onDragStart}
            onDragEnd={onDragEnd}
          />
        }
        name={<span className="mix-strip-name">Master</span>}
      />
    </div>
  );
}

function ChannelStrip({ track, heard, restVolume, playheadTick, plugins, effectActions, sliders, onTrackSetting, onColour, onWrite, carrying }: StripProps) {
  const [over, setOver] = useState(false);
  const menu = useMenuOpener(false, ".mix-strip-name");
  return (
    <div
      className={over ? "mix-strip is-drop-target" : "mix-strip"}
      role="group"
      aria-label={`${track.name} strip`}
      style={trackColourStyle(track.colour)}
      onContextMenu={menu.openAtPointer}
      onKeyDown={menu.openFromKeys}
      onDragOver={takesTheDrop(carrying, setOver)}
      onDragLeave={() => setOver(false)}
      onDrop={(event) => {
        event.preventDefault();
        setOver(false);
        carrying.onDrop(track);
      }}
    >
      <StripLayout
        heading="Effects"
        effects={<EffectSlots chain={trackChainOf(track, plugins)} plugins={plugins} actions={chainActionsOf(track, effectActions)} onCarry={(place) => carrying.onCarry({ from: track, place })} />}
        sends={<SendSlider track={track} playheadTick={playheadTick} sliders={sliders} />}
        pan={<PanControl track={track} playheadTick={playheadTick} sliders={sliders} />}
        fader={<TrackFader track={track} heard={heard} restVolume={restVolume} playheadTick={playheadTick} onTrackSetting={onTrackSetting} />}
        switches={<MuteAndSolo track={track} onTrackSetting={onTrackSetting} />}
        name={
          <button
            type="button"
            className="quiet mix-strip-name"
            title={`Show ${track.name} in the piano roll, in Write (⌘1).`}
            aria-keyshortcuts={MENU_KEYS}
            onClick={clickGivingKeysBack(() => onWrite(track.id))}
          >
            {track.name}
          </button>
        }
      />
      {menu.at && <TrackColourMenu track={track} at={menu.at} onColour={(colour) => onColour(track.id, colour)} onClose={menu.close} />}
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

export function MixView({ tracks, levels, masterLevel, master, reverb, ...strip }: MixViewProps) {
  const carrying = useCarrying(strip.effectActions.onMoveEffect);
  return (
    <section className="mixer" aria-label="Mixer" onDragEnd={() => carrying.onCarry(null)}>
      {tracks.map((track) => (
        <ChannelStrip key={track.id} track={track} heard={levels.find((level) => level.track === track.id)} carrying={carrying} {...strip} />
      ))}
      <ReverbStrip {...reverb} />
      <MasterStrip {...master} heard={masterLevel} />
    </section>
  );
}
