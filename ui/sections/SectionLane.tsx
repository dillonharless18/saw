import { useEffect, useLayoutEffect, useRef, useState } from "react";

import type { SectionView, Tick } from "../bridge";
import { MenuPanel } from "../MenuPanel";
import { MENU_KEYS, menuAskedFromKeys } from "../menuKeys";
import { NameBox, renamedUnlessKept, type Typed } from "../NameBox";
import { xToTick, type TickRange, type TimeAxis } from "../pianoRoll/geometry";
import type { MenuAt } from "../useKeptOnScreen";
import {
  draggedRange,
  isLooped,
  nameShown,
  namesOffered,
  newSectionRange,
  NO_ROOM_AT_THE_END,
  rangeAtTheEnd,
  rangeChanged,
  sectionBars,
  sectionBlocks,
  sectionName,
  steppedRange,
  showsItsLoop,
  type Cycle,
  type Edge,
  type SectionBlock,
} from "./sectionPlaces";
import { colourCss, SECTION_COLOURS, sectionColourStyle } from "./sectionPaints";

export interface SectionActions {
  onSelect(id: number): void;
  onLoop(id: number): void;
  onAdd(name: string, range: TickRange): Promise<boolean>;
  onRename(id: number, name: string): Promise<boolean>;
  onSetRange(id: number, range: TickRange): void;
  onRemove(id: number): void;
  onShow(id: number): void;
}

export interface SectionLaneProps {
  sections: readonly SectionView[];
  axis: TimeAxis | null;
  meter: { ticksPerBar: number; ticksPerBeat: number };
  cycle: Cycle;
  selected: number | null;
  actions: SectionActions;
  gutter?: number;
  showsOnClick?: boolean;
  addLabel?: string;
}

const HOW_TO_CHANGE_IT = "Double-click or press Enter to rename it. Drag an end to change where it lies. Press C to loop it. Right-click or press Shift-F10 for more.";
const LOOP_IT = "Loop this section (C)";
const STOP_LOOPING = "Stop looping (C)";

interface Draft {
  id: number;
  range: TickRange;
}

interface Adding {
  range: TickRange;
  at: MenuAt;
  naming: boolean;
}

const PERCENT_WIDE = 100;
const inPercent = (axis: TimeAxis) => axis.width === PERCENT_WIDE;
const place = (axis: TimeAxis, left: number, width: number) => {
  const unit = inPercent(axis) ? "%" : "px";
  return { left: `${left}${unit}`, width: `${width}${unit}` };
};

function tickAt(event: { clientX: number }, lane: Element, axis: TimeAxis): Tick {
  const box = lane.getBoundingClientRect();
  return xToTick(((event.clientX - box.left) / box.width) * axis.width, axis);
}

const NARROW = 30;

const blockClass = (selected: boolean, dragged: boolean, pixelsWide: number) =>
  ["section-block", selected && "is-selected", dragged && "is-resizing", pixelsWide < NARROW && "is-narrow"].filter(Boolean).join(" ");

interface MenuOpen {
  id: number;
  at: MenuAt;
}

function SectionMenu({ open, looped, onLoop, onRename, onRemove, onClose }: { open: MenuOpen; looped: boolean; onLoop(): void; onRename(): void; onRemove(): void; onClose(): void }) {
  const choose = (then: () => void) => () => {
    onClose();
    then();
  };
  return (
    <MenuPanel label="Section" at={open.at} className="clip-menu section-menu" onClose={onClose}>
      <button type="button" role="menuitem" onClick={choose(onLoop)}>
        {looped ? STOP_LOOPING : LOOP_IT}
      </button>
      <button type="button" role="menuitem" onClick={choose(onRename)}>
        Rename…
      </button>
      <button type="button" role="menuitem" onClick={choose(onRemove)}>
        Remove name, keep music
      </button>
    </MenuPanel>
  );
}

