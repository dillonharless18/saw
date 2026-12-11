import type { PluginsView, TrackId, TrackView } from "./bridge";
import { NO_EFFECT_PICKED, effectChoiceOf, effectOptions, effectsLine, effectsOn, type EffectChoice, type EffectOnATrack } from "./effectsMenu";
import { choiceGivingKeysBack, clickGivingKeysBack } from "./givingKeysBack";
import { RESCAN_PLUGINS } from "./soundMenu";

export interface EffectActions {
  onEffect(track: TrackView, choice: EffectChoice): void;
  onOpenEffect(trackId: TrackId, place: number): void;
  onRemoveEffect(track: TrackView, place: number): void;
}

interface TrackEffectsProps {
  track: TrackView;
  plugins: PluginsView;
  effectActions: EffectActions;
}

export function TrackEffects({ track, plugins, effectActions }: TrackEffectsProps) {
  return (
    <>
      <div className="track-effects-row">
        <EffectsMenu track={track} plugins={plugins} onEffect={effectActions.onEffect} />
      </div>
      <EffectsList track={track} plugins={plugins} effectActions={effectActions} />
    </>
  );
}

export function EffectsList({ track, plugins, effectActions }: TrackEffectsProps) {
  const { onOpenEffect, onRemoveEffect } = effectActions;
  const effects = effectsOn(track, plugins);
  if (effects.length === 0) return null;
  return (
    <ul className="track-effects" aria-label={`${track.name}: effects`}>
      {effects.map((effect) => (
        <EffectLine key={effect.place} track={track} effect={effect} onOpenEffect={onOpenEffect} onRemoveEffect={onRemoveEffect} />
      ))}
    </ul>
  );
}

export function EffectsMenu({ track, plugins, onEffect }: Pick<TrackEffectsProps, "track" | "plugins"> & Pick<EffectActions, "onEffect">) {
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
      {effectOptions(plugins).map((effect) => (
        <option key={effect.id} value={effect.id}>
          {effect.label}
        </option>
      ))}
      {line !== null && <option disabled>{line}</option>}
      <option value={RESCAN_PLUGINS}>Rescan plugins</option>
    </select>
  );
}

interface EffectLineProps extends Pick<EffectActions, "onOpenEffect" | "onRemoveEffect"> {
  track: TrackView;
  effect: EffectOnATrack;
}

function EffectLine({ track, effect, onOpenEffect, onRemoveEffect }: EffectLineProps) {
  const named = `effect ${effect.place + 1}, ${effect.label}`;
  return (
    <li className="track-effect">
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
