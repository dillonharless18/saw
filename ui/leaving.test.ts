import { describe, expect, it } from "vitest";

import { SOMETHING_CHANGED_WHILE_SAVING } from "./leavingAfterSave";
import {
  ANOTHER_SAVE_UNDER_WAY,
  NOT_LEAVING,
  leavingStep,
  tellsTheShellWhenShown,
  type Leaving,
  type LeavingAction,
  type LeavingEvent,
  type LeavingFor,
} from "./leaving";

type Answer = (startedFor: Leaving["asking"]) => LeavingEvent[];

function run(state: Leaving, events: LeavingEvent[]) {
  const actions: LeavingAction[] = [];
  for (const event of events) {
    const { next, action } = leavingStep(state, event);
    state = next;
    if (action.kind !== "none") actions.push(action);
  }
  return { state, actions };
}

function ask(leavingFor: LeavingFor, unsaved = true): LeavingEvent {
  return leavingFor === "quit" ? { kind: "quitRequested" } : { kind: "asked", for: leavingFor, unsaved };
}

function askThenAnswer(leavingFor: LeavingFor, answer: Answer) {
  const asked = run(NOT_LEAVING, [ask(leavingFor)]);
  const answered = run(asked.state, answer(asked.state.asking));
  return { asked: asked.state.asking, state: answered.state, actions: [...asked.actions, ...answered.actions] };
}

const save = (...after: LeavingEvent[]): LeavingEvent[] => [{ kind: "saveAsked", anotherUnderWay: false }, ...after];
const musicSaved: LeavingEvent = { kind: "musicSaveEnded", outcome: { saved: true } };
const conversation = (startedFor: Leaving["asking"], musicStillUnsaved: boolean, saved: "written" | "waitingForMusicSave" | { failed: string }): LeavingEvent => ({
  kind: "conversationSaved",
  startedFor,
  musicStillUnsaved,
  conversation: saved,
});

const callsOff = (leavingFor: LeavingFor): LeavingAction[] => (leavingFor === "quit" ? [{ kind: "callOffQuit" }] : []);

const answers: {
  answer: string;
  events: Answer;
  actions: (leavingFor: LeavingFor) => LeavingAction[];
  up: boolean;
  error: string | null;
  notForQuit?: true;
}[] = [
  {
    answer: "Save, with the music and the conversation written",
    events: (asking) => save(musicSaved, conversation(asking, false, "written")),
    actions: (leavingFor) => [{ kind: "saveMusic" }, { kind: "goAhead", for: leavingFor, unsavedLetGo: false }],
    up: false,
    error: null,
    notForQuit: true,
  },
  {
    answer: "Save, with the music edited while it was written",
    events: (asking) => save(musicSaved, conversation(asking, true, "written")),
    actions: () => [{ kind: "saveMusic" }, { kind: "reloadProject" }],
    up: true,
    error: SOMETHING_CHANGED_WHILE_SAVING,
  },
  {
    answer: "Save, with the conversation waiting for music edited since",
    events: (asking) => save(musicSaved, conversation(asking, false, "waitingForMusicSave")),
    actions: () => [{ kind: "saveMusic" }, { kind: "reloadProject" }],
    up: true,
    error: SOMETHING_CHANGED_WHILE_SAVING,
  },
  {
    answer: "Save, with the conversation not written",
    events: (asking) => save(musicSaved, conversation(asking, false, { failed: "the disk is full" })),
    actions: () => [{ kind: "saveMusic" }],
    up: true,
    error: "the disk is full",
  },
  {
    answer: "Save, with the music not written",
    events: () => save({ kind: "musicSaveEnded", outcome: { failed: "no permission" } }),
    actions: () => [{ kind: "saveMusic" }],
    up: true,
    error: "no permission",
  },
  {
    answer: "Save, with the save panel cancelled",
    events: () => save({ kind: "musicSaveEnded", outcome: { saved: false } }),
    actions: () => [{ kind: "saveMusic" }],
    up: true,
    error: null,
  },
  {
    answer: "Save, while another save or open is under way",
    events: () => [{ kind: "saveAsked", anotherUnderWay: true }],
    actions: () => [],
    up: true,
    error: ANOTHER_SAVE_UNDER_WAY,
  },
  {
    answer: "Don't Save",
    events: () => [{ kind: "dontSave" }],
    actions: (leavingFor) => [{ kind: "goAhead", for: leavingFor, unsavedLetGo: true }],
    up: false,
    error: null,
  },
  {
    answer: "Cancel",
    events: () => [{ kind: "cancelled" }],
    actions: callsOff,
    up: false,
    error: null,
  },
];

describe("the unsaved prompt's answers, for each way of leaving", () => {
  for (const leavingFor of ["new", "open", "newChosen", "openChosen", "quit"] as const) {
    for (const { answer, events, actions, up, error, notForQuit } of answers) {
      if (notForQuit && leavingFor === "quit") continue;
      it(`${leavingFor}: ${answer}`, () => {
        const done = askThenAnswer(leavingFor, events);
        expect(done.actions).toEqual(actions(leavingFor));
        expect(done.state.asking).toBe(up ? done.asked : null);
        expect(done.state.error).toBe(error);
        expect(done.state.saving).toBe(false);
      });
    }
  }
});

