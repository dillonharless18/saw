import { describe, expect, it } from "vitest";

import type { ProposalView, SetAsideView } from "../bridge";
import {
  kindsChanged,
  NOTHING_UNCLAIMED,
  hasNoCard,
  inEffect,
  NOT_KEPT,
  outsideCardsOf,
  acceptanceStanding,
  acceptedStep,
  proposalCardState,
  savedEntry,
  standingOf,
  undoneWords,
  whatIsKeptWithTheChat,
  whenToWrite,
  withOutsideWork,
  writtenButNotCarded,
  type Entry,
  type SettingsChange,
  type Standing,
} from "./entries";
import { claimCards } from "./cardKinds";

const longer: SettingsChange = { step: 3, changes: ["Length 4 → 8 bars"] };
const open = { id: 7, notApplied: null } as ProposalView;

describe("which cards a message carries", () => {
  it("leaves the cards for Claude's reply when the user speaks", () => {
    const unclaimed = { proposal: { id: 7 }, settings: [longer], lyrics: [], lineOffers: [], questions: [], lookedAt: [], remembered: [], coloursCards: [], checklist: null, exported: [] };
    expect(claimCards("user", unclaimed, new Set())).toStrictEqual({ cards: {}, left: unclaimed });
  });

  it("gives the first message after Claude wrote notes or changed settings the cards for them", () => {
    expect(claimCards("claude", { proposal: { id: 7 }, settings: [longer], lyrics: [], lineOffers: [], questions: [], lookedAt: [], remembered: [], coloursCards: [], checklist: null, exported: [] }, new Set())).toEqual({
      cards: { proposal: { id: 7 }, settings: [longer] },
      left: NOTHING_UNCLAIMED,
    });
  });

  it("gives a notice the cards too, as under a stopped reply", () => {
    expect(claimCards("notice", { proposal: { id: 7 }, settings: [], lyrics: [], lineOffers: [], questions: [], lookedAt: [], remembered: [], coloursCards: [], checklist: null, exported: [] }, new Set()).cards).toEqual({
      proposal: { id: 7 },
      settings: undefined,
    });
  });

  it("gives Claude's reply the lyrics cards it proposed while answering", () => {
    expect(claimCards("claude", { ...NOTHING_UNCLAIMED, lyrics: [3, 4] }, new Set())).toEqual({
      cards: { proposal: undefined, settings: undefined, lyrics: [3, 4] },
      left: NOTHING_UNCLAIMED,
    });
  });

  it("gives Claude's reply the question cards it asked while answering", () => {
    const card = { questions: [{ question: "Faster?", choices: [] }], answers: [{ how: "chose" as const, said: "Yes" }] };
    expect(claimCards("claude", { ...NOTHING_UNCLAIMED, questions: [card] }, new Set())).toEqual({
      cards: { proposal: undefined, settings: undefined, questions: [card] },
      left: NOTHING_UNCLAIMED,
    });
  });

  it("gives Claude's reply the pictures of the window it looked at while answering", () => {
    const window = { mediaType: "image/png" as const, data: "V0lORE9X" };
    expect(claimCards("claude", { ...NOTHING_UNCLAIMED, lookedAt: [window] }, new Set())).toEqual({
      cards: { proposal: undefined, settings: undefined, lookedAt: [window] },
      left: NOTHING_UNCLAIMED,
    });
  });

  it("gives Claude's reply the checklist it kept while answering, with a step still working shown as not started", () => {
    const checklist = { title: "Verse", steps: [{ step: "Drums", state: "done" as const }, { step: "Bass", state: "working" as const }] };
    expect(claimCards("claude", { ...NOTHING_UNCLAIMED, checklist }, new Set()).cards.checklist).toEqual({
      title: "Verse",
      steps: [{ step: "Drums", state: "done" }, { step: "Bass", state: "not_started" }],
    });
  });

  it("gives no second card to a proposal that was only added to, since it has one under an earlier message", () => {
    expect(claimCards("claude", { proposal: { id: 7 }, settings: [], lyrics: [], lineOffers: [], questions: [], lookedAt: [], remembered: [], coloursCards: [], checklist: null, exported: [] }, new Set([7]))).toEqual({
      cards: { proposal: undefined, settings: undefined },
      left: NOTHING_UNCLAIMED,
    });
  });
});

