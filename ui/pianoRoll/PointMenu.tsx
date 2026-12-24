import { useEffect, useRef, useState } from "react";

import type { TypedPoint } from "../automationLane";
import { useClosedByEscapeOrAPressOutside, useFirstItemFocused } from "../menuFocus";

export interface MenuAt {
  x: number;
  y: number;
}

interface PointMenuProps {
  at: MenuAt;
  words: string;
  deleting: string;
  onDelete(): void;
  onSetValue(): void;
  onClose(): void;
}

export function PointMenu({ at, words, deleting, onDelete, onSetValue, onClose }: PointMenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  useClosedByEscapeOrAPressOutside(menu, onClose);
  useFirstItemFocused(menu, at);
  return (
    <div
      ref={menu}
      role="menu"
      aria-label={words}
      className="clip-menu"
      style={{ position: "fixed", left: at.x, top: at.y }}
      onMouseDown={(event) => event.stopPropagation()}
    >
      <button type="button" role="menuitem" onClick={onDelete}>
        {deleting}
      </button>
      <button type="button" role="menuitem" onClick={onSetValue}>
        Set value…
      </button>
    </div>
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
      style={{ position: "fixed", left: at.x, top: at.y }}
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
