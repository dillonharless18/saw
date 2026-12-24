import { readColourThemeLine, type ColourTheme } from "./colourTheme";

export interface GalleryColourTheme {
  name: string;
  says: string;
  theme: ColourTheme | null;
}

function fromLine(name: string, says: string, line: string): GalleryColourTheme {
  const read = readColourThemeLine(line);
  if (!read.ok) throw new Error(`The gallery's colour theme ${name} has a bad line: ${read.why}`);
  return { name, says, theme: read.theme };
}

export const GALLERY: readonly GalleryColourTheme[] = [
  { name: "SAW", says: "As SAW looks today, unchanged", theme: null },
  fromLine("Graphite", "Plain grey, blue accent", "saw-theme:1:260:2:10:255:100:200:n"),
  fromLine("Midnight", "Deep blue-black, violet", "saw-theme:1:265:55:-80:295:100:205:n"),
  fromLine("Synthwave", "Purple night, hot pink, cyan notes", "saw-theme:1:305:75:-35:350:100:195:n"),
  fromLine("Sunset", "Plum dusk, orange, pink notes", "saw-theme:1:345:60:-20:55:100:330:n"),
  fromLine("Tape", "Warm brown, amber, teal notes", "saw-theme:1:65:40:0:70:100:190:n"),
  fromLine("Forest", "Dark green, lime", "saw-theme:1:155:55:-25:125:100:215:n"),
  fromLine("Ocean", "Deep teal-blue, aqua, violet notes", "saw-theme:1:232:70:-10:195:100:290:n"),
  fromLine("Ember", "Charcoal red-brown, orange", "saw-theme:1:30:45:-50:45:100:205:n"),
  fromLine("Lavender", "Soft violet", "saw-theme:1:295:50:50:310:100:215:n"),
  fromLine("Mint", "Cool green-grey, aqua", "saw-theme:1:175:40:30:182:100:265:n"),
  fromLine("Rose", "Dusty rose, pink", "saw-theme:1:5:40:10:350:100:200:n"),
  fromLine("Sand", "Warm sand, terracotta", "saw-theme:1:80:50:50:45:100:225:n"),
  fromLine("Arctic", "Slate blue, ice blue", "saw-theme:1:245:40:60:220:100:175:n"),
  fromLine("Ink", "Black and white, no colour but the meters", "saw-theme:1:270:0:-70:270:0:230:n"),
  fromLine("Bold", "High contrast, for bright rooms and tired eyes", "saw-theme:1:270:5:-100:90:100:205:b"),
];

const sameName = (one: string, other: string) => one.trim().toLocaleLowerCase() === other.trim().toLocaleLowerCase();

export const colourThemeCalled = <Named extends { name: string }>(name: string, among: readonly Named[]): Named | null => among.find((each) => sameName(each.name, name)) ?? null;

export const galleryColourTheme = (name: string, among: readonly GalleryColourTheme[] = GALLERY): GalleryColourTheme | null => among.find((each) => each.name === name) ?? null;

export const SAWS_OWN_COLOURS: GalleryColourTheme = GALLERY[0];

const MADE_BY_CLAUDE = "Made by Claude";
const NOT_SAVED = "Not saved: Save as… on its card in the chat gives it a name";

function keptLine(line: string): GalleryColourTheme | null {
  const read = readColourThemeLine(line);
  return read.ok ? { name: line, says: NOT_SAVED, theme: read.theme } : null;
}

export const coloursNamed = (name: string, among: readonly GalleryColourTheme[] = GALLERY): GalleryColourTheme => galleryColourTheme(name, among) ?? keptLine(name) ?? SAWS_OWN_COLOURS;

export const isMadeNotSaved = ({ says }: GalleryColourTheme): boolean => says === NOT_SAVED;

export const colourThemeTitle = (theme: GalleryColourTheme): string => (isMadeNotSaved(theme) ? MADE_BY_CLAUDE : theme.name);
