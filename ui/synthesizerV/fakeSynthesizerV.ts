export const BLICKS_PER_QUARTER = 705600000;
export const LANGUAGES_THE_MANUAL_LISTS = ["mandarin", "japanese", "english", "cantonese"];

export interface FakeNote {
  getOnset(): number;
  getDuration(): number;
  getPitch(): number;
  getLyrics(): string;
  getLanguageOverride(): string;
  getPhonemes(): string;
  setDuration(blicks: number): void;
  setTimeRange(onset: number, duration: number): void;
  setPitch(pitch: number): void;
  setLyrics(lyrics: string): void;
  setLanguageOverride(language: string): void;
  setPhonemes(phonemes: string): void;
}

export interface FakeNoteGroup {
  getName(): string;
  setName(name: string): void;
  getUUID(): string;
  getNumNotes(): number;
  getNote(index: number): FakeNote;
  addNote(note: FakeNote): number;
  removeNote(index: number): void;
  getScriptData(key: string): unknown;
  setScriptData(key: string, value: unknown): void;
}

export interface FakeGroupReference {
  getTarget(): FakeNoteGroup | undefined;
  setTarget(group: FakeNoteGroup): void;
  getTimeOffset(): number;
  setTimeOffset(blicks: number): void;
}

export interface FakeTrack {
  getNumGroups(): number;
  getGroupReference(index: number): FakeGroupReference;
  addGroupReference(reference: FakeGroupReference): number;
}

export interface FakeSynthesizerVOptions {
  clipboard?: string;
  takesLanguages?: readonly string[];
  tempoBpm?: number;
  okAnswers?: readonly boolean[];
}

function fakeNote(takesLanguages: readonly string[]): FakeNote {
  const at = { onset: 0, duration: 0, pitch: 60, lyrics: "", language: "", phonemes: "" };
  return {
    getOnset: () => at.onset,
    getDuration: () => at.duration,
    getPitch: () => at.pitch,
    getLyrics: () => at.lyrics,
    getLanguageOverride: () => at.language,
    getPhonemes: () => at.phonemes,
    setDuration: (blicks) => void (at.duration = blicks),
    setTimeRange: (onset, duration) => void Object.assign(at, { onset, duration }),
    setPitch: (pitch) => void (at.pitch = pitch),
    setLyrics: (lyrics) => void (at.lyrics = lyrics),
    setLanguageOverride: (language) => {
      if (takesLanguages.includes(language)) at.language = language;
    },
    setPhonemes: (phonemes) => void (at.phonemes = phonemes),
  };
}

function fakeNoteGroup(uuid: string): FakeNoteGroup {
  const notes: FakeNote[] = [];
  const scriptData = new Map<string, unknown>();
  let name = "";
  return {
    getName: () => name,
    setName: (newName) => void (name = newName),
    getUUID: () => uuid,
    getNumNotes: () => notes.length,
    getNote: (index) => notes[index],
    addNote: (note) => {
      const at = notes.filter((other) => other.getOnset() <= note.getOnset()).length;
      notes.splice(at, 0, note);
      return at;
    },
    removeNote: (index) => void notes.splice(index, 1),
    getScriptData: (key) => scriptData.get(key),
    setScriptData: (key, value) => void scriptData.set(key, JSON.parse(JSON.stringify(value))),
  };
}

function fakeGroupReference(): FakeGroupReference {
  let target: FakeNoteGroup | undefined;
  let offset = 0;
  return {
    getTarget: () => target,
    setTarget: (group) => void (target = group),
    getTimeOffset: () => offset,
    setTimeOffset: (blicks) => void (offset = blicks),
  };
}

function fakeTrack(mainGroup: FakeNoteGroup): FakeTrack {
  const main = fakeGroupReference();
  main.setTarget(mainGroup);
  const references = [main];
  return {
    getNumGroups: () => references.length,
    getGroupReference: (index) => references[index],
    addGroupReference: (reference) => references.push(reference) - 1,
  };
}