function AddMenu({ adding, sections, ticksPerBar, onPick, onOtherName, onClose }: {
  adding: Adding;
  sections: readonly SectionView[];
  ticksPerBar: number;
  onPick(name: string): void;
  onOtherName(): void;
  onClose(): void;
}) {
  return (
    <MenuPanel label={`New section, ${sectionBars(adding.range, ticksPerBar)}`} at={adding.at} className="clip-menu section-menu" onClose={onClose}>
      <p className="section-menu-title">New section, {sectionBars(adding.range, ticksPerBar)}</p>
      {namesOffered(sections).map(({ name, kind }) => (
        <button key={name} type="button" role="menuitem" onClick={() => onPick(name)}>
          <span className="section-swatch" aria-hidden="true" style={{ background: colourCss(SECTION_COLOURS[kind]) }} />
          {name}
        </button>
      ))}
      <button type="button" role="menuitem" onClick={onOtherName}>
        Other name…
      </button>
    </MenuPanel>
  );
}

function useEdgeDrag(props: SectionLaneProps, lane: React.RefObject<HTMLUListElement | null>) {
  const [draft, setDraft] = useState<Draft | null>(null);
  const latest = useRef(props);
  latest.current = props;
  const stop = useRef<() => void>(() => {});
  useEffect(() => () => stop.current(), []);

  function start(section: SectionView, edge: Edge, event: React.MouseEvent) {
    if (event.button !== 0 || !lane.current) return;
    event.preventDefault();
    event.stopPropagation();
    stop.current();
    const element = lane.current;
    let range: TickRange = section;
    const rangeAt = (pointer: MouseEvent) => {
      const { axis, meter, sections, cycle } = latest.current;
      if (!axis) return range;
      const unit = pointer.altKey ? meter.ticksPerBeat : meter.ticksPerBar;
      return draggedRange(section, edge, tickAt(pointer, element, axis), unit, { sections, lengthTicks: cycle.lengthTicks });
    };
    const onMove = (pointer: MouseEvent) => {
      range = rangeAt(pointer);
      setDraft({ id: section.id, range });
    };
    const onUp = (pointer: MouseEvent) => {
      range = rangeAt(pointer);
      stop.current();
      if (rangeChanged(section, range)) latest.current.actions.onSetRange(section.id, range);
    };
    const onKey = (key: KeyboardEvent) => {
      if (key.key !== "Escape") return;
      key.stopPropagation();
      stop.current();
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("keydown", onKey, true);
    stop.current = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("keydown", onKey, true);
      setDraft(null);
      stop.current = () => {};
    };
  }

  return { draft, start };
}

const EDGE_KEYS: Readonly<Record<string, 1 | -1>> = { ArrowRight: 1, ArrowLeft: -1 };

