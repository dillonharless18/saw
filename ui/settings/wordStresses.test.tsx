import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { createFakeBridge } from "../testing/fakeBridge";
import { project } from "../testing/rollFixture";
import { WordStressesPane } from "./WordStressesPane";

afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

function renderPane(kept: Record<string, Record<string, string>> = {}, setUp: (bridge: Fake) => void = () => undefined) {
  const bridge = createFakeBridge(project);
  bridge.wordStresses = kept;
  setUp(bridge);
  render(<WordStressesPane bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const english = () => screen.getByRole("region", { name: "English word stresses" });
const spanish = () => screen.getByRole("region", { name: "Spanish word stresses" });

const rowsOf = (list: HTMLElement) => within(list).queryAllByRole("listitem").map((row) => row.textContent);

async function typeInto(user: ReturnType<typeof userEvent.setup>, field: HTMLElement, text: string) {
  await user.clear(field);
  await user.type(field, text);
}

async function add(user: ReturnType<typeof userEvent.setup>, word: string, stresses: string) {
  await typeInto(user, within(english()).getByRole("textbox", { name: "English word to add" }), word);
  await typeInto(user, within(english()).getByRole("textbox", { name: "Stress of the English word to add" }), stresses);
  await user.click(within(english()).getByRole("button", { name: "Add" }));
}

describe("Settings' Word Stresses pane", () => {
  it("has one list per language, each saying when nothing is kept yet", async () => {
    renderPane();

    expect(await within(english()).findByText("Nothing yet.")).toBeTruthy();
    expect(within(spanish()).getByText("Nothing yet.")).toBeTruthy();
    expect(within(english()).queryByRole("button", { name: /Clear/ })).toBeNull();
  });

  it("shows each kept word with its stress in plain words, in its language's list", async () => {
    renderPane({ en: { gonna: "10", glimmerous: "100", yeah: "1" }, es: { vamo: "10" } });

    expect(await within(english()).findByText("3 words")).toBeTruthy();
    expect(rowsOf(english())).toEqual(["glimmerousSTRONG · weak · weakChangeRemove…", "gonnaSTRONG · weakChangeRemove…", "yeahSTRONGChangeRemove…"]);
    expect(rowsOf(spanish())).toEqual(["vamoSTRONG · weakChangeRemove…"]);
  });

  it("changes a word's stress", async () => {
    const { bridge, user } = renderPane({ en: { gonna: "10" } });
    await user.click(await within(english()).findByRole("button", { name: 'Change the stress of "gonna"' }));

    await typeInto(user, within(english()).getByRole("textbox", { name: 'Stress of "gonna"' }), "01");
    await user.click(within(english()).getByRole("button", { name: "Save" }));

    expect(bridge.changeWordStressesCalls).toEqual([{ language: "en", change: { action: "set", word: "gonna", stresses: "01" } }]);
    await waitFor(() => expect(rowsOf(english())).toEqual(["gonnaweak · STRONGChangeRemove…"]));
  });

  it("asks before removing a word, naming it, with the keyboard on Keep it, so Return keeps it and gives the keyboard back", async () => {
    const { bridge, user } = renderPane({ en: { gonna: "10", yeah: "1" } });
    const remove = await within(english()).findByRole("button", { name: 'Remove "gonna"…' });

    await user.click(remove);

    const question = within(english()).getByRole("group", { name: 'Remove "gonna"?' });
    expect(question.textContent).toContain('Remove "gonna" from the English list? Lyric checks will ask Claude about it again.');
    expect(document.activeElement).toBe(within(question).getByRole("button", { name: "Keep it" }));
    await user.keyboard("{Enter}");
    expect(bridge.changeWordStressesCalls).toEqual([]);
    expect(rowsOf(english())).toEqual(["gonnaSTRONG · weakChangeRemove…", "yeahSTRONGChangeRemove…"]);
    expect(document.activeElement).toBe(within(english()).getByRole("button", { name: 'Remove "gonna"…' }));
  });

  it("removes a word once asked", async () => {
    const { bridge, user } = renderPane({ en: { gonna: "10", yeah: "1" } });

    await user.click(await within(english()).findByRole("button", { name: 'Remove "gonna"…' }));
    await user.click(within(english()).getByRole("button", { name: "Remove" }));

    expect(bridge.changeWordStressesCalls).toEqual([{ language: "en", change: { action: "remove", word: "gonna" } }]);
    await waitFor(() => expect(rowsOf(english())).toEqual(["yeahSTRONGChangeRemove…"]));
  });

  it("adds a word Claude never answered, in lowercase, and empties the fields", async () => {
    const { bridge, user } = renderPane();
    await within(english()).findByText("Nothing yet.");

    await add(user, "Hello", "01");

    expect(bridge.changeWordStressesCalls).toEqual([{ language: "en", change: { action: "set", word: "hello", stresses: "01" } }]);
    await waitFor(() => expect(rowsOf(english())).toEqual(["helloweak · STRONGChangeRemove…"]));
    expect(within(english()).getByRole("textbox", { name: "English word to add" })).toHaveProperty("value", "");
  });

  it("refuses in the page what it can tell is wrong, saying why, and sends nothing", async () => {
    const { bridge, user } = renderPane();
    await within(english()).findByText("Nothing yet.");

    await add(user, "gonna", "13");

    expect(within(english()).getByRole("alert").textContent).toBe('Not changed: "13" is not a stress: type a digit per syllable, 1 strong, 2 a bit hard, 0 weak.');
    expect(bridge.changeWordStressesCalls).toEqual([]);
    expect(within(english()).getByRole("textbox", { name: "Stress of the English word to add" })).toHaveProperty("value", "13");
  });

  it("refuses a change to the stress in the page too", async () => {
    const { bridge, user } = renderPane({ en: { gonna: "10" } });
    await user.click(await within(english()).findByRole("button", { name: 'Change the stress of "gonna"' }));

    await typeInto(user, within(english()).getByRole("textbox", { name: 'Stress of "gonna"' }), "1x");
    await user.click(within(english()).getByRole("button", { name: "Save" }));

    expect(within(english()).getByRole("alert").textContent).toBe('Not changed: "1x" is not a stress: type a digit per syllable, 1 strong, 2 a bit hard, 0 weak.');
    expect(bridge.changeWordStressesCalls).toEqual([]);
  });

  it("shows SAW's own refusal, saying why, and keeps the list as it was", async () => {
    const { user } = renderPane({ en: { gonna: "10" } }, (bridge) => {
      bridge.wordStressChangeRefused = "the list already holds 5,000 words, the most it keeps: remove some first";
    });
    await within(english()).findByText("1 word");

    await add(user, "hello", "01");

    expect((await within(english()).findByRole("alert")).textContent).toBe("Not changed: the list already holds 5,000 words, the most it keeps: remove some first.");
    expect(rowsOf(english())).toEqual(["gonnaSTRONG · weakChangeRemove…"]);
  });

  it("says what is wrong with a list SAW can't read", async () => {
    renderPane({}, (bridge) => {
      bridge.wordStressListTrouble = { cause: "damaged", why: "the file is damaged, or is not one SAW made", file: "/x/word-stresses.json", inFinder: "/x" };
    });

    expect((await within(english()).findByRole("alert")).textContent).toBe("the file is damaged, or is not one SAW made");
  });

  it("asks before clearing a language's list, with the keyboard on Cancel, and Cancel keeps every word", async () => {
    const { bridge, user } = renderPane({ en: { gonna: "10", yeah: "1" }, es: { vamo: "10" } });
    await user.click(await within(english()).findByRole("button", { name: "Clear English List…" }));

    const question = within(english()).getByRole("group", { name: "Clear the English list" });
    expect(question.textContent).toContain("Clear all 2 words from the English list? Lyric checks will ask Claude about them again. This cannot be undone.");
    expect(document.activeElement).toBe(within(question).getByRole("button", { name: "Cancel" }));

    await user.keyboard("{Enter}");

    expect(bridge.changeWordStressesCalls).toEqual([]);
    expect(rowsOf(english())).toHaveLength(2);
    expect(document.activeElement).toBe(within(english()).getByRole("button", { name: "Clear English List…" }));
  });

  it("clears only that language's list once asked", async () => {
    const { bridge, user } = renderPane({ en: { gonna: "10", yeah: "1" }, es: { vamo: "10" } });
    await user.click(await within(english()).findByRole("button", { name: "Clear English List…" }));

    await user.click(within(english()).getByRole("button", { name: "Clear" }));

    expect(bridge.changeWordStressesCalls).toEqual([{ language: "en", change: { action: "clear" } }]);
    expect(await within(english()).findByText("Nothing yet.")).toBeTruthy();
    expect(rowsOf(spanish())).toEqual(["vamoSTRONG · weakChangeRemove…"]);
  });
});

describe("the Word Stresses page's look", () => {
  it("is a list you keep, so its fields are SAW's text fields", async () => {
    renderPane({ en: { gonna: "10" } });

    const field = await within(english()).findByRole("textbox", { name: "English word to add" });
    expect(field.closest(".settings-kept")).toBe(english());
  });

  it("puts the clear question above its buttons, with room between them all", async () => {
    const { user } = renderPane({ en: { gonna: "10" } });
    await user.click(await within(english()).findByRole("button", { name: "Clear English List…" }));

    const question = within(english()).getByRole("group", { name: "Clear the English list" });
    expect(question.classList).toContain("settings-asking");
    expect(question.firstElementChild?.tagName).toBe("P");
  });

  it("keeps Clear … List… as wide as its words", async () => {
    renderPane({ en: { gonna: "10" } });

    expect((await within(english()).findByRole("button", { name: "Clear English List…" })).parentElement).toBe(english());
  });
});
