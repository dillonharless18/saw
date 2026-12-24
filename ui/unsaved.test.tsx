import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { chooseFromChatMenu } from "./testing/chatMenu";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import type { ChatSaved, NamedProject, ProjectView, SavedChatEntry } from "./bridge";
import { askClaude } from "./testing/askClaude";
import { createFakeBridge } from "./testing/fakeBridge";
import { shownAsEdited, shownName, untilShownAsEdited } from "./testing/projectTitle";
import { renderLoaded } from "./testing/renderLoaded";
import { click, onLow, project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider, says, type Script } from "./testing/scriptedProvider";
import { answerUnsavedPrompt as answer, unsavedPrompt as prompt } from "./testing/unsavedPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);
afterEach(() => {
  vi.restoreAllMocks();
});

const edited: ProjectView = { ...project, unsaved: true };

async function renderApp(
  open: ProjectView = edited,
  setUp: (bridge: ReturnType<typeof createFakeBridge>) => void = () => {},
  scripts: Script[] = [],
) {
  const bridge = createFakeBridge(open);
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const waltz: NamedProject = { name: "Waltz", project: { ...project, tempoBpm: 95 } };

const newDialog = () => screen.queryByRole("dialog", { name: "New project" });
const name = shownName;
const tempo = () => (screen.getByLabelText("Tempo") as HTMLInputElement).value;
const NEW = "{Meta>}n{/Meta}";
const OPEN = "{Meta>}o{/Meta}";
const SAVE = "{Meta>}s{/Meta}";

describe("the unsaved marker", () => {
  it("shows in the window title while there are unsaved changes", async () => {
    const { bridge } = await renderApp(edited);
    expect(shownAsEdited()).toBe(true);
    expect(bridge.titles.at(-1)).toBe("Untitled — Edited");
  });

  it("is absent when nothing has changed", async () => {
    const { bridge } = await renderApp(project);
    expect(shownAsEdited()).toBe(false);
    expect(bridge.titles.at(-1)).toBe("Untitled");
  });

  it("goes when the project is saved, and the title takes the project's name", async () => {
    const { bridge, user } = await renderApp(edited);
    await user.keyboard(SAVE);
    await waitFor(() => expect(shownAsEdited()).toBe(false));
    expect(bridge.titles.at(-1)).toBe("My Song");
  });

  it("follows the core through edits and undo", async () => {
    const { bridge, user } = await renderApp(project);
    bridge.respond = () => ({ project: edited, notes: [] });
    bridge.respondHistory = () => ({ project, notes: [] });
    await click(screen.getByLabelText("Piano roll"), onLow);
    await user.keyboard("{Backspace}");
    await untilShownAsEdited();
    await user.keyboard("{Meta>}z{/Meta}");
    await waitFor(() => expect(shownAsEdited()).toBe(false));
    expect(bridge.titles.slice(-2)).toEqual(["Untitled — Edited", "Untitled"]);
  });

  it("stays if the project was edited while the save was being written", async () => {
    const { bridge, user } = await renderApp(edited);
    bridge.afterSave = edited;
    await user.keyboard(SAVE);
    await waitFor(() => expect(name()).toBe("My Song"));
    expect(shownAsEdited()).toBe(true);
  });
});

describe("leaving a project with unsaved changes", () => {
  it("asks before New, and Cancel leaves everything as it was", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(NEW);
    expect(prompt()!.textContent).toContain("Save changes to “Untitled”?");
    expect(newDialog()).toBeNull();

    await answer(user, "Cancel");
    expect(prompt()).toBeNull();
    expect(newDialog()).toBeNull();
    expect(bridge.saveCalls).toEqual([]);
    expect(shownAsEdited()).toBe(true);
  });

  it("goes on to the New dialog after Don't Save, saving nothing", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(NEW);
    await answer(user, "Don't Save");

    expect(prompt()).toBeNull();
    expect(newDialog()).not.toBeNull();
    expect(bridge.saveCalls).toEqual([]);
    await user.click(within(newDialog()!).getByRole("button", { name: "Create" }));
    await waitFor(() => expect(shownAsEdited()).toBe(false));
  });

  it("saves and then goes on to the New dialog after Save", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(NEW);
    await answer(user, "Save");

    await waitFor(() => expect(newDialog()).not.toBeNull());
    expect(prompt()).toBeNull();
    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.savedAs).toBe("My Song");
  });

  it("asks before Open: Save saves then opens, Don't Save just opens, Cancel does neither", async () => {
    for (const [reply, saves, opens] of [
      ["Save", 1, 1],
      ["Don't Save", 0, 1],
      ["Cancel", 0, 0],
    ] as const) {
      const { bridge, user } = await renderApp(edited, (b) => (b.pickedInOpenPanel = waltz));
      await user.keyboard(OPEN);
      expect(bridge.openCalls).toBe(0);
      await answer(user, reply);

      await waitFor(() => expect(bridge.openCalls).toBe(opens));
      expect(bridge.saveCalls).toHaveLength(saves);
      await waitFor(() => expect([name(), tempo()]).toEqual(opens ? ["Waltz", "95"] : ["Untitled", "120"]));
      expect(prompt()).toBeNull();
      cleanup();
    }
  });

  it("asks when the window is closed or Quit is chosen: Save saves then quits, Don't Save quits, Cancel stays and calls the quit off", async () => {
    for (const [reply, saves, quits, callsOff] of [
      ["Save", 1, 1, 0],
      ["Don't Save", 0, 1, 0],
      ["Cancel", 0, 0, 1],
    ] as const) {
      const { bridge, user } = await renderApp();
      await act(async () => bridge.requestQuit());
      expect(bridge.quitCalls).toBe(0);
      await answer(user, reply);

      await waitFor(() => expect(bridge.quitCalls).toBe(quits));
      expect(bridge.callOffQuitCalls).toBe(callsOff);
      expect(bridge.saveCalls).toHaveLength(saves);
      await waitFor(() => expect(prompt()).toBeNull());
      cleanup();
    }
  });

  it("tells the shell once its prompt for a quit has been drawn, so the shell does not ask in its place", async () => {
    const { bridge } = await renderApp();
    expect(bridge.quitPromptShownCalls).toBe(0);
    await act(async () => bridge.requestQuit());
    expect(prompt()).not.toBeNull();
    await waitFor(() => expect(bridge.quitPromptShownCalls).toBe(1));
  });

  it("tells the shell nothing while the page draws no frame, so the shell asks in its place, until it draws again", async () => {
    const { bridge } = await renderApp();
    const held: FrameRequestCallback[] = [];
    const noFrames = vi.spyOn(window, "requestAnimationFrame").mockImplementation((frame) => held.push(frame));
    await act(async () => bridge.requestQuit());
    expect(prompt()).not.toBeNull();
    await act(() => new Promise((resolve) => setTimeout(resolve, 100)));
    expect(bridge.quitPromptShownCalls).toBe(0);

    noFrames.mockRestore();
    held.forEach((frame) => requestAnimationFrame(frame));
    await waitFor(() => expect(bridge.quitPromptShownCalls).toBe(1));
  });

  it("tells the shell nothing about a prompt for New or Open, which no quit waits on", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(NEW);
    await waitFor(() => expect(prompt()).not.toBeNull());
    expect(bridge.quitPromptShownCalls).toBe(0);
  });

  it("cancels with Escape, calling the quit off", async () => {
    const { bridge, user } = await renderApp();
    await act(async () => bridge.requestQuit());
    await user.keyboard("{Escape}");
    expect(prompt()).toBeNull();
    expect(bridge.quitCalls).toBe(0);
    expect(bridge.callOffQuitCalls).toBe(1);
  });

  it("stays, and does not leave, if the save panel is cancelled", async () => {
    const { bridge, user } = await renderApp();
    bridge.nameInSavePanel = null;
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");
    await act(async () => {});

    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.quitCalls).toBe(0);
    expect(prompt()).not.toBeNull();
  });

  it("stays and says why if the save fails", async () => {
    const { bridge, user } = await renderApp();
    bridge.refuseSave = "Could not save “My Song”: it could not be written: the disk is full";
    await user.keyboard(OPEN);
    await answer(user, "Save");

    const alert = await within(prompt()!).findByRole("alert");
    expect(alert.textContent).toContain("the disk is full");
    expect(bridge.openCalls).toBe(0);
    await answer(user, "Don't Save");
    expect(bridge.openCalls).toBe(1);
  });

  it("stays if the project was edited while the save was being written", async () => {
    const { bridge, user } = await renderApp();
    bridge.afterSave = edited;
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");
    await act(async () => {});
    expect(bridge.quitCalls).toBe(0);
    expect(prompt()).not.toBeNull();
  });

  it("cannot be answered again while its save is being written", async () => {
    const { bridge, user } = await renderApp();
    let release = () => {};
    bridge.saveGate = new Promise<void>((resolve) => (release = resolve));
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");

    for (const label of ["Saving…", "Don't Save", "Cancel"]) {
      expect((within(prompt()!).getByRole("button", { name: label }) as HTMLButtonElement).disabled).toBe(true);
    }
    await user.keyboard("{Escape}");
    expect(prompt()).not.toBeNull();

    await act(async () => release());
    await waitFor(() => expect(bridge.quitCalls).toBe(1));
    expect(bridge.saveCalls).toEqual([false]);
  });

  it("stays and says so if Save is pressed while another save is still being written", async () => {
    const { bridge, user } = await renderApp();
    let release = () => {};
    bridge.saveGate = new Promise<void>((resolve) => (release = resolve));
    await user.keyboard(SAVE);
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");

    const alert = await within(prompt()!).findByRole("alert");
    expect(alert.textContent).toBe("Another save or open has not finished yet. Try again in a moment.");
    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.quitCalls).toBe(0);
    await act(async () => release());
  });

  it("keeps a quit's prompt up when it takes over while New's save is still being written", async () => {
    const { bridge, user } = await renderApp();
    let release = () => {};
    bridge.saveGate = new Promise<void>((resolve) => (release = resolve));
    await user.keyboard(NEW);
    await answer(user, "Save");
    await act(async () => bridge.requestQuit());
    await act(async () => release());
    await act(async () => {});

    expect(bridge.saveCalls).toEqual([false]);
    expect(prompt()).not.toBeNull();
    expect(newDialog()).toBeNull();
    await answer(user, "Cancel");
    expect(bridge.callOffQuitCalls).toBe(1);
    expect(bridge.quitCalls).toBe(0);
  });

  it("is taken over by a request to quit, and hides the New dialog behind it", async () => {
    const { bridge, user } = await renderApp(edited, (b) => (b.pickedInOpenPanel = waltz));
    await user.keyboard(OPEN);
    await act(async () => bridge.requestQuit());
    await waitFor(() => expect(bridge.quitPromptShownCalls).toBe(1));
    await answer(user, "Don't Save");
    expect([bridge.quitCalls, bridge.openCalls]).toEqual([1, 0]);
    cleanup();

    const second = await renderApp(project);
    await second.user.keyboard(NEW);
    expect(newDialog()).not.toBeNull();
    await act(async () => second.bridge.requestQuit());
    expect(newDialog()).toBeNull();
    await answer(second.user, "Cancel");
    expect(newDialog()).not.toBeNull();
  });

  it("asks before opening another project", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(OPEN);
    expect(prompt()).not.toBeNull();
    expect(bridge.openCalls).toBe(0);
    await answer(user, "Cancel");
  });

  it("keeps the app's own keys out while it is up", async () => {
    const { bridge, user } = await renderApp();
    await user.keyboard(NEW);
    await user.keyboard("{Meta>}z{/Meta}");
    await user.keyboard(OPEN);
    await user.keyboard("f");
    expect(bridge.undoCalls).toBe(0);
    expect(bridge.openCalls).toBe(0);
    expect(prompt()).not.toBeNull();
  });

  it("names the project it would save", async () => {
    const { bridge, user } = await renderApp(edited, (b) => (b.savedAs = "Earlier"));
    await waitFor(() => expect(name()).toBe("Earlier"));
    await act(async () => bridge.requestQuit());
    expect(prompt()!.textContent).toContain("Save changes to “Earlier”?");
    await answer(user, "Cancel");
  });
});

