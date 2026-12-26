import type { KeyPress, KeyTarget } from "./appKeys";
import type { PluginKey } from "./bridge";

const KEY_CODE_WHILE_COMPOSING = 229;

export const isComposing = (event: React.KeyboardEvent) =>
  event.nativeEvent.isComposing || event.keyCode === KEY_CODE_WHILE_COMPOSING;

export const closingOnEscape = (close: () => void) => (event: React.KeyboardEvent) => {
  if (event.key !== "Escape") return;
  event.stopPropagation();
  close();
};

const NON_TEXT_INPUTS = ["button", "checkbox", "radio", "range", "submit", "reset"];

function isTextEntry(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  if (target instanceof HTMLTextAreaElement) return true;
  if (target instanceof HTMLInputElement) return !NON_TEXT_INPUTS.includes(target.type);
  return false;
}

function actsOnEnterItself(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest("button, select, a, input, summary") !== null;
}

function takesLettersOrArrows(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLSelectElement || (target instanceof HTMLElement && target.getAttribute("role") === "slider")
  );
}

export function keyTargetOf(target: EventTarget | null): KeyTarget {
  return {
    textEntry: isTextEntry(target),
    control: actsOnEnterItself(target),
    keyedControl: takesLettersOrArrows(target),
  };
}

export function keyPressOf(event: KeyboardEvent): KeyPress {
  const { key, code, metaKey, shiftKey, altKey, ctrlKey, repeat, target } = event;
  return { key, code, metaKey, shiftKey, altKey, ctrlKey, repeat, target: keyTargetOf(target) };
}

export function aMenuIsOpenOnPage(): boolean {
  return document.querySelector("[role=menu]") !== null;
}

export function textIsSelectedOnPage(): boolean {
  const selected = window.getSelection();
  return selected !== null && !selected.isCollapsed;
}

export function keyPressFromAPlugin({ typing, ...pressed }: PluginKey): KeyPress {
  return { ...pressed, target: { textEntry: typing, control: false, keyedControl: false } };
}
