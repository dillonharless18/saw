import type { LevelView, Tick, TrackSetting, TrackView } from "./bridge";
import { curveSetsIt, followed, type Followed } from "./automation";
import { Fader } from "./Fader";
import { Knob } from "./Knob";
import { Slider } from "./Slider";
import { LevelMeter } from "./LevelMeter";
import { HARD_SIDE, PAN_CENTRE, panInWords } from "./pan";
import { MOST_SENT, NOTHING_SENT } from "./reverbSend";
import type { TrackSliders } from "./trackSliders";
import { clickGivingKeysBack } from "./givingKeysBack";
import { withOverruledNote } from "./notesBehindWords";

const isSpaceTap = (event: React.KeyboardEvent) => event.key === " " && !event.repeat;

export interface SwitchProps {
  label: string;
  fullName?: string;
  on: boolean;
  title: string;
  overruled?: boolean;
  impliedBy?: string;
  onFlip(): void;
}

const switchClass = (overruled: boolean, implied: boolean) => ["quiet", "track-switch", overruled && "is-overruled", implied && "is-implied"].filter(Boolean).join(" ");

export const flipsOnASpaceTap = (onFlip: () => void) => (event: React.KeyboardEvent) => {
  if (!isSpaceTap(event)) return;
  event.preventDefault();
  event.stopPropagation();
  onFlip();
};

export function Switch({ label, fullName, on, title, overruled = false, impliedBy, onFlip }: SwitchProps) {
  const implied = !on && impliedBy !== undefined;
  return (
    <button
      type="button"
      className={switchClass(overruled, implied)}
      aria-pressed={on}
      aria-label={fullName}
      title={withOverruledNote(implied ? `${impliedBy} ${title}` : title, overruled)}
      onClick={clickGivingKeysBack(onFlip)}
      onKeyDown={flipsOnASpaceTap(onFlip)}
    >
      {label}
    </button>
  );
}

const muteTitle = ({ name, muted }: TrackView) => (muted ? `${name} is muted. Click to hear it again.` : `Mute ${name}.`);

const soloTitle = ({ name, soloed }: TrackView) =>
  soloed
    ? `${name} is soloed: tracks that are not soloed are silent. Click to end it.`
    : `Solo ${name}: hear it without the tracks that are not soloed.`;

export function MuteAndSolo({ track, onTrackSetting }: Pick<TrackMixProps, "track" | "onTrackSetting">) {
  return (
    <>
      <Switch
        label="M"
        fullName={`${track.name}: mute`}
        on={track.muted}
        title={muteTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "muted", on: !track.muted })}
      />
      <Switch
        label="S"
        fullName={`${track.name}: solo`}
        on={track.soloed}
        title={soloTitle(track)}
        onFlip={() => onTrackSetting(track.id, { type: "soloed", on: !track.soloed })}
      />
    </>
  );
}

export const setByCurve = ({ byCurve }: Followed, track: TrackView, setting: string) =>
  byCurve ? curveSetsIt(`${track.name}\u2019s ${setting}`) : undefined;

export interface MixControlProps {
  track: TrackView;
  playheadTick: Tick;
  sliders: TrackSliders;
}

export function PanControl({ track, playheadTick, sliders }: MixControlProps) {
  const pan = followed(track.pan, track.panCurve, playheadTick);
  return (
    <div className="track-pan">
      <Knob
        name={`${track.name}: pan`}
        label="Pan"
        arc="fromCentre"
        min={-HARD_SIDE}
        max={HARD_SIDE}
        rest={PAN_CENTRE}
        value={pan.value}
        setBy={setByCurve(pan, track, "pan")}
        readout={panInWords}
        title={(readout) => `${track.name}\u2019s pan: ${readout}. Drag up or down, or Option-click to centre it.`}
        onChange={(pan) => sliders.onPan(track.id, pan)}
        onDragStart={sliders.onDragStart}
        onDragEnd={sliders.onDragEnd}
      />
    </div>
  );
}

type DragWay = "up or down" | "left or right";

const sendTitle = (track: TrackView, way: DragWay) => (readout: string) =>
  `${track.name}\u2019s reverb send: ${readout}. Drag ${way}, or Option-click to send nothing.`;

export function ReverbSendSlider({ track, playheadTick, sliders }: MixControlProps) {
  const send = followed(track.reverbSend, track.reverbSendCurve, playheadTick);
  return (
    <Slider
      name={`${track.name}: reverb send`}
      label="Reverb"
      min={NOTHING_SENT}
      max={MOST_SENT}
      rest={NOTHING_SENT}
      value={send.value}
      setBy={setByCurve(send, track, "reverb send")}
      readout={String}
      title={sendTitle(track, "left or right")}
      onChange={(send) => sliders.onReverbSend(track.id, send)}
      onDragStart={sliders.onDragStart}
      onDragEnd={sliders.onDragEnd}
    />
  );
}

export function ReverbSendControl({ track, playheadTick, sliders }: MixControlProps) {
  const send = followed(track.reverbSend, track.reverbSendCurve, playheadTick);
  return (
    <div className="track-send">
      <Knob
        name={`${track.name}: reverb send`}
        label="Send"
        arc="fromStart"
        min={NOTHING_SENT}
        max={MOST_SENT}
        rest={NOTHING_SENT}
        value={send.value}
        setBy={setByCurve(send, track, "reverb send")}
        readout={String}
        title={sendTitle(track, "up or down")}
        onChange={(send) => sliders.onReverbSend(track.id, send)}
        onDragStart={sliders.onDragStart}
        onDragEnd={sliders.onDragEnd}
      />
    </div>
  );
}

export interface TrackMixProps {
  track: TrackView;
  heard: LevelView | undefined;
  restVolume: number;
  playheadTick: Tick;
  onTrackSetting(trackId: number, setting: TrackSetting): Promise<void>;
}

export function TrackMix({ track, heard, restVolume, playheadTick, onTrackSetting }: TrackMixProps) {
  const volume = followed(track.volume, track.volumeCurve, playheadTick);
  return (
    <div className="track-mix" role="group" aria-label={`${track.name}: mix`}>
      <div className="track-volume">
        <Fader
          name={`${track.name}: volume`}
          label="Vol"
          title={() => `${track.name}\u2019s volume: all the way up is as written. Option-click to put it back there.`}
          setBy={setByCurve(volume, track, "volume")}
          volume={volume.value}
          restVolume={restVolume}
          onVolume={(volume) => onTrackSetting(track.id, { type: "volume", volume })}
        />
        <LevelMeter name={track.name} heard={heard} />
      </div>
    </div>
  );
}
