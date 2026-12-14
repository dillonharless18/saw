export const TOOLBAR_ZONES = [
  {
    zone: "Recording",
    items: [
      { item: "cycle", label: "Cycle" },
      { item: "metronome", label: "Metronome" },
      { item: "count_in", label: "Count-in" },
    ],
  },
  {
    zone: "Input",
    items: [
      { item: "record_input", label: "Keyboard or Voice" },
      { item: "key_snap", label: "Snap to key" },
      { item: "record_snap", label: "Snap" },
    ],
  },
  {
    zone: "Editing",
    items: [
      { item: "pencil", label: "Pencil" },
      { item: "fit", label: "Fit" },
      { item: "grid", label: "Grid" },
    ],
  },
  {
    zone: "Project",
    items: [
      { item: "key", label: "Key" },
      { item: "meter", label: "Time signature" },
      { item: "bars", label: "Bars" },
      { item: "tempo", label: "Tempo" },
    ],
  },
  { zone: "Selection", items: [{ item: "selection", label: "Selection readout" }] },
  { zone: "MIDI keyboard", items: [{ item: "midi_keyboard", label: "MIDI keyboard" }] },
] as const;

type Zones = typeof TOOLBAR_ZONES;

export type ToolbarZoneName = Zones[number]["zone"];

export type ToolbarItem = Zones[number]["items"][number]["item"];

export type ToolbarHidden = readonly ToolbarItem[];

export const NONE_HIDDEN: ToolbarHidden = [];

export const TOOLBAR_ITEMS: readonly ToolbarItem[] = TOOLBAR_ZONES.flatMap(({ items }) => items.map(({ item }) => item));

const LABELS = new Map<ToolbarItem, string>(TOOLBAR_ZONES.flatMap(({ items }) => items.map(({ item, label }) => [item, label] as const)));

export const labelOf = (item: ToolbarItem): string => LABELS.get(item) ?? item;

export const isToolbarItem = (name: unknown): name is ToolbarItem => TOOLBAR_ITEMS.includes(name as ToolbarItem);

export const inToolbarOrder = (hidden: readonly ToolbarItem[]): ToolbarHidden => TOOLBAR_ITEMS.filter((item) => hidden.includes(item));

export const shows = (hidden: ToolbarHidden, item: ToolbarItem): boolean => !hidden.includes(item);

export const flipped = (hidden: ToolbarHidden, item: ToolbarItem): ToolbarHidden =>
  shows(hidden, item) ? inToolbarOrder([...hidden, item]) : hidden.filter((each) => each !== item);

export const zoneShown = (hidden: ToolbarHidden, zone: ToolbarZoneName): boolean =>
  TOOLBAR_ZONES.some((each) => each.zone === zone && each.items.some(({ item }) => shows(hidden, item)));

export function toolbarHiddenInWords(hidden: ToolbarHidden): string {
  if (hidden.length === 0) return "The toolbar shows every control";
  return `The toolbar leaves out: ${inToolbarOrder(hidden).map(labelOf).join(", ")}. Their keys still work`;
}
