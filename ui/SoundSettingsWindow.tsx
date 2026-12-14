import { useEffect, useRef, useState, type MouseEvent as ReactMouseEvent } from "react";

import type { SoundSettings, SoundView, TrackId, TrackView } from "./bridge";
import { choiceGivingKeysBack, clickGivingKeysBack } from "./givingKeysBack";
import { MOST_GLIDE_MS } from "./model/toolRequests";
import { NumberField } from "./NumberField";
import { Slider } from "./Slider";
import {
  allAtDefault,
  CONTROL_GROUPS,
  controlsOf,
  defaultOf,
  isAtDefault,
  moved,
  positionOf,
  putBack,
  readoutAt,
  WAVE_KINDS,
  wavePicked,
  type SettingControl,
  type WaveKind,
} from "./soundSettings";
import type { SoundSettingsSends } from "./soundSettingsSends";
import { placedWithin, type Place } from "./windowPlace";

export interface SoundSettingsWindowProps {
  track: TrackView;
  settings: SoundSettings;
  sound: SoundView;
  defaults: SoundSettings;
  sends: SoundSettingsSends;
  onGlide(trackId: TrackId, ms: number): void;
  onClose(): void;
}

const FIRST_PLACE: Place = { left: 120, top: 90 };

export function SoundSettingsWindow({ track, settings, sound, defaults, sends, onGlide, onClose }: SoundSettingsWindowProps) {
  const [place, setPlace] = useState(FIRST_PLACE);
  const own = useRef<HTMLElement>(null);
  const stopMoving = useRef<(() => void) | null>(null);
  useEffect(() => () => stopMoving.current?.(), []);
  useEffect(() => own.current?.focus(), []);

  const startMoving = (event: ReactMouseEvent) => {
    if (event.button !== 0 || (event.target as HTMLElement).closest("button")) return;
    event.preventDefault();
    const from = { x: event.clientX, y: event.clientY, place };
    const size = own.current?.getBoundingClientRect() ?? { width: 0, height: 0 };
    const onMove = (move: MouseEvent) =>
      setPlace(
        placedWithin(
          { left: from.place.left + move.clientX - from.x, top: from.place.top + move.clientY - from.y },
          size,
          { width: window.innerWidth, height: window.innerHeight },
        ),
      );
    const stop = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", stop);
      stopMoving.current = null;
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", stop);
    stopMoving.current = stop;
  };

  const put = (to: SoundSettings | null) => sends.onPut(track.id, to);
  const controls = controlsOf(settings);

  return (
    <section
      ref={own}
      className="sound-window"
      role="dialog"
      aria-modal="false"
      aria-label={`${track.name}: sound settings`}
      tabIndex={-1}
      style={{ left: place.left, top: place.top }}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.stopPropagation();
        onClose();
      }}
    >
      <header className="sound-window-bar" onMouseDown={startMoving}>
        <h2 className="sound-window-title">
          {track.name}: {sound.name}
        </h2>
        <button type="button" className="sound-window-close" aria-label="Close the sound settings" title="Close" onClick={clickGivingKeysBack(onClose)}>
          ×
        </button>
      </header>
      <div className="sound-window-body">
        {CONTROL_GROUPS.map((group) => (
          <fieldset key={group} className="sound-window-group">
            <legend>{group}</legend>
            {group === "Wave" && <WavePicker track={track} settings={settings} defaults={defaults} onPick={(kind) => put(wavePicked(settings, defaults, kind))} />}
            {controls
              .filter((control) => control.group === group)
              .map((control) => (
                <SettingRow key={control.id} track={track} control={control} settings={settings} defaults={defaults} sends={sends} />
              ))}
          </fieldset>
        ))}
        {sound.oneNoteAtATime && <GlideGroup track={track} onGlide={onGlide} />}
      </div>
      <footer className="sound-window-foot">
        <button
          type="button"
          disabled={allAtDefault(settings, defaults)}
          title={`Put every one of ${track.name}’s settings back to the ${sound.name} sound’s own`}
          onClick={clickGivingKeysBack(() => void put(null))}
        >
          Back to default
        </button>
      </footer>
    </section>
  );
}

