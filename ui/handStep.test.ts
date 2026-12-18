import { describe, expect, it } from "vitest";

import type { EditCommand } from "./bridge";
import { askingFirst, commandStep, inTurn, KEPT_THE_PROPOSAL, sendHandStep, type AskFirst } from "./handStep";
import { createFakeBridge, emptyProject, track } from "./testing/fakeBridge";

const twoTracks = { ...emptyProject, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] };
const tempo: EditCommand = { type: "setTempo", bpm: 96 };
const length: EditCommand = { type: "setLength", bars: 12 };

describe("a hand step leaves the page through the bridge call its path has always made", () => {
  it("sends one command through applyCommand, and answers with the bridge's answer", async () => {
    const bridge = createFakeBridge(twoTracks);
    const answer = { project: { ...twoTracks, tempoBpm: 96 }, notes: [] };
    bridge.respond = () => answer;

    const made = await sendHandStep(bridge, commandStep(tempo));

    expect(bridge.commands).toEqual([tempo]);
    expect(bridge.batches).toEqual([]);
    expect(made).toBe(answer);
  });

  it("sends a batch through applyCommands as one edit, even a batch of one", async () => {
    const bridge = createFakeBridge(twoTracks);

    await sendHandStep(bridge, { type: "commands", commands: [tempo, length] });
    await sendHandStep(bridge, { type: "commands", commands: [length] });

    expect(bridge.batches).toEqual([[tempo, length], [length]]);
    expect(bridge.commands).toEqual([]);
  });

  it("sends undo and redo as undo and redo", async () => {
    const bridge = createFakeBridge(twoTracks);

    await sendHandStep(bridge, { type: "undo" });
    await sendHandStep(bridge, { type: "redo" });
    await sendHandStep(bridge, { type: "redo" });

    expect(bridge.undoCalls).toBe(1);
    expect(bridge.redoCalls).toBe(2);
  });

  it("sends a card's Undo as an undo of that step", async () => {
    const bridge = createFakeBridge(twoTracks);
    const answer = { project: twoTracks, notes: [], undone: true };
    bridge.respondStepUndo = () => answer;

    const made = await sendHandStep(bridge, { type: "undoStep", step: 7 });

    expect(bridge.stepUndoCalls).toEqual([7]);
    expect(made).toBe(answer);
  });

  it("sends adding and duplicating a track as the shell's own calls, which name the new track", async () => {
    const bridge = createFakeBridge(twoTracks);

    await sendHandStep(bridge, { type: "addTrack", sound: "bass" });
    await sendHandStep(bridge, { type: "duplicateTrack", trackId: 2 });

    expect(bridge.addTrackSounds).toEqual(["bass"]);
    expect(bridge.duplicateCalls).toEqual([2]);
  });
});

const addNote: EditCommand = { type: "addNote", trackId: 1, pitch: 60, startTick: 0, durationTicks: 240, velocity: 100 };

function userWho(answers: "discards" | "cancels", { proposalOpen = true, askingIsOn = true } = {}) {
  const asked: true[] = [];
  const ask: AskFirst = {
    askingIsOn: () => askingIsOn,
    openProposal: () => (proposalOpen ? 1 : null),
    toDiscard: async () => {
      asked.push(true);
      return answers === "discards";
    },
  };
  return { ask, asked };
}