export function SectionLane(props: SectionLaneProps) {
  const { sections, axis, meter, cycle, selected, actions, gutter = 0, showsOnClick = false, addLabel } = props;
  const lane = useRef<HTMLUListElement>(null);
  const buttons = useRef(new Map<number, HTMLButtonElement>());
  const [renaming, setRenaming] = useState<number | null>(null);
  const [menu, setMenu] = useState<MenuOpen | null>(null);
  const [adding, setAdding] = useState<Adding | null>(null);
  const [gap, setGap] = useState<TickRange | null>(null);
  const [focusOwed, setFocusOwed] = useState<number | null>(null);
  const edges = useEdgeDrag(props, lane);
  const laneWidth = useWidthOf(lane, axis?.width ?? 0);
  const shown = (id: number) => sections.find((section) => section.id === id);
  const drawn = sections.map((section) => (edges.draft?.id === section.id ? { ...section, ...edges.draft.range } : section));
  const blocks = axis ? sectionBlocks(drawn, axis, cycle.lengthTicks, meter.ticksPerBar) : [];
  const atTheEnd = rangeAtTheEnd(sections, cycle.lengthTicks, meter.ticksPerBar);
  const tabStop = blocks.some((block) => block.id === selected) ? selected : (blocks[0]?.id ?? null);
  if (menu && !shown(menu.id)) setMenu(null);

  useEffect(() => {
    if (focusOwed === null) return;
    buttons.current.get(focusOwed)?.focus();
    setFocusOwed(null);
  }, [focusOwed]);

  const focusBlock = (id: number) => {
    actions.onSelect(id);
    buttons.current.get(id)?.focus();
  };

  function onBlockKey(block: SectionBlock, event: React.KeyboardEvent<HTMLButtonElement>) {
    const section = shown(block.id);
    if (!section) return;
    const asked = menuAskedFromKeys(event, () => event.currentTarget);
    if (asked) return setMenu({ id: block.id, at: asked });
    const place = blocks.findIndex((each) => each.id === block.id);
    const way = EDGE_KEYS[event.key];
    const handled = (then: () => void) => {
      event.preventDefault();
      event.stopPropagation();
      then();
    };
    if (way !== undefined && event.shiftKey && !event.metaKey && !event.ctrlKey) {
      const edge: Edge = event.altKey ? "start" : "end";
      const range = steppedRange(section, edge, way, meter.ticksPerBar, { sections, lengthTicks: cycle.lengthTicks });
      return handled(() => {
        if (rangeChanged(section, range)) actions.onSetRange(section.id, range);
      });
    }
    if (way !== undefined && !event.shiftKey && !event.altKey && !event.metaKey && !event.ctrlKey) {
      const next = blocks[place + way];
      return handled(() => {
        if (next) focusBlock(next.id);
      });
    }
    if (event.key === "Home" || event.key === "End") {
      const next = event.key === "Home" ? blocks[0] : blocks.at(-1);
      return handled(() => {
        if (next) focusBlock(next.id);
      });
    }
    if (event.key === "Enter" && !event.shiftKey && !event.altKey && !event.metaKey) return handled(() => setRenaming(block.id));
  }

  function openAdding(range: TickRange | null, at: MenuAt) {
    if (range) setAdding({ range, at, naming: false });
  }

  function onLaneMove(event: React.MouseEvent<HTMLUListElement>) {
    if (!axis || event.target !== event.currentTarget) return setGap(null);
    setGap(newSectionRange(sections, cycle.lengthTicks, meter.ticksPerBar, tickAt(event, event.currentTarget, axis)));
  }

  const nameTyped = async (typed: Typed) => {
    if (typed === null || typed.trim() === "") {
      setAdding(null);
      return true;
    }
    return addNamed(typed);
  };

  const addNamed = async (name: string) => {
    if (!adding) return true;
    const range = adding.range;
    setAdding(null);
    return actions.onAdd(name, range);
  };

  const renamed = (block: SectionBlock) =>
    renamedUnlessKept(block.name, (name) => actions.onRename(block.id, name), () => {
      setRenaming(null);
      setFocusOwed(block.id);
    });

  const menuSection = menu && shown(menu.id);
  return (
    <div className="section-lane">
      <button
        type="button"
        className="section-add"
        aria-label={atTheEnd ? `Add a section, ${sectionBars(atTheEnd, meter.ticksPerBar)}` : "Add a section"}
        title={atTheEnd ? "Add a section after the last one. To fill a gap, point at it." : NO_ROOM_AT_THE_END}
        disabled={!atTheEnd}
        onClick={(event) => {
          const box = event.currentTarget.getBoundingClientRect();
          openAdding(atTheEnd, { x: box.left, y: box.bottom });
        }}
      >
        <span aria-hidden="true">+</span>
        {addLabel && <span className="section-add-label">{addLabel}</span>}
      </button>
      <ul
        ref={lane}
        className="section-blocks"
        aria-label="Sections"
        style={gutter > 0 ? { left: gutter } : undefined}
        title={blocks.length === 0 ? "Song sections: press + to add one." : undefined}
        onMouseMove={onLaneMove}
        onMouseLeave={() => setGap(null)}
        onClick={(event) => {
          if (event.target === event.currentTarget && axis) openAdding(newSectionRange(sections, cycle.lengthTicks, meter.ticksPerBar, tickAt(event, event.currentTarget, axis)), { x: event.clientX, y: event.clientY });
        }}
      >
        {blocks.map((block) => {
          const section = shown(block.id);
          if (!section) return null;
          const looped = isLooped(section, cycle);
          const isSelected = block.id === selected;
          const pixelsWide = axis ? block.width * (laneWidth / axis.width) : 0;
          const loopShown = showsItsLoop(pixelsWide, looped);
          return (
            <li
              key={block.id}
              className={blockClass(isSelected, edges.draft?.id === block.id, pixelsWide)}
              style={{ ...place(axis ?? { startTick: 0, endTick: 1, width: 1 }, block.left, block.width), ...sectionColourStyle(block.kind) }}
              onContextMenu={(event) => {
                event.preventDefault();
                actions.onSelect(block.id);
                setMenu({ id: block.id, at: { x: event.clientX, y: event.clientY } });
              }}
            >
              {renaming === block.id ? (
                <NameBox name={block.name} label="Section name" className="section-name-box" onDone={renamed(block)} />
              ) : (
                <button
                  ref={(element) => {
                    if (element) buttons.current.set(block.id, element);
                    else buttons.current.delete(block.id);
                  }}
                  type="button"
                  className="section-name"
                  tabIndex={block.id === tabStop ? 0 : -1}
                  aria-label={sectionName(block, looped)}
                  aria-current={isSelected || undefined}
                  aria-keyshortcuts={`C Enter Shift+ArrowLeft Shift+ArrowRight ${MENU_KEYS}`}
                  title={`${sectionName(block, looped)}. ${HOW_TO_CHANGE_IT}`}
                  onFocus={() => actions.onSelect(block.id)}
                  onClick={() => (showsOnClick ? actions.onShow(block.id) : actions.onSelect(block.id))}
                  onDoubleClick={() => setRenaming(block.id)}
                  onKeyDown={(event) => onBlockKey(block, event)}
                >
                  {nameShown(block, pixelsWide, loopShown)}
                </button>
              )}
              {loopShown && renaming !== block.id && (
                <button
                  type="button"
                  className={looped ? "section-loop is-on" : "section-loop"}
                  tabIndex={-1}
                  aria-hidden="true"
                  title={looped ? STOP_LOOPING : LOOP_IT}
                  onClick={() => actions.onLoop(block.id)}
                >
                  ⟲
                </button>
              )}
              {renaming !== block.id && (
                <>
                  <span className="section-edge is-start" title="Drag to change where it starts." onMouseDown={(event) => edges.start(section, "start", event)} />
                  <span className="section-edge is-end" title="Drag to change where it ends." onMouseDown={(event) => edges.start(section, "end", event)} />
                </>
              )}
            </li>
          );
        })}
        {gap && axis && !adding && <GapMark gap={gap} axis={axis} />}
        {adding?.naming && axis && (
          <DraftBlock range={adding.range} axis={axis} onDone={nameTyped} />
        )}
      </ul>
      {adding && !adding.naming && (
        <AddMenu
          adding={adding}
          sections={sections}
          ticksPerBar={meter.ticksPerBar}
          onPick={(name) => void addNamed(name)}
          onOtherName={() => setAdding({ ...adding, naming: true })}
          onClose={() => setAdding(null)}
        />
      )}
      {menu && menuSection && (
        <SectionMenu
          open={menu}
          looped={isLooped(menuSection, cycle)}
          onLoop={() => actions.onLoop(menu.id)}
          onRename={() => setRenaming(menu.id)}
          onRemove={() => actions.onRemove(menu.id)}
          onClose={() => {
            setMenu(null);
            setFocusOwed(menu.id);
          }}
        />
      )}
    </div>
  );
}