describe("a change that reaches the shell after the page asked", () => {
  const changedLate: ProjectView = { ...project, tempoBpm: 133, unsaved: true };
  const changedAgain: ProjectView = { ...changedLate, tempoBpm: 134 };
  const openWith = (...asksFirst: ProjectView[]) =>
    renderApp(project, (b) => {
      b.pickedInOpenPanel = waltz;
      b.changedLateSoAskFirst = asksFirst;
    });
  const create = (user: ReturnType<typeof userEvent.setup>) => user.click(within(newDialog()!).getByRole("button", { name: "Create" }));
  const fromDemo = (user: ReturnType<typeof userEvent.setup>) => user.click(within(newDialog()!).getByRole("button", { name: /demo/i }));

  it("is asked about before Open drops it, in the project still open, which shows the change", async () => {
    const { bridge, user } = await openWith(changedLate);
    await user.keyboard(OPEN);

    await waitFor(() => expect(prompt()!.textContent).toContain("Save changes to “Untitled”?"));
    expect(bridge.opensLettingUnsavedGo).toEqual([false]);
    await waitFor(() => expect([name(), tempo()]).toEqual(["Untitled", "133"]));
    expect(shownAsEdited()).toBe(true);
    await answer(user, "Cancel");
  });

  it("opens the folder already chosen after Don't Save, with no second folder panel", async () => {
    const { bridge, user } = await openWith(changedLate);
    await user.keyboard(OPEN);
    await answer(user, "Don't Save");

    await waitFor(() => expect([name(), tempo()]).toEqual(["Waltz", "95"]));
    expect(bridge.openCalls).toBe(1);
    expect(bridge.chosenOpensLettingUnsavedGo).toEqual([true]);
    expect(bridge.saveCalls).toEqual([]);
    expect(prompt()).toBeNull();
  });

  it("saves, then opens the folder already chosen, after Save", async () => {
    const { bridge, user } = await openWith(changedLate);
    await user.keyboard(OPEN);
    await answer(user, "Save");

    await waitFor(() => expect([name(), tempo()]).toEqual(["Waltz", "95"]));
    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.openCalls).toBe(1);
    expect(bridge.chosenOpensLettingUnsavedGo).toEqual([false]);
  });

  it("stays in the project on Cancel, opening nothing", async () => {
    const { bridge, user } = await openWith(changedLate);
    await user.keyboard(OPEN);
    await answer(user, "Cancel");

    expect(prompt()).toBeNull();
    expect(bridge.chosenOpensLettingUnsavedGo).toEqual([]);
    expect([name(), tempo()]).toEqual(["Untitled", "133"]);
  });

  it("stays on Save if the save panel is cancelled, opening nothing", async () => {
    const { bridge, user } = await openWith(changedLate);
    bridge.nameInSavePanel = null;
    await user.keyboard(OPEN);
    await answer(user, "Save");

    await waitFor(() => expect(bridge.saveCalls).toEqual([false]));
    expect(prompt()).not.toBeNull();
    expect(bridge.chosenOpensLettingUnsavedGo).toEqual([]);
    expect(name()).toBe("Untitled");
    await answer(user, "Cancel");
  });

  it("says why if the folder already chosen cannot be opened, and Open works again afterwards", async () => {
    const { bridge, user } = await openWith(changedLate);
    await user.keyboard(OPEN);
    bridge.refuseOpen = "Could not open “Waltz”: it is not a project";
    await answer(user, "Don't Save");

    await waitFor(() => expect(screen.getByRole("alert").textContent).toBe("Could not open “Waltz”: it is not a project"));
    expect(name()).toBe("Untitled");
    bridge.refuseOpen = null;
    await user.keyboard(OPEN);
    await answer(user, "Don't Save");
    await waitFor(() => expect(name()).toBe("Waltz"));
    expect(bridge.openCalls).toBe(2);
  });

  it("is asked about again if another change arrives after the answer", async () => {
    const { bridge, user } = await openWith(changedLate, changedAgain);
    await user.keyboard(OPEN);
    await answer(user, "Don't Save");

    await waitFor(() => expect(tempo()).toBe("134"));
    expect(name()).toBe("Untitled");
    await answer(user, "Don't Save");

    await waitFor(() => expect(name()).toBe("Waltz"));
    expect(bridge.chosenOpensLettingUnsavedGo).toEqual([true, true]);
  });

  it("is asked about after work let go with Don't Save, which is not asked about twice when nothing changes", async () => {
    const { bridge, user } = await renderApp(edited, (b) => (b.pickedInOpenPanel = waltz));
    await user.keyboard(OPEN);
    await answer(user, "Don't Save");
    await waitFor(() => expect(name()).toBe("Waltz"));
    expect(bridge.opensLettingUnsavedGo).toEqual([true]);
    expect(bridge.chosenOpensLettingUnsavedGo).toEqual([]);
    cleanup();

    const late = await renderApp(edited, (b) => {
      b.pickedInOpenPanel = waltz;
      b.changedLateSoAskFirst = [changedLate];
    });
    await late.user.keyboard(OPEN);
    await answer(late.user, "Don't Save");
    await waitFor(() => expect(tempo()).toBe("133"));
    expect(name()).toBe("Untitled");
    await answer(late.user, "Don't Save");
    await waitFor(() => expect(name()).toBe("Waltz"));
  });

  it("tells the shell, on the way to the New dialog, whether unsaved work was let go", async () => {
    const saved = await renderApp(project);
    await saved.user.keyboard(NEW);
    await waitFor(() => expect(saved.bridge.leavingForNewLettingUnsavedGo).toEqual([false]));
    cleanup();

    const unsaved = await renderApp(edited);
    await unsaved.user.keyboard(NEW);
    await answer(unsaved.user, "Don't Save");
    await waitFor(() => expect(unsaved.bridge.leavingForNewLettingUnsavedGo).toEqual([true]));
  });

  it("is asked about before New drops it, and Don't Save makes the project already chosen, with no second dialog", async () => {
    const { bridge, user } = await renderApp(project, (b) => (b.changedLateSoAskFirst = [changedLate]));
    await user.keyboard(NEW);
    await user.selectOptions(within(newDialog()!).getByLabelText("Meter"), "6/8");
    await create(user);

    await waitFor(() => expect(prompt()!.textContent).toContain("Save changes to “Untitled”?"));
    expect(newDialog()).toBeNull();
    await waitFor(() => expect(tempo()).toBe("133"));
    await answer(user, "Don't Save");

    const sixEight = { numerator: 6, denominator: 8 };
    await waitFor(() => expect(bridge.newProjectCalls).toEqual([sixEight, sixEight]));
    await waitFor(() => expect(tempo()).toBe("120"));
    expect(bridge.leavingForNewLettingUnsavedGo).toEqual([false, true]);
    expect(newDialog()).toBeNull();
    expect(prompt()).toBeNull();
    expect(shownAsEdited()).toBe(false);
  });

  it("saves, then starts from the demo already chosen, after Save", async () => {
    const { bridge, user } = await renderApp(project, (b) => (b.changedLateSoAskFirst = [changedLate]));
    await user.keyboard(NEW);
    await fromDemo(user);
    await answer(user, "Save");

    await waitFor(() => expect(bridge.demoCalls).toBe(2));
    await waitFor(() => expect(tempo()).toBe("110"));
    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.leavingForNewLettingUnsavedGo).toEqual([false, false]);
    expect(newDialog()).toBeNull();
  });

  it("starts from the demo already chosen after Don't Save, saving nothing", async () => {
    const { bridge, user } = await renderApp(project, (b) => (b.changedLateSoAskFirst = [changedLate]));
    await user.keyboard(NEW);
    await fromDemo(user);
    await answer(user, "Don't Save");

    await waitFor(() => expect(bridge.demoCalls).toBe(2));
    await waitFor(() => expect(tempo()).toBe("110"));
    expect(bridge.saveCalls).toEqual([]);
    expect(bridge.leavingForNewLettingUnsavedGo).toEqual([false, true]);
  });

  it("goes back to the New dialog on Cancel, making nothing", async () => {
    const { bridge, user } = await renderApp(project, (b) => (b.changedLateSoAskFirst = [changedLate]));
    await user.keyboard(NEW);
    await create(user);
    await answer(user, "Cancel");

    expect(newDialog()).not.toBeNull();
    expect(bridge.newProjectCalls).toHaveLength(1);
    expect(tempo()).toBe("133");
  });
});