export function fakeSynthesizerV(options: FakeSynthesizerVOptions = {}) {
  const takesLanguages = options.takesLanguages ?? LANGUAGES_THE_MANUAL_LISTS;
  const okAnswers = [...(options.okAnswers ?? [])];
  let uuids = 0;
  const nextUuid = () => `group-${++uuids}`;
  const library: FakeNoteGroup[] = [];
  const track = fakeTrack(fakeNoteGroup(nextUuid()));
  const tempoMarks = new Map<number, number>([[0, options.tempoBpm ?? 120]]);
  const waiting: (() => void)[] = [];
  const seen = {
    clipboard: options.clipboard ?? "",
    messages: [] as string[],
    undoRecords: 0,
    finished: false,
    waitsMs: [] as number[],
  };

  const project = {
    getNumNoteGroupsInLibrary: () => library.length,
    getNoteGroup: (index: number) => library[index],
    addNoteGroup: (group: FakeNoteGroup) => library.push(group) - 1,
    getNumTracks: () => 1,
    getTrack: () => track,
    getTimeAxis: () => ({
      getTempoMarkAt: (blicks: number) => {
        const position = Math.max(...[...tempoMarks.keys()].filter((at) => at <= blicks));
        return { bpm: tempoMarks.get(position) };
      },
      addTempoMark: (blicks: number, bpm: number) => void tempoMarks.set(blicks, bpm),
    }),
    newUndoRecord: () => {
      seen.undoRecords++;
    },
  };

  let currentGroup: FakeGroupReference = track.getGroupReference(0);

  const SV = {
    QUARTER: BLICKS_PER_QUARTER,
    create: (type: string) => {
      if (type === "Note") return fakeNote(takesLanguages);
      if (type === "NoteGroup") return fakeNoteGroup(nextUuid());
      if (type === "NoteGroupReference") return fakeGroupReference();
      throw new Error(`the fake makes no ${type}`);
    },
    getProject: () => project,
    getMainEditor: () => ({ getCurrentTrack: () => track, getCurrentGroup: () => currentGroup }),
    getHostClipboard: () => seen.clipboard,
    setHostClipboard: (text: string) => void (seen.clipboard = text),
    showMessageBox: (title: string, message: string) => void seen.messages.push(`${title}: ${message}`),
    showOkCancelBox: (title: string, message: string) => {
      seen.messages.push(`${title}: ${message}`);
      return okAnswers.shift() ?? false;
    },
    setTimeout: (ms: number, callback: () => void) => {
      seen.waitsMs.push(ms);
      waiting.push(callback);
    },
    finish: () => void (seen.finished = true),
  };

  return {
    SV,
    seen,
    track,
    library,
    tempoAtStart: () => tempoMarks.get(0),
    answerOk: (...answers: boolean[]) => void okAnswers.push(...answers),
    openGroup: (reference: FakeGroupReference) => void (currentGroup = reference),
    tick: () => waiting.splice(0).forEach((callback) => callback()),
  };
}

export type FakeHost = ReturnType<typeof fakeSynthesizerV>;

type ScriptEntries = { getClientInfo(): Record<string, unknown>; main(): void };

export function runScript(source: string, host: FakeHost): ScriptEntries {
  // oxlint-disable-next-line typescript/no-implied-eval -- runs SAWPart.js as Synthesizer V would, inside the fake host
  const script = new Function("SV", `${source}\nreturn { getClientInfo: getClientInfo, main: main };`) as (sv: FakeHost["SV"]) => ScriptEntries;
  return script(host.SV);
}

export const notesOf = (group: FakeNoteGroup) =>
  Array.from({ length: group.getNumNotes() }, (_, index) => group.getNote(index)).map((note) => ({
    onset: note.getOnset(),
    duration: note.getDuration(),
    pitch: note.getPitch(),
    lyrics: note.getLyrics(),
    language: note.getLanguageOverride(),
  }));