describe("what is kept with the chat", () => {
  const kept: SetAsideView = { id: 3, why: "rejected", pickedForAll: 0, variations: [{ label: "" }], tracks: [], cantBringBack: null };

  it("changes with which proposals are kept, why, and what is picked", () => {
    const now = whatIsKeptWithTheChat(null, [kept]);

    expect(whatIsKeptWithTheChat(null, [{ ...kept, why: "saved" }])).not.toBe(now);
    expect(whatIsKeptWithTheChat(null, [{ ...kept, id: 4 }])).not.toBe(now);
    expect(whatIsKeptWithTheChat(null, [{ ...kept, pickedForAll: 1 }])).not.toBe(now);
    expect(whatIsKeptWithTheChat(null, [])).not.toBe(now);
  });

  it("does not change with the rows a kept one shows now, which are worked out afresh from the project", () => {
    const counted = { trackId: 2, picked: 0, leftOut: false, name: "Synth", notes: 18, kinds: [{ kind: "removed", notes: 17 }], summary: "" };

    expect(whatIsKeptWithTheChat(null, [{ ...kept, tracks: [counted] }])).toBe(whatIsKeptWithTheChat(null, [kept]));
  });

  it("does not change with whether a kept one can come back now, which is worked out afresh", () => {
    expect(whatIsKeptWithTheChat(null, [{ ...kept, cantBringBack: "Can't bring back: the track “Bass” is gone" }])).toBe(whatIsKeptWithTheChat(null, [kept]));
  });

  it("holds the open proposal, which is saved set aside, but not what plays or a failed accept", () => {
    const open: ProposalView = { id: 5, variations: [{ label: "" }], pickedForAll: 0, tracks: [], parts: [], hearing: "proposal", notApplied: null };

    expect(whatIsKeptWithTheChat(open, [])).not.toBe(whatIsKeptWithTheChat(null, []));
    expect(whatIsKeptWithTheChat({ ...open, hearing: "original", notApplied: "the note is gone" }, [])).toBe(whatIsKeptWithTheChat(open, []));
  });
});

describe("a message as it is saved with the project", () => {
  const entry = (more: Partial<Entry>): Entry => ({ id: 1, from: "claude", text: "Done.", ...more });

  it("is who said what", () => {
    expect(savedEntry(entry({}), [], [])).toEqual({ from: "claude", text: "Done." });
  });

  it("keeps the questions Claude asked, with their answers, after its steps", () => {
    const asked = { questions: [{ question: "Faster?", choices: [] }], answers: [{ how: "wroteInstead" as const, said: "half time" }] };
    expect(savedEntry(entry({ steps: ["Asked you a question"], questions: [asked] }), [], []).steps).toEqual([
      "Asked you a question",
      'Asked you "Faster?": you wrote instead: half time',
    ]);
  });

  it("says how its proposal was accepted", () => {
    expect(savedEntry(entry({ proposal: { id: 7 } }), [{ id: 7, variation: "Busy", added: 12, step: 2, tracks: [] }], [2])).toEqual({
      from: "claude",
      text: "Done.",
      proposal: { outcome: "accepted", variation: "Busy", added: 12, undone: false, tracks: [] },
    });
  });

  it("says an accepted proposal is undone while the step that accepted it is not done", () => {
    const accepted = [{ id: 7, variation: null, added: 1, step: 2, tracks: [] }];
    expect(savedEntry(entry({ proposal: { id: 7 } }), accepted, [1]).proposal).toEqual({
      outcome: "accepted",
      variation: null,
      added: 1,
      undone: true,
      tracks: [],
    });
  });

  it("never says undone of an accepted proposal that made no step, since there was nothing to undo", () => {
    const accepted = [{ id: 7, variation: null, added: 0, step: null, tracks: [] }];
    expect(savedEntry(entry({ proposal: { id: 7 } }), accepted, []).proposal).toMatchObject({ undone: false });
  });

  it("saves a proposal not accepted, open or set aside, as set aside by its number, so it can come back after a reopen", () => {
    expect(savedEntry(entry({ proposal: { id: 7 } }), [{ id: 8, variation: null, added: 1, step: 1, tracks: [] }], []).proposal).toEqual({
      outcome: "setaside",
      id: 7,
    });
  });

  it("says of each settings change whether it has been undone", () => {
    const shorter: SettingsChange = { step: 4, changes: ["Length 8 → 4 bars"] };
    expect(savedEntry(entry({ settings: [longer, shorter] }), [], [1, 3]).settings).toEqual([
      { changes: ["Length 4 → 8 bars"], undone: false },
      { changes: ["Length 8 → 4 bars"], undone: true },
    ]);
  });

  it("keeps its fields in the order they are written to the file", () => {
    const saved = savedEntry(entry({ proposal: { id: 7 }, settings: [longer] }), [], [3]);
    expect(Object.keys(saved)).toEqual(["from", "text", "proposal", "settings"]);
  });
});

