import { followed } from "./automation";
import type { BusLevelView, BusView, LevelView, MasterSideView, PluginsView, Tick, TrackSetting, TrackView } from "./bridge";
import { MASTER_OUT, NEW_BUS_OUT, busGoneTo, outChoiceOf, outValueOf, type BusActions } from "./busActions";
import { BusStrip } from "./BusStrip";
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
import { useCarrying, useDropTarget, type Carrying, type MixStrip } from "./mixCarrying";
import { UprightFader } from "./UprightFader";
import { choiceGivingKeysBack, clickGivingKeysBack } from "./givingKeysBack";
import { howClicked, SELECT_HINT, type SelectHow } from "./trackSelection";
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
  busLevels: readonly BusLevelView[];
  busActions: BusActions;
  sendActions: SendActions;
  master: MasterRowProps;
  masterEffects: StripEffects;
  onMoveEffect: MoveEffect;
  reverb: ReverbRowProps;
  onTrackSetting(trackId: number, setting: TrackSetting): Promise<void>;
  onColour(trackId: number, colour: TrackColour): void;
  onWrite(trackId: number): void;
  selected: readonly number[];
  onPick(trackId: number, how: SelectHow): void;
}

type StripProps = Omit<MixViewProps, "tracks" | "levels" | "busLevels" | "masterLevel" | "master" | "masterEffects" | "onMoveEffect" | "reverb" | "selected"> & {
  track: TrackView;
  isSelected: boolean;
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

function outTitle(track: TrackView, goneTo: BusView | undefined) {
  const where = goneTo === undefined ? "Master" : goneTo.name;
  return `${track.name} goes to ${where}. Pick Master or a bus, or New Bus… to make a bus and send ${track.name} to it. ⌘Z takes it back.`;
}

function TrackOut({ track, buses, busActions }: Pick<StripProps, "track" | "buses" | "busActions">) {
  const goneTo = busGoneTo(track, buses);
  const choose = (value: string) => {
    const choice = outChoiceOf(value);
    if (choice.to === "newBus") return void busActions.onNew([track.id]);
    void busActions.onRoute(track.id, choice.to === "bus" ? choice.busId : null);
  };
  return (
    <select
      className={goneTo === undefined ? "mix-out" : "mix-out is-to-bus"}
      aria-label={`${track.name}: output`}
      title={outTitle(track, goneTo)}
      value={outValueOf(track)}
      onChange={choiceGivingKeysBack(choose)}
    >
      <option value={MASTER_OUT}>Master</option>
      {buses.map((bus) => (
        <option key={bus.id} value={bus.id}>
          {bus.name}
        </option>
      ))}
      <option value={NEW_BUS_OUT}>New Bus…</option>
    </select>
  );
}

function ReverbStrip(reverb: ReverbRowProps) {
  return (
    <div className="mix-strip is-bus" role="group" aria-label="Reverb strip">
      <StripLayout heading="Reverb" effects={<ReverbSliders {...reverb} />} name={<span className="mix-strip-name">Reverb</span>} />
    </div>
  );
}

const THE_MASTER: MixStrip = { strip: "master" };

type MasterStripProps = MasterShownProps & { plugins: PluginsView; effects: StripEffects; carrying: Carrying };

function MasterStrip({ volume, setBy, heard, onVolume, onDragStart, onDragEnd, plugins, effects, carrying }: MasterStripProps) {
  const { over, ...dropTarget } = useDropTarget(carrying, THE_MASTER);
  return (
    <div className={over ? "mix-strip is-bus is-master is-drop-target" : "mix-strip is-bus is-master"} role="group" aria-label="Master strip" {...dropTarget}>
      <StripLayout
        heading="Effects"
        effects={
          <EffectSlots chain={effects.chain} plugins={plugins} actions={effects.actions} dragTitle={alongTheMasterTitle} onCarry={(place) => carrying.onCarry({ from: THE_MASTER, place })} />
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

const stripClass = (over: boolean, isSelected: boolean) => ["mix-strip", over && "is-drop-target", isSelected && "is-selected"].filter(Boolean).join(" ");

const stripNameTitle = (track: TrackView, isSelected: boolean) =>
  `${isSelected ? `${track.name} is selected. ` : ""}Show ${track.name} in the piano roll, in Write (\u23181). ${SELECT_HINT}`;

const stripNameClicked = (trackId: number, how: SelectHow, { onWrite, onPick }: Pick<StripProps, "onWrite" | "onPick">) =>
  how === "only" ? onWrite(trackId) : onPick(trackId, how);

function ChannelStrip({ track, isSelected, heard, restVolume, playheadTick, plugins, effectActions, sliders, buses, busActions, sendActions, onTrackSetting, onColour, onWrite, onPick, carrying }: StripProps) {
  const here: MixStrip = { strip: "track", track };
  const { over, ...dropTarget } = useDropTarget(carrying, here);
  const menu = useMenuOpener(false, ".mix-strip-name");
  return (
    <div
      className={stripClass(over, isSelected)}
      role="group"
      aria-label={`${track.name} strip`}
      style={trackColourStyle(track.colour)}
      onContextMenu={menu.openAtPointer}
      onKeyDown={menu.openFromKeys}
      {...dropTarget}
    >
      <StripLayout
        heading="Effects"
        effects={<EffectSlots chain={trackChainOf(track, plugins)} plugins={plugins} actions={chainActionsOf(trackStrip(track), effectActions)} dragTitle={ontoAnotherTrackTitle} onCarry={(place) => carrying.onCarry({ from: here, place })} />}
        sends={
          <>
            <ReverbSendSlider track={track} playheadTick={playheadTick} sliders={sliders} />
            <StripSends name={track.name} of={trackStrip(track)} sends={track.sends} mayAddTo={track.busesItMaySendTo} buses={buses} playheadTick={playheadTick} actions={sendActions} />
          </>
        }
        out={<TrackOut track={track} buses={buses} busActions={busActions} />}
        pan={<PanControl track={track} playheadTick={playheadTick} sliders={sliders} />}
        fader={<TrackFader track={track} heard={heard} restVolume={restVolume} playheadTick={playheadTick} onTrackSetting={onTrackSetting} />}
        switches={<MuteAndSolo track={track} onTrackSetting={onTrackSetting} />}
        name={
          <button
            type="button"
            className="quiet mix-strip-name"
            title={stripNameTitle(track, isSelected)}
            aria-keyshortcuts={MENU_KEYS}
            onClick={(event) => clickGivingKeysBack(() => stripNameClicked(track.id, howClicked(event), { onWrite, onPick }))(event)}
          >
            {track.name}
          </button>
        }
      />
      {menu.at && <TrackColourMenu track={track} at={menu.at} onColour={(colour) => onColour(track.id, colour)} onClose={menu.close} />}
    </div>
  );
}

type BusesProps = Pick<MixViewProps, "tracks" | "buses" | "busLevels" | "restVolume" | "playheadTick" | "plugins" | "effectActions" | "sendActions" | "busActions"> & { carrying: Carrying };

function Buses({ busLevels, busActions, ...strip }: BusesProps) {
  return (
    <div className="mix-buses" role="group" aria-label="Buses">
      {strip.buses.map((bus) => (
        <BusStrip key={bus.id} bus={bus} heard={busLevels.find((level) => level.bus === bus.id)} actions={busActions} {...strip} />
      ))}
      <div className="mix-buses-end">
        <span className="mix-group-label" aria-hidden="true">
          Buses
        </span>
        <button
          type="button"
          className="quiet mix-new-bus"
          title="Make an empty bus. Send tracks to it from their Out menus. ⌘Z takes it away."
          onClick={clickGivingKeysBack(() => void busActions.onNew([]))}
        >
          + Bus
        </button>
      </div>
    </div>
  );
}

export function MixView({ tracks, levels, busLevels, masterLevel, master, masterEffects, onMoveEffect, reverb, selected, ...strip }: MixViewProps) {
  const carrying = useCarrying(onMoveEffect, masterEffects.chain.effects.length);
  return (
    <section className="mixer" aria-label="Mixer" onDragEnd={() => carrying.onCarry(null)}>
      {tracks.map((track) => (
        <ChannelStrip key={track.id} track={track} isSelected={selected.includes(track.id)} heard={levels.find((level) => level.track === track.id)} carrying={carrying} {...strip} />
      ))}
      <Buses tracks={tracks} busLevels={busLevels} carrying={carrying} {...strip} />
      <ReverbStrip {...reverb} />
      <MasterStrip {...master} heard={masterLevel} plugins={strip.plugins} effects={masterEffects} carrying={carrying} />
    </section>
  );
}
