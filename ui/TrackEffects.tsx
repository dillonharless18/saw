import type { PluginsView, TrackId, TrackView } from "./bridge";
import { NO_EFFECT_PICKED, effectChoiceOf, effectGroups, effectsLine, effectLinesOf, type EffectChoice, type EffectOnATrack } from "./effectsMenu";
import { choiceGivingKeysBack, clickGivingKeysBack } from "./givingKeysBack";
import { RESCAN_PLUGINS } from "./soundMenu";

export interface EffectActions {
  onEffect(track: TrackView, choice: EffectChoice): void;
  onOpenEffect(trackId: TrackId, place: number): void;
  onRemoveEffect(track: TrackView, place: number): void;
  onMoveEffect(from: TrackView, place: number, onto: TrackView): void;
  onSwitchEffect(track: TrackView, place: number, on: boolean): void;
}

interface EffectsListProps {
  track: TrackView;
  plugins: PluginsView;
  effectActions: EffectActions;
  onCarry?(place: number): void;
}

export function EffectsList({ track, plugins, effectActions, onCarry }: EffectsListProps) {
  const { onOpenEffect, onRemoveEffect, onSwitchEffect } = effectActions;
  const effects = effectLinesOf(track, plugins);
  if (effects.length === 0) return null;
  return (
    <ul className="track-effects" aria-label={`${track.name}: effects`}>
      {effects.map((effect) => (
        <EffectLine
          key={effect.place}
          track={track}
          effect={effect}
          onOpenEffect={onOpenEffect}
          onRemoveEffect={onRemoveEffect}
          onSwitchEffect={onSwitchEffect}
          onCarry={onCarry}
        />
      ))}
    </ul>
  );
}

export function EffectsMenu({ track, plugins, onEffect }: Pick<EffectsListProps, "track" | "plugins"> & Pick<EffectActions, "onEffect">) {
  const line = effectsLine(plugins);
  return (
    <select
      className="track-effects-menu"
      aria-label={`${track.name}: add an effect`}
      title={`Add an effect to the end of ${track.name}'s effects. Its sound goes through them in order, before its fader.`}
      value={NO_EFFECT_PICKED}
      onChange={choiceGivingKeysBack((value) => onEffect(track, effectChoiceOf(value)))}
    >
      <option value={NO_EFFECT_PICKED} disabled>
        Effects…
      </option>
      {effectGroups(plugins).map((group) => (
        <optgroup key={group.kind} label={group.kind}>
          {group.effects.map((effect) => (
            <option key={effect.id} value={effect.id}>
              {effect.label}
            </option>
          ))}
        </optgroup>
      ))}
      {line !== null && <option disabled>{line}</option>}
      <option value={RESCAN_PLUGINS}>Rescan plugins</option>
    </select>
  );
}

interface EffectLineProps extends Pick<EffectActions, "onOpenEffect" | "onRemoveEffect" | "onSwitchEffect">, Pick<EffectsListProps, "onCarry"> {
  track: TrackView;
  effect: EffectOnATrack;
}

const carriedFrom = (onCarry: (place: number) => void, place: number) => (event: React.DragEvent) => {
  event.dataTransfer?.setData("text/plain", String(place));
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
  onCarry(place);
};

const switchTitle = (track: TrackView, effect: EffectOnATrack) =>
  effect.on
    ? `${effect.label} is on. Click to switch it off: ${track.name} is then heard without it, and as late as with it.`
    : `${effect.label} is off: ${track.name} is heard without it, and as late as with it. Click to switch it on.`;

function EffectLine({ track, effect, onOpenEffect, onRemoveEffect, onSwitchEffect, onCarry }: EffectLineProps) {
  const named = `effect ${effect.place + 1}, ${effect.label}`;
  return (
    <li
      className={effect.on ? "track-effect" : "track-effect is-off"}
      draggable={onCarry !== undefined}
      title={onCarry ? `Drag ${effect.label} onto another track’s strip to move it there, last among its effects, with its settings.` : undefined}
      onDragStart={onCarry && carriedFrom(onCarry, effect.place)}
    >
      <button
        type="button"
        className="track-switch"
        aria-pressed={effect.on}
        aria-label={`${track.name}: switch ${named}`}
        title={switchTitle(track, effect)}
        onClick={clickGivingKeysBack(() => onSwitchEffect(track, effect.place, !effect.on))}
      >
        On
      </button>
      <span className="track-effect-name" title={effect.label}>
        {effect.label}
      </span>
      {effect.missing ? (
        <span
          className="track-plugin-missing"
          role="status"
          aria-label={`${track.name}: ${named}, missing`}
          title={`${effect.label} is not installed or could not load, so ${track.name} plays without it. Its settings are kept and come back once it loads.`}
        >
          Missing
        </span>
      ) : (
        <button
          type="button"
          className="quiet track-plugin"
          aria-label={`${track.name}: open ${named}`}
          title={`Open ${effect.label} in its own window. What you set there is saved with the project.`}
          onClick={clickGivingKeysBack(() => onOpenEffect(track.id, effect.place))}
        >
          Open
        </button>
      )}
      <button
        type="button"
        className="quiet track-plugin"
        aria-label={`${track.name}: remove ${named}`}
        title={`Take ${effect.label} off ${track.name}.`}
        onClick={clickGivingKeysBack(() => onRemoveEffect(track, effect.place))}
      >
        Remove
      </button>
    </li>
  );
}