describe("where a settings card's step stands", () => {
  it("is latest when nothing has been done since, so it can be undone from the card", () => {
    expect(standingOf(3, [1, 3], null)).toBe("latest");
  });

  it("is buried under later steps while still in effect", () => {
    expect(standingOf(3, [3, 5], null)).toBe("buried");
  });

  it("is undone while a redo would bring it back", () => {
    expect(standingOf(3, [1], 3)).toBe("undone");
  });

  it("is gone once it was undone and can no longer be redone", () => {
    expect(standingOf(3, [1], null)).toBe("gone");
    expect(standingOf(3, [1], 4)).toBe("gone");
  });

  it("is in effect when latest or buried", () => {
    expect((["latest", "buried", "undone", "gone"] as const).filter(inEffect)).toEqual(["latest", "buried"]);
  });
});

describe("a proposal card's state", () => {
  const acceptedWhile = (standing: Standing) => ({ variation: null, added: 1, standing, tracks: undefined });

  it("is open while the proposal is, accepted once it is, and discarded otherwise", () => {
    expect(proposalCardState(open, undefined)).toBe("open");
    expect(proposalCardState(null, acceptedWhile("latest"))).toBe("accepted");
    expect(proposalCardState(null, acceptedWhile("buried"))).toBe("accepted");
    expect(proposalCardState(null, undefined)).toBe("discarded");
  });

  it("could not be applied while the open proposal says why", () => {
    expect(proposalCardState({ ...open, notApplied: "no note 4 in clip 2" }, undefined)).toBe("not-applied");
  });

  it("is undone while the acceptance is undone, whether or not it can be redone", () => {
    expect(proposalCardState(null, acceptedWhile("undone"))).toBe("undone");
    expect(proposalCardState(null, acceptedWhile("gone"))).toBe("undone");
  });

  it("is brought back once brought back, set aside while kept, and discarded otherwise, once it is closed", () => {
    const kept = { id: 7 } as SetAsideView;
    expect(proposalCardState(null, undefined, { kept, broughtBack: true, seen: undefined })).toBe("broughtBack");
    expect(proposalCardState(null, undefined, { kept: undefined, broughtBack: true, seen: undefined })).toBe("broughtBack");
    expect(proposalCardState(null, undefined, { kept, broughtBack: false, seen: undefined })).toBe("setAside");
    expect(proposalCardState(null, undefined, NOT_KEPT)).toBe("discarded");
  });

  it("is open, or accepted or undone, whatever is kept or brought back", () => {
    const closed = { kept: { id: 7 } as SetAsideView, broughtBack: true, seen: undefined };
    expect(proposalCardState(open, undefined, closed)).toBe("open");
    expect(proposalCardState({ ...open, notApplied: "no note 4 in clip 2" }, undefined, closed)).toBe("not-applied");
    expect(proposalCardState(null, acceptedWhile("latest"), closed)).toBe("accepted");
    expect(proposalCardState(null, acceptedWhile("gone"), closed)).toBe("undone");
  });
});

describe("the step an accept made", () => {
  it("is the newest done step, when the accept added it", () => {
    expect(acceptedStep(3, [1, 3, 4])).toBe(4);
    expect(acceptedStep(undefined, [1])).toBe(1);
  });

  it("is none when the accept changed nothing, so made no step", () => {
    expect(acceptedStep(3, [1, 3])).toBeNull();
    expect(acceptedStep(undefined, [])).toBeNull();
  });
});

describe("where an acceptance stands", () => {
  it("is where its step stands", () => {
    expect(acceptanceStanding(2, [1, 2], null)).toBe("latest");
    expect(acceptanceStanding(2, [2, 3], null)).toBe("buried");
    expect(acceptanceStanding(2, [1], 2)).toBe("undone");
    expect(acceptanceStanding(2, [4], null)).toBe("gone");
  });

  it("is in effect for good when the accept made no step", () => {
    expect(acceptanceStanding(null, [], 2)).toBe("buried");
  });
});

describe("what an undone card says", () => {
  it("says how to bring it back while it can be redone, and only Undone once it cannot", () => {
    expect(undoneWords("undone")).toBe("Undone · ⇧⌘Z brings it back");
    expect(undoneWords("gone")).toBe("Undone");
  });

  it("says nothing while the change is in effect", () => {
    expect(undoneWords("latest")).toBeNull();
    expect(undoneWords("buried")).toBeNull();
  });
});