describe("a hand step with a proposal open asks first, when the core says it would set the proposal aside", () => {
  it("asks neither the core nor the user with no proposal open, and sends the step", async () => {
    const bridge = createFakeBridge(twoTracks);
    const { ask, asked } = userWho("cancels", { proposalOpen: false });

    await askingFirst(bridge, ask)(commandStep(addNote));

    expect(bridge.wouldSetAsideCalls).toEqual([]);
    expect(asked).toEqual([]);
    expect(bridge.commands).toEqual([addNote]);
  });

  it("asks neither the core nor the user with asking turned off, and sends the step", async () => {
    const bridge = createFakeBridge(twoTracks);
    const { ask, asked } = userWho("cancels", { askingIsOn: false });

    await askingFirst(bridge, ask)(commandStep(addNote));

    expect(bridge.wouldSetAsideCalls).toEqual([]);
    expect(asked).toEqual([]);
    expect(bridge.commands).toEqual([addNote]);
  });

  it("asks the core about the step, and on its yes asks the user; Discard proposal sends the step", async () => {
    const bridge = createFakeBridge(twoTracks);
    const answer = { project: twoTracks, notes: [] };
    bridge.respond = () => answer;
    const { ask, asked } = userWho("discards");

    const made = await askingFirst(bridge, ask)(commandStep(addNote));

    expect(bridge.wouldSetAsideCalls).toEqual([commandStep(addNote)]);
    expect(asked).toEqual([true]);
    expect(bridge.commands).toEqual([addNote]);
    expect(made).toBe(answer);
  });

  it("sends nothing on Cancel, and says so by KEPT_THE_PROPOSAL", async () => {
    const bridge = createFakeBridge(twoTracks);
    const { ask } = userWho("cancels");

    await expect(askingFirst(bridge, ask)({ type: "undo" })).rejects.toBe(KEPT_THE_PROPOSAL);

    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "undo" }]);
    expect(bridge.undoCalls).toBe(0);
  });

  it("asks the user nothing when the core says the step keeps the proposal open", async () => {
    const bridge = createFakeBridge(twoTracks);
    bridge.respondWouldSetAside = () => false;
    const { ask, asked } = userWho("cancels");

    await askingFirst(bridge, ask)(commandStep(tempo));

    expect(asked).toEqual([]);
    expect(bridge.commands).toEqual([tempo]);
  });

  it("sends nothing when the core cannot be asked, and passes its failure on", async () => {
    const bridge = createFakeBridge(twoTracks);
    bridge.respondWouldSetAside = () => {
      throw "the session could not be locked";
    };
    const { ask, asked } = userWho("discards");

    await expect(askingFirst(bridge, ask)(commandStep(addNote))).rejects.toBe("the session could not be locked");

    expect(asked).toEqual([]);
    expect(bridge.commands).toEqual([]);
  });
});

function userWhoDiscardsWhile(openProposals: (number | null)[]) {
  const asked: (number | null)[] = [];
  let open = openProposals[0];
  const ask: AskFirst = {
    askingIsOn: () => true,
    openProposal: () => open,
    toDiscard: async () => {
      asked.push(open);
      if (asked.length < openProposals.length) open = openProposals[asked.length];
      return true;
    },
  };
  return { ask, asked };
}

describe("a proposal that changes while the user is asked is not the one their answer discards", () => {
  it("asks again about the new proposal when Claude replaces it while the prompt is up, and sends the step on that answer", async () => {
    const bridge = createFakeBridge(twoTracks);
    const { ask, asked } = userWhoDiscardsWhile([1, 2]);

    await askingFirst(bridge, ask)(commandStep(addNote));

    expect(asked).toEqual([1, 2]);
    expect(bridge.wouldSetAsideCalls).toEqual([commandStep(addNote), commandStep(addNote)]);
    expect(bridge.commands).toEqual([addNote]);
  });

  it("sends nothing on the first answer about a proposal that was replaced", async () => {
    const bridge = createFakeBridge(twoTracks);
    let commandsWhenAskedAgain: EditCommand[] | undefined;
    let open: number | null = 1;
    const ask: AskFirst = {
      askingIsOn: () => true,
      openProposal: () => open,
      toDiscard: async () => {
        if (open === 2) {
          commandsWhenAskedAgain = [...bridge.commands];
          return false;
        }
        open = 2;
        return true;
      },
    };

    await expect(askingFirst(bridge, ask)(commandStep(addNote))).rejects.toBe(KEPT_THE_PROPOSAL);

    expect(commandsWhenAskedAgain).toEqual([]);
    expect(bridge.commands).toEqual([]);
  });

  it("sends the step without asking again when the proposal closed while the prompt was up", async () => {
    const bridge = createFakeBridge(twoTracks);
    const { ask, asked } = userWhoDiscardsWhile([1, null]);

    await askingFirst(bridge, ask)(commandStep(addNote));

    expect(asked).toEqual([1]);
    expect(bridge.wouldSetAsideCalls).toEqual([commandStep(addNote)]);
    expect(bridge.commands).toEqual([addNote]);
  });

  it("asks the core again, and the user once, about a proposal that changed while the core was being asked", async () => {
    const bridge = createFakeBridge(twoTracks);
    let open: number | null = 1;
    bridge.respondWouldSetAside = () => {
      open = 2;
      return true;
    };
    const asked: (number | null)[] = [];
    const ask: AskFirst = {
      askingIsOn: () => true,
      openProposal: () => open,
      toDiscard: async () => {
        asked.push(open);
        return true;
      },
    };

    await askingFirst(bridge, ask)(commandStep(addNote));

    expect(asked).toEqual([2]);
    expect(bridge.wouldSetAsideCalls).toEqual([commandStep(addNote), commandStep(addNote)]);
    expect(bridge.commands).toEqual([addNote]);
  });

  it("asks the core again about a proposal that opened while the core said the step keeps none aside", async () => {
    const bridge = createFakeBridge(twoTracks);
    let open: number | null = 1;
    const answers = [false, true];
    bridge.respondWouldSetAside = () => {
      open = 2;
      return answers.shift() ?? true;
    };
    const asked: (number | null)[] = [];
    const ask: AskFirst = {
      askingIsOn: () => true,
      openProposal: () => open,
      toDiscard: async () => {
        asked.push(open);
        return false;
      },
    };

    await expect(askingFirst(bridge, ask)(commandStep(addNote))).rejects.toBe(KEPT_THE_PROPOSAL);

    expect(asked).toEqual([2]);
    expect(bridge.commands).toEqual([]);
  });

  it("sends the step without asking again when the user turned asking off with their Discard, even if the proposal was replaced", async () => {
    const bridge = createFakeBridge(twoTracks);
    let open: number | null = 1;
    let asking = true;
    const ask: AskFirst = {
      askingIsOn: () => asking,
      openProposal: () => open,
      toDiscard: async () => {
        open = 2;
        asking = false;
        return true;
      },
    };

    await askingFirst(bridge, ask)(commandStep(addNote));

    expect(bridge.wouldSetAsideCalls).toEqual([commandStep(addNote)]);
    expect(bridge.commands).toEqual([addNote]);
  });
});

