import { useCallback, useEffect, useMemo, useState } from "react";

import type { EditCommand, ProjectView } from "../bridge";
import type { Shown } from "../pianoRoll/frameState";
import type { TickRange } from "../pianoRoll/geometry";
import type { SectionActions } from "../sections/SectionLane";
import { isLooped, loopRange } from "../sections/sectionPlaces";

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

export function useSections({ whole, somethingElsePicked, letGoOfTheRest, editOrSay, requestView }: SectionsWiring) {
  const [picked, setPicked] = useState<number | null>(null);
  const sections = whole?.sections;
  const selected = sections?.some((section) => section.id === picked) ? picked : null;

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
      const section = whole?.sections.find((each) => each.id === id);
      const range = whole && section && loopRange(section, whole.lengthTicks);
      if (!whole || !section || !range) return;
      const command: EditCommand = isLooped(section, whole) ? { type: "setCycling", on: false } : { type: "setCycle", ...range };
      void editOrSay(command, SECTION_NOT_LOOPED);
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
        const section = whole?.sections.find((each) => each.id === id);
        select(id);
        const range = whole && section && loopRange(section, whole.lengthTicks);
        if (range) requestView(range);
      },
    }),
    [select, loop, editOrSay, whole, requestView],
  );

  const loopSelected = useCallback(() => {
    if (selected !== null) loop(selected);
  }, [selected, loop]);

  const letGo = useCallback(() => setPicked(null), []);

  return { selected, actions, loopSelected, letGo };
}