describe("where an open proposal is answered", () => {
  it("needs a place of its own when no message carries its card, as after Clear chat", () => {
    const carrying: Entry = { id: 1, from: "claude", text: "Here.", proposal: { id: 7 } };
    expect(hasNoCard(open, [])).toBe(true);
    expect(hasNoCard(open, [carrying])).toBe(false);
  });

  it("is under the reply being written once Claude has written it and before any message carries it", () => {
    expect(writtenButNotCarded(open, { id: 7 }, new Set())).toBe(true);
    expect(writtenButNotCarded(open, { id: 7 }, new Set([7]))).toBe(false);
    expect(writtenButNotCarded(open, null, new Set())).toBe(false);
  });
});

describe("when the conversation is written to the project's folder", () => {
  it("waits until the saved one has been read, so it is never written over unread", () => {
    expect(whenToWrite(false, false, 3)).toBe("onceLoaded");
  });

  it("leaves an unreadable saved one alone until there is something to put in its place", () => {
    expect(whenToWrite(true, true, 0)).toBe("notNow");
    expect(whenToWrite(true, true, 1)).toBe("now");
  });

  it("writes once read, even when empty", () => {
    expect(whenToWrite(true, false, 0)).toBe("now");
  });
});

describe("outside work in the chat", () => {
  const nothing = { app: "Cursor", proposal: undefined, settings: [], steps: [] };
  const said: Entry = { id: 1, from: "claude", text: "Hello." };

  it("adds nothing for work with nothing to show", () => {
    expect(withOutsideWork([said], nothing, 2)).toEqual([said]);
  });

  it("names the app, and shows a mix change as a step line", () => {
    expect(withOutsideWork([said], { ...nothing, steps: ['Muted "Synth"'] }, 2)).toEqual([
      said,
      { id: 2, from: "notice", text: "From Cursor", app: "Cursor", proposal: undefined, settings: undefined, steps: ['Muted "Synth"'] },
    ]);
  });

  it("starts a new entry for a second proposal, or another app", () => {
    const first = withOutsideWork([], { ...nothing, proposal: { id: 1 } }, 1);
    const second = withOutsideWork(first, { ...nothing, proposal: { id: 2 } }, 2);
    const zeds = withOutsideWork(second, { ...nothing, app: "Zed", steps: ["x"] }, 3);

    expect(zeds.map((entry) => [entry.app, entry.proposal?.id])).toEqual([
      ["Cursor", 1],
      ["Cursor", 2],
      ["Zed", undefined],
    ]);
  });

  it("joins settings to the app's last entry, keeping its proposal", () => {
    const first = withOutsideWork([], { ...nothing, proposal: { id: 1 } }, 1);
    const joined = withOutsideWork(first, { ...nothing, settings: [{ step: 3, changes: ["Tempo 120 → 90 bpm"] }] }, 2);

    expect(joined).toHaveLength(1);
    expect(joined[0].proposal).toEqual({ id: 1 });
    expect(joined[0].settings).toEqual([{ step: 3, changes: ["Tempo 120 → 90 bpm"] }]);
  });

  it("gives a proposal no second card", () => {
    const work = { app: "Cursor", proposal: 4, settings: [], mixed: [] };
    expect(outsideCardsOf(work, new Set([4])).proposal).toBeUndefined();
    expect(outsideCardsOf(work, new Set()).proposal).toEqual({ id: 4 });
  });

  it("saves the app's name with the entry", () => {
    const entry: Entry = { id: 1, from: "notice", text: "From Cursor", app: "Cursor" };
    expect(savedEntry(entry, [], [])).toEqual({ from: "notice", text: "From Cursor", app: "Cursor" });
  });
});

describe("the kinds of change a kept proposal made, over its tracks", () => {
  it("adds up each kind across the tracks, in the order the kinds first come", () => {
    const tracks = [
      { name: "Pluck", notes: 65, kinds: [{ kind: "new", notes: 40 }, { kind: "removed", notes: 25 }] },
      { name: "Bass", notes: 3, kinds: [{ kind: "moved", notes: 1 }, { kind: "removed", notes: 2 }] },
    ];
    expect(kindsChanged(tracks)).toEqual([
      { kind: "new", notes: 40 },
      { kind: "removed", notes: 27 },
      { kind: "moved", notes: 1 },
    ]);
  });

  it("is empty for no tracks", () => {
    expect(kindsChanged([])).toEqual([]);
  });
});
