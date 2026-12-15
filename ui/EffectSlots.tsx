import type { PluginsView, TrackView } from "./bridge";
import { effectLinesOf, type EffectOnATrack } from "./effectsMenu";
import { clickGivingKeysBack } from "./givingKeysBack";
import { EffectsMenu, carriedFrom, effectNamed, missingTitle, openTitle, removeTitle, switchTitle, type EffectActions } from "./TrackEffects";

interface EffectSlotsProps {
  track: TrackView;
  plugins: PluginsView;
  effectActions: EffectActions;
  onCarry(place: number): void;
}

interface EffectSlotProps extends Omit<EffectSlotsProps, "plugins"> {
  effect: EffectOnATrack;
}

function EffectSlot({ track, effect, effectActions, onCarry }: EffectSlotProps) {
  const named = effectNamed(effect);
  return (
    <li
      className={effect.on ? "effect-slot" : "effect-slot is-off"}
      draggable
      title={`Drag ${effect.label} onto another track\u2019s strip to move it there, last among its effects, with its settings.`}
      onDragStart={carriedFrom(onCarry, effect.place)}
    >
      <button
        type="button"
        className="effect-slot-switch"
        aria-pressed={effect.on}
        aria-label={`${track.name}: switch ${named}`}
        title={switchTitle(track, effect)}
        onClick={clickGivingKeysBack(() => effectActions.onSwitchEffect(track, effect.place, !effect.on))}
      />
      {effect.missing ? (
        <span className="effect-slot-name is-missing" role="status" aria-label={`${track.name}: ${named}, missing`} title={missingTitle(track, effect)}>
          <span className="effect-slot-missing">Missing</span> {effect.label}
        </span>
      ) : (
        <button
          type="button"
          className="quiet effect-slot-name"
          aria-label={`${track.name}: open ${named}`}
          title={openTitle(effect)}
          onClick={clickGivingKeysBack(() => effectActions.onOpenEffect(track.id, effect.place))}
        >
          {effect.label}
        </button>
      )}
      <button
        type="button"
        className="quiet effect-slot-remove"
        aria-label={`${track.name}: remove ${named}`}
        title={removeTitle(track, effect)}
        onClick={clickGivingKeysBack(() => effectActions.onRemoveEffect(track, effect.place))}
      >
        ×
      </button>
    </li>
  );
}

export function EffectSlots({ track, plugins, effectActions, onCarry }: EffectSlotsProps) {
  const effects = effectLinesOf(track, plugins);
  return (
    <>
      {effects.length > 0 && (
        <ul className="effect-slots" aria-label={`${track.name}: effects`}>
          {effects.map((effect) => (
            <EffectSlot key={effect.place} track={track} effect={effect} effectActions={effectActions} onCarry={onCarry} />
          ))}
        </ul>
      )}
      <EffectsMenu track={track} plugins={plugins} onEffect={effectActions.onEffect} prompt="+" />
    </>
  );
}
