import { afterEach, beforeEach } from "vitest";

export function useCanvasStandIn(
  onCall: (method: string, args: unknown[], canvas: HTMLCanvasElement) => void,
  onSet: (property: string, value: unknown, canvas: HTMLCanvasElement) => void = () => {},
) {
  let original: typeof HTMLCanvasElement.prototype.getContext;
  beforeEach(() => {
    original = HTMLCanvasElement.prototype.getContext;
    const contexts = new WeakMap<HTMLCanvasElement, object>();
    const contextOf = (canvas: HTMLCanvasElement) =>
      new Proxy(
        {},
        {
          get: (_target, name) => (...args: unknown[]) => onCall(String(name), args, canvas),
          set: (_target, name, value) => {
            onSet(String(name), value, canvas);
            return true;
          },
        },
      );
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement) {
      if (!contexts.has(this)) contexts.set(this, contextOf(this));
      return contexts.get(this);
    } as unknown as typeof original;
  });
  afterEach(() => {
    HTMLCanvasElement.prototype.getContext = original;
  });
}
