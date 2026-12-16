import type { EffectStrip, PluginsView } from "./bridge";
import { NO_EFFECT_PICKED, effectChoiceOf, effectGroups, effectsLine, type EffectChain, type EffectChoice, type PlacedEffect } from "./effectsMenu";
import { choiceGivingKeysBack, clickGivingKeysBack } from "./givingKeysBack";
import { RESCAN_PLUGINS, type PluginState } from "./soundMenu";

export interface EffectActions {
  onEffect(of: EffectStrip, choice: EffectChoice): void;
  onOpen(of: EffectStrip, place: number): void;
  onRemove(of: EffectStrip, place: number): void;
  onSwitch(of: EffectStrip, place: number, on: boolean): void;
  onRestart(of: EffectStrip): void;
}

export interface ChainActions {
  onEffect(choice: EffectChoice): void;
  onOpen(place: number): void;
  onRemove(place: number): void;
  onSwitch(place: number, on: boolean): void;
  onRestart(): void;
}

export interface StripEffects {
  chain: EffectChain;
  actions: ChainActions;
}

export type MoveEffect = (from: EffectStrip, place: number, onto: EffectStrip, effectsOnto: number) => void;

export const chainActionsOf = (of: EffectStrip, actions: EffectActions): ChainActions => ({
  onEffect: (choice) => actions.onEffect(of, choice),
  onOpen: (place) => actions.onOpen(of, place),
  onRemove: (place) => actions.onRemove(of, place),
  onSwitch: (place, on) => actions.onSwitch(of, place, on),
  onRestart: () => actions.onRestart(of),
});

interface EffectsListProps {
  chain: EffectChain;
  actions: ChainActions;
  onCarry?(place: number): void;
}

export function EffectsList({ chain, actions, onCarry }: EffectsListProps) {
  if (chain.effects.length === 0) return null;
  return (
    <ul className="track-effects" aria-label={`${chain.name}: effects`}>
      {chain.effects.map((effect) => (
        <EffectLine key={effect.place} name={chain.name} effect={effect} actions={actions} onCarry={onCarry} />
      ))}
    </ul>
  );
}

interface EffectsMenuProps {
  name: string;
  plugins: PluginsView;
  onEffect: ChainActions["onEffect"];
  prompt?: string;
}

