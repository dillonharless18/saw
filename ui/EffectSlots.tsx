import type { PluginsView } from "./bridge";
import type { EffectChain, PlacedEffect } from "./effectsMenu";
import { clickGivingKeysBack } from "./givingKeysBack";
import { EffectsMenu, carriedFrom, effectNamed, missingTitle, openTitle, removeTitle, switchTitle, type ChainActions } from "./TrackEffects";

interface EffectSlotsProps {
  chain: EffectChain;
  plugins: PluginsView;
  actions: ChainActions;
  dragTitle(label: string): string;
  onCarry(place: number): void;
}

export const ONTO_ANOTHER_TRACK = (label: string) => `Drag ${label} onto another track\u2019s strip to move it there, last among its effects, with its settings.`;

export const ALONG_THE_MASTER = (label: string) => `Drag ${label} onto the Master strip to move it last among its effects.`;

interface EffectSlotProps extends Omit<EffectSlotsProps, "plugins" | "chain"> {
  name: string;
  effect: PlacedEffect;
}

function EffectSlot({ name, effect, actions, dragTitle, onCarry }: EffectSlotProps) {
  const named = effectNamed(effect);
  return (
    <li
      className={effect.on ? "effect-slot" : "effect-slot is-off"}
      draggable
      title={dragTitle(effect.label)}
      onDragStart={carriedFrom(onCarry, effect.place)}
    >
      <button
        type="button"
        className="effect-slot-switch"
        aria-pressed={effect.on}
        aria-label={`${name}: switch ${named}`}
        title={switchTitle(name, effect)}
        onClick={clickGivingKeysBack(() => actions.onSwitch(effect.place, !effect.on))}
      />
      {effect.missing ? (
        <span className="effect-slot-name is-missing" role="status" aria-label={`${name}: ${named}, missing`} title={missingTitle(name, effect)}>
          <span className="effect-slot-missing">Missing</span> {effect.label}
        </span>
      ) : (
        <button
          type="button"
          className="quiet effect-slot-name"
          aria-label={`${name}: open ${named}`}
          title={openTitle(effect)}
          onClick={clickGivingKeysBack(() => actions.onOpen(effect.place))}
        >
          {effect.label}
        </button>
      )}
      <button
        type="button"
        className="quiet effect-slot-remove"
        aria-label={`${name}: remove ${named}`}
        title={removeTitle(name, effect)}
        onClick={clickGivingKeysBack(() => actions.onRemove(effect.place))}
      >
        ×
      </button>
    </li>
  );
}

export function EffectSlots({ chain, plugins, actions, dragTitle, onCarry }: EffectSlotsProps) {
  return (
    <>
      {chain.effects.length > 0 && (
        <ul className="effect-slots" aria-label={`${chain.name}: effects`}>
          {chain.effects.map((effect) => (
            <EffectSlot key={effect.place} name={chain.name} effect={effect} actions={actions} dragTitle={dragTitle} onCarry={onCarry} />
          ))}
        </ul>
      )}
      <EffectsMenu name={chain.name} plugins={plugins} onEffect={actions.onEffect} prompt="+" />
    </>
  );
}