describe("leaving a project with nothing unsaved", () => {
  it("asks nothing before New or Open", async () => {
    const { bridge, user } = await renderApp(project, (b) => (b.pickedInOpenPanel = waltz));
    await user.keyboard(NEW);
    expect(prompt()).toBeNull();
    expect(newDialog()).not.toBeNull();
    await user.keyboard("{Escape}");

    await user.keyboard(OPEN);
    expect(prompt()).toBeNull();
    await waitFor(() => expect(name()).toBe("Waltz"));
    expect(bridge.saveCalls).toEqual([]);
  });

  it("still asks before quitting if the core says there are changes this side has not seen yet", async () => {
    const { bridge, user } = await renderApp(project);
    await act(async () => bridge.requestQuit());
    expect(bridge.quitCalls).toBe(0);
    await answer(user, "Don't Save");
    expect(bridge.quitCalls).toBe(1);
  });
});

describe("a conversation in a never-saved project", () => {
  const QUESTION = "what is here?";
  const REPLY = "Two notes, a D and an A.";
  const conversation: SavedChatEntry[] = [
    { from: "user", text: QUESTION },
    { from: "claude", text: REPLY },
  ];
  const talkedTo = async (setUp: (bridge: ReturnType<typeof createFakeBridge>) => void = () => {}) => {
    const app = await renderApp(project, setUp, [says(REPLY)]);
    await askClaude(app.user, QUESTION, REPLY);
    return app;
  };
  const reply = () => screen.queryByText(REPLY);

  it("marks the title Edited, and New asks: Cancel leaves the conversation as it was", async () => {
    const { bridge, user } = await talkedTo();
    await untilShownAsEdited();
    expect(bridge.titles.at(-1)).toBe("Untitled — Edited");

    await user.keyboard(NEW);
    expect(prompt()!.textContent).toContain("Save changes to “Untitled”?");
    expect(newDialog()).toBeNull();
    await answer(user, "Cancel");

    expect(prompt()).toBeNull();
    expect(reply()).not.toBeNull();
    expect(shownAsEdited()).toBe(true);
    expect(bridge.saveCalls).toEqual([]);
  });

  it("asks before Open, and Don't Save opens the other project without the conversation", async () => {
    const { bridge, user } = await talkedTo((b) => (b.pickedInOpenPanel = waltz));
    await untilShownAsEdited();
    await user.keyboard(OPEN);
    expect(bridge.openCalls).toBe(0);
    await answer(user, "Don't Save");

    await waitFor(() => expect(name()).toBe("Waltz"));
    expect(reply()).toBeNull();
    expect(shownAsEdited()).toBe(false);
    expect(bridge.saveCalls).toEqual([]);
    expect(bridge.chats).toEqual({});
  });

  it("saves the project where the user says and the conversation with it, then goes ahead, on Save", async () => {
    const { bridge, user } = await talkedTo((b) => {
      b.pickedInOpenPanel = waltz;
      b.nameInSavePanel = "Sketch";
    });
    await untilShownAsEdited();
    let chatsWhenOpening: Record<string, SavedChatEntry[]> = {};
    const openProject = bridge.openProject;
    bridge.openProject = async (unsavedLetGo) => {
      chatsWhenOpening = structuredClone(bridge.chats);
      return openProject(unsavedLetGo);
    };
    await user.keyboard(OPEN);
    await answer(user, "Save");

    await waitFor(() => expect(name()).toBe("Waltz"));
    expect(bridge.saveCalls).toEqual([false]);
    expect(chatsWhenOpening).toEqual({ Sketch: conversation });
    expect(shownAsEdited()).toBe(false);
  });

  it("stays, and says why, if the conversation cannot be written after the project is saved", async () => {
    const { bridge, user } = await talkedTo((b) => (b.pickedInOpenPanel = waltz));
    await untilShownAsEdited();
    const saveChat = bridge.saveChat;
    bridge.saveChat = async (entries, lyrics, summary) => {
      if (bridge.savedAs !== null) throw "The conversation could not be saved: it could not be written: the disk is full";
      return saveChat(entries, lyrics, summary);
    };
    await user.keyboard(OPEN);
    await answer(user, "Save");

    const alert = await within(prompt()!).findByRole("alert");
    expect(alert.textContent).toContain("the disk is full");
    expect(bridge.openCalls).toBe(0);
    expect(reply()).not.toBeNull();
    await answer(user, "Don't Save");
    await waitFor(() => expect(name()).toBe("Waltz"));
  });

  it("asks when Quit is chosen or the window is closed, and Don't Save quits writing nothing", async () => {
    const { bridge, user } = await talkedTo();
    await untilShownAsEdited();
    expect(bridge.conversationWaiting).toBe(true);
    await act(async () => bridge.requestQuit());
    expect(prompt()!.textContent).toContain("Save changes to “Untitled”?");
    expect(bridge.quitCalls).toBe(0);
    await answer(user, "Don't Save");

    expect(bridge.quitCalls).toBe(1);
    expect(bridge.saveCalls).toEqual([]);
    expect(bridge.chats).toEqual({});
  });

  it("saves the project where the user says and the conversation with it, then quits, on Save", async () => {
    const { bridge, user } = await talkedTo((b) => (b.nameInSavePanel = "Sketch"));
    await untilShownAsEdited();
    let chatsWhenQuitting: Record<string, SavedChatEntry[]> = {};
    const quitIfSaved = bridge.quitIfSaved;
    bridge.quitIfSaved = async () => {
      chatsWhenQuitting = structuredClone(bridge.chats);
      return quitIfSaved();
    };
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");

    await waitFor(() => expect(bridge.quitCalls).toBe(1));
    expect(bridge.saveCalls).toEqual([false]);
    expect(chatsWhenQuitting).toEqual({ Sketch: conversation });
    expect(bridge.conversationWaiting).toBe(false);
  });

  it("no longer counts after Clear chat: the marker goes, New asks nothing, and quitting has nothing to ask about", async () => {
    const { bridge, user } = await talkedTo();
    await untilShownAsEdited();
    await chooseFromChatMenu(user, "Clear chat");
    await user.click(within(screen.getByRole("alertdialog", { name: "Clear chat" })).getByRole("button", { name: "Clear" }));

    await waitFor(() => expect(shownAsEdited()).toBe(false));
    expect(bridge.titles.at(-1)).toBe("Untitled");
    expect(bridge.chatSaves.at(-1)).toEqual([]);
    expect(bridge.conversationWaiting).toBe(false);
    await user.keyboard(NEW);
    expect(prompt()).toBeNull();
    expect(newDialog()).not.toBeNull();
  });

  it("sends the cleared conversation even when Clear chat comes before the question's save is answered", async () => {
    const answers: (() => void)[] = [];
    const { bridge, user } = await renderApp(project, () => {}, [says(REPLY)]);
    const saveChat = bridge.saveChat;
    bridge.saveChat = (entries, lyrics, summary) =>
      new Promise<ChatSaved>((resolve) => answers.push(() => void saveChat(entries, lyrics, summary).then(resolve)));
    await askClaude(user, QUESTION, REPLY);
    await chooseFromChatMenu(user, "Clear chat");
    await user.click(within(screen.getByRole("alertdialog", { name: "Clear chat" })).getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(reply()).toBeNull());

    await act(async () => answers.splice(0).forEach((release) => release()));
    await act(async () => answers.splice(0).forEach((release) => release()));
    expect(bridge.chatSaves.at(-1)).toEqual([]);
    expect(bridge.conversationWaiting).toBe(false);
  });

  it("is not unsaved work in a saved project, which saves its conversation as it goes", async () => {
    const { bridge, user } = await talkedTo((b) => {
      b.savedAs = "Song";
      b.pickedInOpenPanel = waltz;
    });
    await waitFor(() => expect(bridge.chats.Song).toEqual(conversation));
    expect(shownAsEdited()).toBe(false);

    await user.keyboard(NEW);
    expect(prompt()).toBeNull();
    await user.keyboard("{Escape}");
    await user.keyboard(OPEN);
    expect(prompt()).toBeNull();
    await waitFor(() => expect(name()).toBe("Waltz"));
  });

  it("does not mark the next project when the old conversation's save is answered after it opened", async () => {
    const answers: (() => void)[] = [];
    const { bridge, user } = await renderApp(project, () => {}, [says(REPLY)]);
    const saveChat = bridge.saveChat;
    bridge.saveChat = (entries, lyrics, summary) =>
      new Promise<ChatSaved>((resolve) => answers.push(() => void saveChat(entries, lyrics, summary).then(resolve)));
    await askClaude(user, QUESTION, REPLY);
    await user.keyboard(NEW);
    await user.click(within(newDialog()!).getByRole("button", { name: "Create" }));
    await waitFor(() => expect(reply()).toBeNull());

    await act(async () => answers.forEach((release) => release()));
    expect(answers.length).toBeGreaterThan(0);
    expect(shownAsEdited()).toBe(false);
  });
});