interface WavePickerProps {
  track: TrackView;
  settings: SoundSettings;
  defaults: SoundSettings;
  onPick(kind: WaveKind): void;
}

function WavePicker({ track, settings, defaults, onPick }: WavePickerProps) {
  return (
    <div className="sound-window-row">
      <label className="slider-label" htmlFor={`sound-wave-${track.id}`}>
        Wave
      </label>
      <select
        id={`sound-wave-${track.id}`}
        aria-label={`${track.name}: wave`}
        title="The wave the sound is made from"
        value={settings.wave.type}
        onChange={choiceGivingKeysBack((kind) => onPick(kind as WaveKind))}
      >
        {WAVE_KINDS.map((wave) => (
          <option key={wave.kind} value={wave.kind}>
            {wave.name}
          </option>
        ))}
      </select>
      <DefaultButton label="Wave" atDefault={settings.wave.type === defaults.wave.type} onClick={() => onPick(defaults.wave.type)} />
    </div>
  );
}

interface SettingRowProps {
  track: TrackView;
  control: SettingControl;
  settings: SoundSettings;
  defaults: SoundSettings;
  sends: SoundSettingsSends;
}

function SettingRow({ track, control, settings, defaults, sends }: SettingRowProps) {
  const value = control.read(settings) ?? control.low;
  const byDefault = defaultOf(control, settings, defaults);
  const valueOf = (position: number) => moved(control, settings, defaults, position);
  return (
    <div className="sound-window-row">
      <Slider
        name={`${track.name}: ${control.label}`}
        label={control.label}
        min={0}
        max={control.steps}
        rest={positionOf(control, byDefault)}
        value={positionOf(control, value)}
        readout={(position) => readoutAt(control, settings, defaults, position)}
        title={(readout) => `${control.about}: ${readout}. Option-click to put it back to ${control.readout(byDefault)}.`}
        onChange={(position) => sends.onMove(track.id, valueOf(position))}
        onDragStart={sends.onDragStart}
        onDragEnd={sends.onDragEnd}
      />
      <DefaultButton
        label={control.label}
        atDefault={isAtDefault(control, settings, defaults)}
        onClick={() => void sends.onPut(track.id, putBack(control, settings, defaults))}
      />
    </div>
  );
}

function DefaultButton({ label, atDefault, onClick }: { label: string; atDefault: boolean; onClick(): void }) {
  return (
    <button
      type="button"
      className="sound-window-default"
      aria-label={`${label}: back to default`}
      title={atDefault ? `${label} is at the sound’s default` : `Put ${label.toLowerCase()} back to the sound’s default`}
      disabled={atDefault}
      onClick={clickGivingKeysBack(onClick)}
    >
      Default
    </button>
  );
}

const WHOLE_MS = /^\d+$/;
const GLIDE_STEP_MS = 10;

function GlideGroup({ track, onGlide }: Pick<SoundSettingsWindowProps, "track" | "onGlide">) {
  return (
    <fieldset className="sound-window-group">
      <legend>Notes</legend>
      <div className="sound-window-row">
        <NumberField
          label={`${track.name}: glide`}
          caption="Glide"
          value={track.glideMs}
          revision={track}
          min={0}
          max={MOST_GLIDE_MS}
          pattern={WHOLE_MS}
          range={`How long ${track.name} slides into a note that overlaps the one before: a whole number from 0 to ${MOST_GLIDE_MS} ms, 0 for no slide`}
          size={4}
          unit="ms"
          step={GLIDE_STEP_MS}
          onChange={(ms) => onGlide(track.id, ms)}
        />
      </div>
    </fieldset>
  );
}