const pageSources = import.meta.glob<string>(
  ["./**/*.{ts,tsx}", "!./**/*.test.{ts,tsx}", "!./testing/**", "!./node_modules/**"],
  { query: "?raw", import: "default", eager: true },
);
const CALLS_THAT_CHANGE_THE_HISTORY = /\.(applyCommands?|undo|redo|undoStep|addTrack|duplicateTrack)\b/;
const THE_GATE_AND_THE_BRIDGE = ["./handStep.ts", "./bridge.ts"];

describe("one gate for every hand change", () => {
  it("reads the page's own sources", () => {
    expect(Object.keys(pageSources)).toEqual(expect.arrayContaining(["./App.tsx", ...THE_GATE_AND_THE_BRIDGE]));
  });

  it("leaves no code in the page but the gate calling the bridge for a change to the history", () => {
    const callers = Object.entries(pageSources)
      .filter(([path, source]) => !THE_GATE_AND_THE_BRIDGE.includes(path) && CALLS_THAT_CHANGE_THE_HISTORY.test(source))
      .map(([path]) => path);

    expect(callers).toEqual([]);
  });
});

describe("hand steps leave in turn", () => {
  const held = () => {
    let letGo = (_: string) => {};
    let refuse = (_: Error) => {};
    const answer = new Promise<string>((resolve, reject) => {
      letGo = resolve;
      refuse = reject;
    });
    return { answer, letGo, refuse };
  };

  it("sends a step only once the one before it has answered, so the engine takes them in the order made", async () => {
    const first = held();
    const sent: string[] = [];
    const send = inTurn((step: string) => {
      sent.push(step);
      return step === "undo" ? first.answer : Promise.resolve(step);
    });

    const undone = send("undo");
    const redone = send("redo");
    await Promise.resolve();
    expect(sent).toEqual(["undo"]);

    first.letGo("undone");
    expect(await undone).toBe("undone");
    expect(await redone).toBe("redo");
    expect(sent).toEqual(["undo", "redo"]);
  });

  it("sends a step at once when none is waiting for its answer", () => {
    const sent: string[] = [];
    const send = inTurn((step: string) => {
      sent.push(step);
      return Promise.resolve(step);
    });

    void send("undo");

    expect(sent).toEqual(["undo"]);
  });

  it("still sends the next step after one is refused", async () => {
    const first = held();
    const send = inTurn((step: string) => (step === "bad" ? first.answer : Promise.resolve(step)));

    const refused = send("bad");
    const next = send("good");
    first.refuse(new Error("no"));

    await expect(refused).rejects.toThrow("no");
    expect(await next).toBe("good");
  });
});
