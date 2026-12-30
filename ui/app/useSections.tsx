import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";

import type { EditCommand, ProjectView } from "../bridge";
import { wholeSongInPercent } from "../pianoRoll/clipBlocks";
import type { Shown } from "../pianoRoll/frameState";
import type { TickRange, TimeAxis } from "../pianoRoll/geometry";
import { SectionLane, type SectionActions } from "../sections/SectionLane";
import { loopCommand, loopRange } from "../sections/sectionPlaces";

export const SECTION_NOT_ADDED = "Could not add the section";
export const SECTION_NOT_RENAMED = "Could not rename the section";
export const SECTION_NOT_CHANGED = "Could not change the section";
export const SECTION_NOT_REMOVED = "Could not remove the section";
export const SECTION_NOT_LOOPED = "Could not loop the section";

interface SectionsWiring {
  whole: ProjectView | null;
  somethingElsePicked: boolean;
  letGoOfTheRest(): void;
  editOrSay(command: EditCommand, refused: string): Promise<boolean>;
  requestView(show: Shown): void;
}

const sectionIn = (whole: ProjectView | null, id: number) => whole?.sections.find((section) => section.id === id);

export function useSections({ whole, somethingElsePicked, letGoOfTheRest, editOrSay, requestView }: SectionsWiring) {
  const [picked, setPicked] = useState<number | null>(null);
  const [pointed, setPointed] = useState<number | null>(null);
  const selected = whole && sectionIn(whole, picked ?? Number.NaN) ? picked : null;

  useEffect(() => {
    if (somethingElsePicked) setPicked(null);
  }, [somethingElsePicked]);

  const select = useCallback(
    (id: number) => {
      setPicked(id);
      letGoOfTheRest();
    },
    [letGoOfTheRest],
  );

  const loop = useCallback(
    (id: number) => {
      const section = sectionIn(whole, id);
      const command = whole && section && loopCommand(section, whole);
      if (command) void editOrSay(command, SECTION_NOT_LOOPED);
    },
    [whole, editOrSay],
  );

  const actions: SectionActions = useMemo(
    () => ({
      onSelect: select,
      onLoop: loop,
      onAdd: (name: string, range: TickRange) => editOrSay({ type: "addSection", name, ...range }, SECTION_NOT_ADDED),
      onRename: (id: number, name: string) => editOrSay({ type: "renameSection", sectionId: id, name }, SECTION_NOT_RENAMED),
      onSetRange: (id: number, range: TickRange) => void editOrSay({ type: "setSectionRange", sectionId: id, ...range }, SECTION_NOT_CHANGED),
      onRemove: (id: number) => void editOrSay({ type: "removeSection", sectionId: id }, SECTION_NOT_REMOVED),
      onShow: (id: number) => {
        const section = sectionIn(whole, id);
        select(id);
        const range = whole && section && loopRange(section, whole.lengthTicks);
        if (range) requestView(range);
      },
      onPoint: setPointed,
    }),
    [select, loop, editOrSay, whole, requestView],
  );

  const loopSelected = useCallback(() => {
    if (selected !== null) loop(selected);
  }, [selected, loop]);

  const letGo = useCallback(() => setPicked(null), []);

  const lane = (axis: TimeAxis | null, gutter: number, onTheMap: boolean): ReactNode =>
    whole && (
      <SectionLane
        sections={whole.sections}
        axis={axis}
        gutter={gutter}
        meter={whole}
        cycle={whole}
        selected={selected}
        pointed={pointed}
        actions={actions}
        showsOnClick={onTheMap}
        addLabel={onTheMap ? "Sections" : undefined}
      />
    );
  const rollLane = (axis: TimeAxis | null, gutter: number) => lane(axis, gutter, false);
  const mapLane = () => whole && lane(wholeSongInPercent(whole.lengthTicks), 0, true);

  return { selected, actions, loopSelected, letGo, rollLane, mapLane };
}
