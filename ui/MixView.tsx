import { followed } from "./automation";
import type { BusView, LevelView, MasterSideView, PluginsView, Tick, TrackSetting, TrackView } from "./bridge";
import { EffectSlots } from "./EffectSlots";
import { LevelMeter, MasterMeter } from "./LevelMeter";
import { MASTER_AT_REST, masterTitle, type MasterRowProps, type MasterShownProps } from "./MasterRow";
import { ReverbSliders, type ReverbRowProps } from "./ReverbRow";
import { StripLayout } from "./StripLayout";
import { StripSends } from "./StripSends";
import type { SendActions } from "./sendActions";
import { MENU_KEYS, TrackColourMenu, useMenuOpener } from "./TrackMenu";
import { trackColourStyle, type TrackColour } from "./trackColours";
import { alongTheMasterTitle, chainActionsOf, ontoAnotherTrackTitle, type EffectActions, type MoveEffect, type StripEffects } from "./TrackEffects";
import { trackChainOf, trackStrip } from "./effectsMenu";
import { useCarrying, useDropTarget, type Carrying } from "./mixCarrying";
import { UprightFader } from "./UprightFader";
import { clickGivingKeysBack } from "./givingKeysBack";
import { MuteAndSolo, PanControl, ReverbSendSlider, setByCurve } from "./trackMixControls";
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
  buses: readonly BusView[];
  sendActions: SendActions;
  master: MasterRowProps;
  masterEffects: StripEffects;
  onMoveEffect: MoveEffect;
  reverb: ReverbRowProps;
  onTrackSetting(trackId: number, setting: TrackSetting): Promise<void>;
  onColour(trackId: number, colour: TrackColour): void;
  onWrite(trackId: number): void;
}

type StripProps = Omit<MixViewProps, "tracks" | "levels" | "masterLevel" | "master" | "masterEffects" | "onMoveEffect" | "reverb"> & {
  track: TrackView;
  heard: LevelView | undefined;
  carrying: Carrying;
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

type MasterStripProps = MasterShownProps & { plugins: PluginsView; effects: StripEffects; carrying: Carrying };

function MasterStrip({ volume, setBy, heard, onVolume, onDragStart, onDragEnd, plugins, effects, carrying }: MasterStripProps) {
  const { over, ...dropTarget } = useDropTarget(carrying, "master", carrying.onDropOnMaster);
  return (
    <div className={over ? "mix-strip is-bus is-master is-drop-target" : "mix-strip is-bus is-master"} role="group" aria-label="Master strip" {...dropTarget}>
      <StripLayout
        heading="Effects"
        effects={
          <EffectSlots chain={effects.chain} plugins={plugins} actions={effects.actions} dragTitle={alongTheMasterTitle} onCarry={(place) => carrying.onCarry({ from: { strip: "master" }, place })} />
        }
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

function ChannelStrip({ track, heard, restVolume, playheadTick, plugins, effectActions, sliders, buses, sendActions, onTrackSetting, onColour, onWrite, carrying }: StripProps) {
  const { over, ...dropTarget } = useDropTarget(carrying, "track", () => carrying.onDropOnTrack(track));
  const menu = useMenuOpener(false, ".mix-strip-name");
  return (
    <div
      className={over ? "mix-strip is-drop-target" : "mix-strip"}
      role="group"
      aria-label={`${track.name} strip`}
      style={trackColourStyle(track.colour)}
      onContextMenu={menu.openAtPointer}
      onKeyDown={menu.openFromKeys}
      {...dropTarget}
    >
      <StripLayout
        heading="Effects"
        effects={<EffectSlots chain={trackChainOf(track, plugins)} plugins={plugins} actions={chainActionsOf(trackStrip(track), effectActions)} dragTitle={ontoAnotherTrackTitle} onCarry={(place) => carrying.onCarry({ from: { strip: "track", track }, place })} />}
        sends={
          <>
            <ReverbSendSlider track={track} playheadTick={playheadTick} sliders={sliders} />
            <StripSends name={track.name} of={trackStrip(track)} sends={track.sends} mayAddTo={track.busesItMaySendTo} buses={buses} playheadTick={playheadTick} actions={sendActions} />
          </>
        }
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

export function MixView({ tracks, levels, masterLevel, master, masterEffects, onMoveEffect, reverb, ...strip }: MixViewProps) {
  const carrying = useCarrying(onMoveEffect, masterEffects.chain.effects.length);
  return (
    <section className="mixer" aria-label="Mixer" onDragEnd={() => carrying.onCarry(null)}>
      {tracks.map((track) => (
        <ChannelStrip key={track.id} track={track} heard={levels.find((level) => level.track === track.id)} carrying={carrying} {...strip} />
      ))}
      <ReverbStrip {...reverb} />
      <MasterStrip {...master} heard={masterLevel} plugins={strip.plugins} effects={masterEffects} carrying={carrying} />
    </section>
  );
}