function useWidthOf(element: React.RefObject<HTMLElement | null>, guess: number): number {
  const [width, setWidth] = useState(guess);
  useLayoutEffect(() => {
    const measured = element.current;
    if (!measured || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => setWidth(measured.clientWidth || guess));
    observer.observe(measured);
    return () => observer.disconnect();
  }, [element, guess]);
  return width;
}

function GapMark({ gap, axis }: { gap: TickRange; axis: TimeAxis }) {
  const blocks = sectionBlocks([{ id: -1, name: "", kind: "other", ...gap }], axis, Number.MAX_SAFE_INTEGER, 1);
  const block = blocks[0];
  if (!block) return null;
  return (
    <li className="section-gap" aria-hidden="true" style={place(axis, block.left, block.width)}>
      +
    </li>
  );
}

function DraftBlock({ range, axis, onDone }: { range: TickRange; axis: TimeAxis; onDone(typed: Typed): Promise<boolean> }) {
  const block = sectionBlocks([{ id: -1, name: "", kind: "other", ...range }], axis, Number.MAX_SAFE_INTEGER, 1)[0];
  if (!block) return null;
  return (
    <li className="section-block is-drafting" style={{ ...place(axis, block.left, block.width), ...sectionColourStyle("other") }}>
      <NameBox name="" label="New section's name" className="section-name-box" onDone={onDone} />
    </li>
  );
}
