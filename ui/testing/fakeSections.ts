import type { EditCommand, ProjectView, SectionKind, SectionView, Tick } from "../bridge";

const MAX_BARS = 999;
const MAX_SECTIONS = MAX_BARS;
const MAX_TICKS = 2 ** 40;
const MAX_NAME_CHARS = 64;

const KIND_WORDS: readonly (readonly [string, SectionKind])[] = [
  ["intro", "intro"],
  ["verse", "verse"],
  ["prechorus", "preChorus"],
  ["chorus", "chorus"],
  ["bridge", "bridge"],
  ["break", "break"],
  ["tag", "tag"],
  ["outro", "outro"],
];

export function kindOf(name: string): SectionKind {
  const word = name
    .toLowerCase()
    .replace(/[\d\s]+$/u, "")
    .replace(/[\s-]/gu, "");
  return KIND_WORDS.find(([kindWord]) => kindWord === word)?.[1] ?? "other";
}

const quoted = (name: string) => JSON.stringify(name);

const barOf = (tick: Tick, ticksPerBar: number) => Math.floor(tick / ticksPerBar) + 1;

function barsWords({ startTick, endTick }: SectionView, ticksPerBar: number): string {
  const first = barOf(startTick, ticksPerBar);
  const last = barOf(Math.max(endTick - 1, startTick), ticksPerBar);
  return first === last ? `bar ${first}` : `bars ${first} to ${last}`;
}

const refused = (why: string): never => {
  throw `nothing was changed: ${why}`;
};

function checkedName(given: string): string {
  const name = given.trim();
  if (name === "") return refused("a section needs a name");
  if ([...name].length > MAX_NAME_CHARS || /\p{Cc}/u.test(name)) return refused(`${quoted(name)} cannot name a section: a name is at most ${MAX_NAME_CHARS} characters on one line`);
  return name;
}

function placed(project: ProjectView, others: readonly SectionView[], section: SectionView): SectionView[] {
  if (section.startTick >= section.endTick) return refused("a section must end after it starts");
  if (section.endTick > MAX_TICKS) return refused(`a section must end within ${MAX_BARS} bars`);
  if (others.length >= MAX_SECTIONS) return refused(`a song holds at most ${MAX_SECTIONS} sections; remove one before adding another`);
  const inTheWay = others.find((other) => other.startTick < section.endTick && section.startTick < other.endTick);
  if (inTheWay) {
    return refused(
      `the section ${quoted(inTheWay.name)} is at ${barsWords(inTheWay, project.ticksPerBar)}, and sections never overlap; pick a stretch outside it, or shorten it first`,
    );
  }
  return [...others, section].sort((one, other) => one.startTick - other.startTick);
}

function taken(project: ProjectView, id: number): { others: SectionView[]; section: SectionView } {
  const section = project.sections.find((each) => each.id === id);
  if (!section) return refused(`there is no section ${id}`);
  return { others: project.sections.filter((each) => each.id !== id), section };
}

const freshId = (project: ProjectView) => Math.max(0, ...project.sections.map((section) => section.id)) + 1;

const named = (section: SectionView, name: string): SectionView => ({ ...section, name, kind: kindOf(name) });

function sectionsAfter(project: ProjectView, command: EditCommand): SectionView[] | null {
  switch (command.type) {
    case "addSection": {
      const name = checkedName(command.name);
      return placed(project, project.sections, { id: freshId(project), name, kind: kindOf(name), startTick: command.startTick, endTick: command.endTick });
    }
    case "renameSection": {
      const { others, section } = taken(project, command.sectionId);
      const name = checkedName(command.name);
      return name === section.name ? null : placed(project, others, named(section, name));
    }
    case "setSectionRange": {
      const { others, section } = taken(project, command.sectionId);
      if (section.startTick === command.startTick && section.endTick === command.endTick) return null;
      return placed(project, others, { ...section, startTick: command.startTick, endTick: command.endTick });
    }
    case "removeSection":
      return taken(project, command.sectionId).others;
    default:
      return null;
  }
}

export function withSectionsChanged(project: ProjectView, command: EditCommand): ProjectView {
  const sections = sectionsAfter(project, command);
  return sections === null ? project : { ...project, unsaved: true, sections };
}

export function withCycleChanged(project: ProjectView, command: EditCommand): ProjectView {
  if (command.type === "setCycle") return { ...project, unsaved: true, cycleOn: true, cycleRange: { startTick: command.startTick, endTick: command.endTick } };
  if (command.type === "setCycling") return { ...project, unsaved: true, cycleOn: command.on };
  return project;
}
