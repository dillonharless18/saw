import type { PluginsView } from "./bridge";
import type { EffectChain, PlacedEffect } from "./effectsMenu";
import { clickGivingKeysBack } from "./givingKeysBack";
import { EffectsMenu, carriedFrom, effectNamed, missingTitle, openTitle, removeTitle, switchTitle, type ChainActions } from "./TrackEffects";

interface EffectSlotsProps {
  chain: EffectChain;
  plugins: PluginsView;
  actions: ChainActions;
  onCarry(place: number): void;
}

interface EffectSlotProps extends Omit<EffectSlotsProps, "plugins" | "chain"> {
  name: string;
  effect: PlacedEffect;
}

function EffectSlot({ name, effect, actions, onCarry }: EffectSlotProps) {
  const named = effectNamed(effect);
  return (
    <li
      className={effect.on ? "effect-slot" : "effect-slot is-off"}
      draggable
      title={`Drag ${effect.label} onto another track’s strip to move it there, last among its effects, with its settings.`}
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

export function EffectSlots({ chain, plugins, actions, onCarry }: EffectSlotsProps) {
  return (
    <>
      {chain.effects.length > 0 && (
        <ul className="effect-slots" aria-label={`${chain.name}: effects`}>
          {chain.effects.map((effect) => (
            <EffectSlot key={effect.place} name={chain.name} effect={effect} actions={actions} onCarry={onCarry} />
          ))}
        </ul>
      )}
      <EffectsMenu name={chain.name} plugins={plugins} onEffect={actions.onEffect} prompt="+" />
    </>
  );
}