describe("launching", () => {
  it("says so when the last project could not be reopened", async () => {
    const why = "Could not reopen “Song”: it is no longer at /Music/SAW/Song.saw. A new project was started instead.";
    const { user } = await renderApp(project, (b) => (b.notReopened = why));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain(why);
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("Save from the prompt in a saved project with unsaved music", () => {
  const SAVED_AS = "Song";
  const EARLIER: SavedChatEntry[] = [{ from: "user", text: "an earlier question" }];
  const QUESTION = "what is here?";
  const REPLY = "Two notes, a D and an A.";
  const conversation: SavedChatEntry[] = [...EARLIER, { from: "user", text: QUESTION }, { from: "claude", text: REPLY }];
  const lateEdit: ProjectView = { ...project, unsaved: true, tempoBpm: 130 };

  const talkedTo = async () => {
    const app = await renderApp(edited, (b) => {
      b.savedAs = SAVED_AS;
      b.chats[SAVED_AS] = EARLIER;
    }, [says(REPLY)]);
    await askClaude(app.user, QUESTION, REPLY);
    await waitFor(() => expect(app.bridge.chatSaves.at(-1)).toEqual(conversation));
    expect(app.bridge.chats[SAVED_AS]).toEqual(EARLIER);
    return app;
  };

  const editedJustAfterTheFirstSave = (bridge: ReturnType<typeof createFakeBridge>) => {
    const saveProject = bridge.saveProject;
    let saves = 0;
    bridge.saveProject = async (saveAs) => {
      const saved = await saveProject(saveAs);
      saves += 1;
      if (saves === 1) {
        bridge.getProject = async () => lateEdit;
        bridge.musicUnsaved = (await bridge.getProject()).unsaved;
      }
      return saved;
    };
  };

  it("saves both and quits at once when nothing changes while it saves", async () => {
    const { bridge, user } = await talkedTo();
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");

    await waitFor(() => expect(bridge.quitCalls).toBe(1));
    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.chats[SAVED_AS]).toEqual(conversation);
  });

  it("stays, says to save again, and keeps the title Edited when the music is edited between its save and the conversation's", async () => {
    const { bridge, user } = await talkedTo();
    editedJustAfterTheFirstSave(bridge);
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");

    const alert = await within(prompt()!).findByRole("alert");
    expect(alert.textContent).toBe("Something changed while saving. Save again.");
    expect(bridge.quitCalls).toBe(0);
    await untilShownAsEdited();
    await waitFor(() => expect(tempo()).toBe("130"));
    expect(bridge.chats[SAVED_AS]).toEqual(EARLIER);

    await answer(user, "Save");
    await waitFor(() => expect(bridge.quitCalls).toBe(1));
    expect(bridge.saveCalls).toEqual([false, false]);
    expect(bridge.chats[SAVED_AS]).toEqual(conversation);
  });

  const editedJustAfterTheConversationIsWritten = (bridge: ReturnType<typeof createFakeBridge>) => {
    const saveChat = bridge.saveChat;
    let edited = false;
    bridge.saveChat = async (...args) => {
      const saved = await saveChat(...args);
      if (saved === "written" && !edited) {
        edited = true;
        bridge.getProject = async () => lateEdit;
        bridge.musicUnsaved = true;
      }
      return saved;
    };
  };

  it("stays and says to save again when the music is edited after the conversation is written, before the quit", async () => {
    const { bridge, user } = await talkedTo();
    editedJustAfterTheConversationIsWritten(bridge);
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");

    const alert = await within(prompt()!).findByRole("alert");
    expect(alert.textContent).toBe("Something changed while saving. Save again.");
    expect(bridge.quitCalls).toBe(0);
    await untilShownAsEdited();
    await waitFor(() => expect(tempo()).toBe("130"));

    await answer(user, "Save");
    await waitFor(() => expect(bridge.quitCalls).toBe(1));
    expect(bridge.saveCalls).toEqual([false, false]);
  });

  it("stays and says to save again when the edit lands as the quit is asked for, after the page last looked", async () => {
    const { bridge, user } = await talkedTo();
    const musicUnsavedNow = bridge.musicUnsavedNow;
    bridge.musicUnsavedNow = async () => {
      const unsaved = await musicUnsavedNow();
      bridge.getProject = async () => lateEdit;
      bridge.musicUnsaved = true;
      return unsaved;
    };
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");

    const alert = await within(prompt()!).findByRole("alert");
    expect(alert.textContent).toBe("Something changed while saving. Save again.");
    expect([bridge.quitCalls, bridge.refusedQuits]).toEqual([0, 1]);
    await untilShownAsEdited();
    expect(bridge.chats[SAVED_AS]).toEqual(conversation);
  });

  it("stays and says to save again when it cannot tell whether the music is still saved", async () => {
    const { bridge, user } = await talkedTo();
    bridge.musicUnsavedNow = async () => {
      throw "the session's lock is poisoned";
    };
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");

    const alert = await within(prompt()!).findByRole("alert");
    expect(alert.textContent).toBe("Something changed while saving. Save again.");
    expect([bridge.quitCalls, bridge.refusedQuits]).toEqual([0, 0]);
  });

  it("does not open another project when the music is edited after the conversation is written", async () => {
    const { bridge, user } = await talkedTo();
    bridge.pickedInOpenPanel = waltz;
    editedJustAfterTheConversationIsWritten(bridge);
    await user.keyboard(OPEN);
    await answer(user, "Save");

    const alert = await within(prompt()!).findByRole("alert");
    expect(alert.textContent).toBe("Something changed while saving. Save again.");
    expect(bridge.openCalls).toBe(0);
    expect(name()).toBe(SAVED_AS);
  });

  it("stays and says to save again when the music is edited while the project itself is saved", async () => {
    const { bridge, user } = await talkedTo();
    bridge.afterSave = lateEdit;
    await act(async () => bridge.requestQuit());
    await answer(user, "Save");

    const alert = await within(prompt()!).findByRole("alert");
    expect(alert.textContent).toBe("Something changed while saving. Save again.");
    expect(bridge.quitCalls).toBe(0);
    expect(shownAsEdited()).toBe(true);
  });
});