describe("Save from the prompt to quit, once the music and the conversation are written", () => {
  const savedForQuit = () => askThenAnswer("quit", (asking) => save(musicSaved, conversation(asking, false, "written")));

  it("asks Rust to quit only if nothing is unsaved, with the prompt still up and saving", () => {
    const done = savedForQuit();
    expect(done.actions).toEqual([{ kind: "saveMusic" }, { kind: "quitIfSaved" }]);
    expect(done.state.asking).toBe(done.asked);
    expect(done.state.saving).toBe(true);
    expect(done.state.error).toBeNull();
  });

  it("stays, says something changed and reads the project again when Rust refuses", () => {
    const done = savedForQuit();
    const refused = run(done.state, [{ kind: "quitIfSavedAnswered", quitting: false }]);
    expect(refused.actions).toEqual([{ kind: "reloadProject" }]);
    expect(refused.state).toEqual({ asking: done.asked, saving: false, error: SOMETHING_CHANGED_WHILE_SAVING });
  });

  it("stays and says why when the quit could not be asked for", () => {
    const done = savedForQuit();
    const failed = run(done.state, [{ kind: "quitIfSavedAnswered", quitting: { failed: "the shell did not answer" } }]);
    expect(failed.actions).toEqual([]);
    expect(failed.state).toEqual({ asking: done.asked, saving: false, error: "the shell did not answer" });
  });

  it("takes the prompt down when Rust quits", () => {
    const done = savedForQuit();
    expect(run(done.state, [{ kind: "quitIfSavedAnswered", quitting: true }])).toEqual({ state: NOT_LEAVING, actions: [] });
  });

  it("does nothing when Rust answers with no prompt up", () => {
    for (const quitting of [true, false]) {
      expect(run(NOT_LEAVING, [{ kind: "quitIfSavedAnswered", quitting }])).toEqual({ state: NOT_LEAVING, actions: [] });
    }
  });
});

describe("asking to leave", () => {
  it("goes ahead at once with New or Open when nothing is unsaved", () => {
    for (const leavingFor of ["new", "open"] as const) {
      const { state, actions } = run(NOT_LEAVING, [ask(leavingFor, false)]);
      expect(actions).toEqual([{ kind: "goAhead", for: leavingFor, unsavedLetGo: false }]);
      expect(state).toBe(NOT_LEAVING);
    }
  });

  it("asks for New or Open, clearing an earlier error", () => {
    const { state } = run({ ...NOT_LEAVING, error: "earlier" }, [ask("open")]);
    expect(state.asking?.for).toBe("open");
    expect(state.error).toBeNull();
  });

  it("keeps the prompt already up when New or Open asks again", () => {
    const first = run(NOT_LEAVING, [ask("quit")]).state;
    const { state, actions } = run(first, [ask("new")]);
    expect(state.asking).toBe(first.asking);
    expect(actions).toEqual([]);
  });

  it("lets a quit take over a prompt already up, still saving, with no error", () => {
    const saving = run(NOT_LEAVING, [ask("new"), ...save(), { kind: "musicSaveEnded", outcome: { failed: "x" } }, ...save()]).state;
    const { state } = run(saving, [ask("quit")]);
    expect(state.asking?.for).toBe("quit");
    expect(state.asking).not.toBe(saving.asking);
    expect(state.saving).toBe(true);
    expect(state.error).toBeNull();
  });

  it("shows the prompt as saving until the music save ends", () => {
    const saving = run(NOT_LEAVING, [ask("open"), ...save()]).state;
    expect(saving.saving).toBe(true);
    expect(run(saving, [musicSaved]).state.saving).toBe(false);
  });
});

describe("a save that ends after the prompt it was for has gone", () => {
  it("does not go ahead when a quit took over while New's save was written", () => {
    const newAsked = run(NOT_LEAVING, [ask("new"), ...save()]).state;
    const quitAsked = run(newAsked, [ask("quit")]).state;
    const { state, actions } = run(quitAsked, [musicSaved, conversation(newAsked.asking, false, "written")]);
    expect(actions).toEqual([]);
    expect(state.asking).toBe(quitAsked.asking);
  });

  it("does not go ahead when a second quit replaced the first", () => {
    const first = run(NOT_LEAVING, [ask("quit"), ...save()]).state;
    const second = run(first, [ask("quit")]).state;
    const { actions } = run(second, [musicSaved, conversation(first.asking, false, "written")]);
    expect(actions).toEqual([]);
  });
});

describe("answers with no prompt up", () => {
  it("do nothing", () => {
    for (const event of [{ kind: "dontSave" }, { kind: "cancelled" }, ...save()] as LeavingEvent[]) {
      const { state, actions } = run(NOT_LEAVING, [event]);
      expect(actions).toEqual([]);
      expect(state).toBe(NOT_LEAVING);
    }
  });
});

describe("telling the shell the prompt is on screen", () => {
  it("is for a quit only, which the shell waits on", () => {
    expect(tellsTheShellWhenShown("quit")).toBe(true);
    expect(tellsTheShellWhenShown("new")).toBe(false);
    expect(tellsTheShellWhenShown("open")).toBe(false);
    expect(tellsTheShellWhenShown("newChosen")).toBe(false);
    expect(tellsTheShellWhenShown("openChosen")).toBe(false);
  });
});
