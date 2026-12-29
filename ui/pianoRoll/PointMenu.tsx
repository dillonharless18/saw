import { useEffect, useRef, useState } from "react";

import type { TypedPoint } from "../automationLane";
import { MenuPanel } from "../MenuPanel";
import { useClosedByEscapeOrAPressOutside } from "../menuFocus";
import { useKeptOnScreen, type MenuAt } from "../useKeptOnScreen";

interface PointMenuProps {
  at: MenuAt;
  words: string;
  deleting: string;
  onDelete(): void;
  onSetValue(): void;
  onClose(): void;
}

export function PointMenu({ at, words, deleting, onDelete, onSetValue, onClose }: PointMenuProps) {
  return (
    <MenuPanel label={words} at={at} className="clip-menu" onClose={onClose}>
      <button type="button" role="menuitem" onClick={onDelete}>
        {deleting}
      </button>
      <button type="button" role="menuitem" onClick={onSetValue}>
        Set value…
      </button>
    </MenuPanel>
  );
}

interface SetPointValueProps {
  at: MenuAt;
  name: string;
  start: TypedPoint;
  refusal: string | null;
  onSet(typed: TypedPoint): void;
  onClose(): void;
}

export function SetPointValue({ at, name, start, refusal, onSet, onClose }: SetPointValueProps) {
  const form = useRef<HTMLFormElement>(null);
  const [typed, setTyped] = useState(start);
  const place = useKeptOnScreen(form, at);
  useClosedByEscapeOrAPressOutside(form, onClose);
  useEffect(() => {
    form.current?.querySelector("input")?.select();
  }, []);
  return (
    <form
      ref={form}
      role="dialog"
      aria-label={name}
      className="clip-menu point-value-form"
      style={{ position: "fixed", left: place.left, top: place.top, width: "max-content" }}
      onMouseDown={(event) => event.stopPropagation()}
      onSubmit={(event) => {
        event.preventDefault();
        onSet(typed);
      }}
    >
      <label>
        Value <input type="text" size={8} value={typed.value} onChange={(event) => setTyped({ ...typed, value: event.target.value })} />
      </label>
      <label>
        Position (bar.beat.tick) <input type="text" size={10} value={typed.position} onChange={(event) => setTyped({ ...typed, position: event.target.value })} />
      </label>
      {refusal && (
        <p role="alert" className="small" style={{ margin: 0 }}>
          {refusal}
        </p>
      )}
      <div className="point-value-buttons">
        <button type="submit">Set</button>
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </form>
  );
}