export function EffectsMenu({ name, plugins, onEffect, prompt = "Effects…" }: EffectsMenuProps) {
  const line = effectsLine(plugins);
  return (
    <select
      className="track-effects-menu"
      aria-label={`${name}: add an effect`}
      title={`Add an effect to the end of ${name}'s effects. Its sound goes through them in order, before its fader.`}
      value={NO_EFFECT_PICKED}
      onChange={choiceGivingKeysBack((value) => onEffect(effectChoiceOf(value)))}
    >
      <option value={NO_EFFECT_PICKED} disabled>
        {prompt}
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

interface EffectLineProps extends Pick<EffectsListProps, "actions" | "onCarry"> {
  name: string;
  effect: PlacedEffect;
}

export const carriedFrom = (onCarry: (place: number) => void, place: number) => (event: React.DragEvent) => {
  event.dataTransfer?.setData("text/plain", String(place));
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
  onCarry(place);
};

export const effectNamed = (effect: PlacedEffect) => `effect ${effect.place + 1}, ${effect.label}`;

export const switchTitle = (name: string, effect: PlacedEffect) =>
  effect.on
    ? `${effect.label} is on. Click to switch it off: ${name} is then heard without it, and as late as with it.`
    : `${effect.label} is off: ${name} is heard without it, and as late as with it. Click to switch it on.`;

type NotRunning = Exclude<PluginState, "running">;

interface EffectShown {
  word: string;
  spoken: string;
  restarts: boolean;
  title(name: string, effect: PlacedEffect): string;
}

const EFFECT_SHOWN: Record<NotRunning, EffectShown> = {
  starting: {
    word: "Starting…",
    spoken: "starting",
    restarts: false,
    title: (name, effect) =>
      `SAW is waiting for ${effect.label} to start, and ${name} plays without it until it has. If it opened a window of its own, such as an update prompt, it may be waiting for your answer there.`,
  },
  late: {
    word: "Didn't start",
    spoken: "did not start",
    restarts: true,
    title: (name, effect) =>
      `${effect.label} took too long to start, so ${name} plays without it. An effect that shows a window of its own while it loads, such as an update prompt, waits for your answer there. Restart it, then answer that window. Its settings are kept.`,
  },
  missing: {
    word: "Missing",
    spoken: "missing",
    restarts: true,
    title: (name, effect) => `${effect.label} is not installed or could not load, so ${name} plays without it. Its settings are kept and come back once it starts.`,
  },
};

interface NotRunningEffectProps {
  name: string;
  effect: PlacedEffect;
  state: NotRunning;
  className: string;
  restart: { className: string; text: string };
  onRestart(): void;
  children(word: string): React.ReactNode;
}

export const RESTART_IN_A_LINE = { className: "quiet track-plugin", text: "Restart" };

export function NotRunningEffect({ name, effect, state, className, restart, onRestart, children }: NotRunningEffectProps) {
  const shown = EFFECT_SHOWN[state];
  const named = effectNamed(effect);
  return (
    <>
      <span className={className} role="status" aria-label={`${name}: ${named}, ${shown.spoken}`} title={shown.title(name, effect)}>
        {children(shown.word)}
      </span>
      {shown.restarts && (
        <button
          type="button"
          className={restart.className}
          aria-label={`${name}: restart ${named}`}
          title={`Start ${name}'s effects again, with their settings. The project is not changed.`}
          onClick={clickGivingKeysBack(onRestart)}
        >
          {restart.text}
        </button>
      )}
    </>
  );
}

export const openTitle = (effect: PlacedEffect) => `Open ${effect.label} in its own window. What you set there is saved with the project.`;

export const ontoAnotherTrackTitle = (label: string) => `Drag ${label} onto another track\u2019s strip to move it there, last among its effects, with its settings.`;

export const ontoAnotherBusTitle = (label: string) => `Drag ${label} onto another bus\u2019s strip to move it there, last among its effects, with its settings.`;

export const alongTheMasterTitle = (label: string) => `Drag ${label} onto the Master strip to move it last among its effects.`;

export const removeTitle = (name: string, effect: PlacedEffect) => `Take ${effect.label} off ${name}.`;

function EffectLine({ name, effect, actions, onCarry }: EffectLineProps) {
  const named = effectNamed(effect);
  return (
    <li
      className={effect.on ? "track-effect" : "track-effect is-off"}
      draggable={onCarry !== undefined}
      title={onCarry ? ontoAnotherTrackTitle(effect.label) : undefined}
      onDragStart={onCarry && carriedFrom(onCarry, effect.place)}
    >
      <button
        type="button"
        className="track-switch"
        aria-pressed={effect.on}
        aria-label={`${name}: switch ${named}`}
        title={switchTitle(name, effect)}
        onClick={clickGivingKeysBack(() => actions.onSwitch(effect.place, !effect.on))}
      >
        On
      </button>
      <span className="track-effect-name" title={effect.label}>
        {effect.label}
      </span>
      {effect.state !== "running" ? (
        <NotRunningEffect name={name} effect={effect} state={effect.state} className="track-plugin-missing" restart={RESTART_IN_A_LINE} onRestart={actions.onRestart}>
          {(word) => word}
        </NotRunningEffect>
      ) : (
        <button
          type="button"
          className="quiet track-plugin"
          aria-label={`${name}: open ${named}`}
          title={openTitle(effect)}
          onClick={clickGivingKeysBack(() => actions.onOpen(effect.place))}
        >
          Open
        </button>
      )}
      <button
        type="button"
        className="quiet track-plugin"
        aria-label={`${name}: remove ${named}`}
        title={removeTitle(name, effect)}
        onClick={clickGivingKeysBack(() => actions.onRemove(effect.place))}
      >
        Remove
      </button>
    </li>
  );
}
