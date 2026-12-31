import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { filledButtonsIn } from "../testing/filledButtons";
import { renderLoaded } from "../testing/renderLoaded";
import { createScriptedProvider } from "../testing/scriptedProvider";

afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const SWUNG = { text: "Likes swung drums", added: "2026-12-14" };
const D_MINOR = { text: "Writes in D minor", added: "2026-12-15" };

async function openClaudesMemory(setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge();
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  act(() => bridge.chooseSettingsFromMenu());
  const window = await screen.findByRole("dialog", { name: "Settings" });
  const user = userEvent.setup();
  await user.click(within(window).getByRole("tab", { name: "Claude's Memory" }));
  const list = await within(window).findByRole("region", { name: "What Claude remembers" });
  return { bridge, window, list, user };
}

const shownFacts = (list: HTMLElement) => within(list).queryAllByRole("listitem").map((item) => item.textContent);

describe("Claude: Remember My Preferences", () => {
  it("is off until the user turns it on, and turning it on is kept", async () => {
    const { bridge, window, user } = await openClaudesMemory();
    const box = await within(window).findByRole<HTMLInputElement>("checkbox", { name: "Remember My Preferences" });
    expect(box.checked).toBe(false);

    await user.click(box);

    expect(bridge.remembering).toBe(true);
    await waitFor(() => expect(box.checked).toBe(true));
  });

  it("lists every fact with the date it was added", async () => {
    const { list } = await openClaudesMemory((fake) => {
      fake.remembering = true;
      fake.preferencesKept = [SWUNG, D_MINOR];
    });

    await waitFor(() => expect(shownFacts(list)).toEqual(["Likes swung drums Added 2026-12-14EditDelete…", "Writes in D minor Added 2026-12-15EditDelete…"]));
    expect(within(list).queryByText(/Remembering is off/)).toBeNull();
  });

  it("with the switch off keeps the facts and says so, with Delete All", async () => {
    const { list } = await openClaudesMemory((fake) => {
      fake.preferencesKept = [SWUNG];
    });

    expect(await within(list).findByText("Remembering is off: Claude is sent none of these. They are kept until you delete them.")).toBeTruthy();
    expect(within(list).getByRole("button", { name: "Delete All" })).toBeTruthy();
  });

  it("turning the switch off leaves the facts as they are", async () => {
    const { bridge, window, list, user } = await openClaudesMemory((fake) => {
      fake.remembering = true;
      fake.preferencesKept = [SWUNG];
    });

    await user.click(await within(window).findByRole("checkbox", { name: "Remember My Preferences" }));

    expect(await within(list).findByText(/Remembering is off/)).toBeTruthy();
    expect(bridge.preferencesKept).toEqual([SWUNG]);
    expect(bridge.preferenceChanges).toEqual([]);
  });

  it("edits a fact in place", async () => {
    const { bridge, list, user } = await openClaudesMemory((fake) => {
      fake.remembering = true;
      fake.preferencesKept = [SWUNG, D_MINOR];
    });

    await user.click(await within(list).findByRole("button", { name: "Edit Likes swung drums" }));
    const box = within(list).getByRole("textbox", { name: "Preference" });
    await user.clear(box);
    await user.type(box, "Likes straight drums{Enter}");

    expect(bridge.preferenceChanges).toEqual([{ action: "edit", at: 0, text: "Likes straight drums" }]);
    await waitFor(() => expect(shownFacts(list)[0]).toBe("Likes straight drums Added 2026-12-14EditDelete…"));
  });

  it("leaves a fact as it was when its edit is cancelled", async () => {
    const { bridge, list, user } = await openClaudesMemory((fake) => {
      fake.preferencesKept = [SWUNG];
    });

    await user.click(await within(list).findByRole("button", { name: "Edit Likes swung drums" }));
    await user.type(within(list).getByRole("textbox", { name: "Preference" }), " a lot");
    await user.click(within(list).getByRole("button", { name: "Cancel" }));

    expect(bridge.preferenceChanges).toEqual([]);
    expect(shownFacts(list)).toEqual(["Likes swung drums Added 2026-12-14EditDelete…"]);
  });

  it("asks before deleting one fact, naming it, with the keyboard on Keep it, so Return keeps it and gives the keyboard back", async () => {
    const { bridge, list, user } = await openClaudesMemory((fake) => {
      fake.preferencesKept = [SWUNG, D_MINOR];
    });

    await user.click(await within(list).findByRole("button", { name: "Delete Likes swung drums…" }));

    const question = within(list).getByRole("group", { name: "Delete “Likes swung drums”?" });
    expect(question.textContent).toContain("Delete “Likes swung drums”? Claude forgets it, and this cannot be undone.");
    expect(document.activeElement).toBe(within(question).getByRole("button", { name: "Keep it" }));
    await user.keyboard("{Enter}");
    expect(bridge.preferenceChanges).toEqual([]);
    expect(shownFacts(list)).toHaveLength(2);
    expect(document.activeElement).toBe(within(list).getByRole("button", { name: "Delete Likes swung drums…" }));
  });

  it("deletes one fact once asked", async () => {
    const { bridge, list, user } = await openClaudesMemory((fake) => {
      fake.preferencesKept = [SWUNG, D_MINOR];
    });

    await user.click(await within(list).findByRole("button", { name: "Delete Likes swung drums…" }));
    await user.click(within(list).getByRole("button", { name: "Delete" }));

    expect(bridge.preferenceChanges).toEqual([{ action: "delete", at: 0 }]);
    await waitFor(() => expect(shownFacts(list)).toEqual(["Writes in D minor Added 2026-12-15EditDelete…"]));
  });

  it("deletes them all once the user says yes, and not before", async () => {
    const { bridge, list, user } = await openClaudesMemory((fake) => {
      fake.preferencesKept = [SWUNG, D_MINOR];
    });

    await user.click(await within(list).findByRole("button", { name: "Delete All" }));
    const asking = within(list).getByRole("group", { name: "Delete all preferences" });
    expect(asking.textContent).toContain("Delete all 2 preferences Claude remembers? This cannot be undone.");
    await user.click(within(asking).getByRole("button", { name: "Cancel" }));
    expect(bridge.preferenceChanges).toEqual([]);

    await user.click(within(list).getByRole("button", { name: "Delete All" }));
    await user.click(within(within(list).getByRole("group", { name: "Delete all preferences" })).getByRole("button", { name: "Delete All" }));

    expect(bridge.preferenceChanges).toEqual([{ action: "deleteAll" }]);
    expect(await within(list).findByText("Nothing yet.")).toBeTruthy();
    expect(within(list).queryByRole("button", { name: "Delete All" })).toBeNull();
  });

  it("asks with the keyboard on Cancel and no filled button, so Return keeps them all", async () => {
    const { bridge, list, user } = await openClaudesMemory((fake) => {
      fake.preferencesKept = [SWUNG, D_MINOR];
    });

    await user.click(await within(list).findByRole("button", { name: "Delete All" }));
    const asking = within(list).getByRole("group", { name: "Delete all preferences" });
    expect(document.activeElement).toBe(within(asking).getByRole("button", { name: "Cancel" }));
    expect(filledButtonsIn(asking)).toEqual([]);
    await user.keyboard("{Enter}");

    expect(within(list).queryByRole("group", { name: "Delete all preferences" })).toBeNull();
    expect(bridge.preferenceChanges).toEqual([]);
    expect(bridge.preferencesKept).toEqual([SWUNG, D_MINOR]);
  });

  it("the Delete All question, dismissed by Return on Cancel, puts the keyboard back on Delete All", async () => {
    const { list, user } = await openClaudesMemory((fake) => {
      fake.preferencesKept = [SWUNG, D_MINOR];
    });

    await user.click(await within(list).findByRole("button", { name: "Delete All" }));
    await user.keyboard("{Enter}");

    expect(within(list).queryByRole("group", { name: "Delete all preferences" })).toBeNull();
    expect(document.activeElement).toBe(within(list).getByRole("button", { name: "Delete All" }));
  });

  it("the Delete All question, dismissed by a click on Cancel, leaves the keyboard with no control", async () => {
    const { list, user } = await openClaudesMemory((fake) => {
      fake.preferencesKept = [SWUNG, D_MINOR];
    });

    await user.click(await within(list).findByRole("button", { name: "Delete All" }));
    await user.click(within(list).getByRole("button", { name: "Cancel" }));

    expect(within(list).queryByRole("group", { name: "Delete all preferences" })).toBeNull();
    expect(document.activeElement).toBe(document.body);
  });

  it("says the Delete All warning to a screen reader as the description of the question and of Cancel, where the keyboard lands", async () => {
    const { list, user } = await openClaudesMemory((fake) => {
      fake.preferencesKept = [SWUNG, D_MINOR];
    });
    const warning = "Delete all 2 preferences Claude remembers? This cannot be undone.";

    await user.click(await within(list).findByRole("button", { name: "Delete All" }));

    expect(within(list).getByRole("group", { name: "Delete all preferences", description: warning })).toBeTruthy();
    expect(within(list).getByRole("button", { name: "Cancel", description: warning })).toBe(document.activeElement);
  });

  it("says in words when the file cannot be read, and offers no changes", async () => {
    const why = "SAW cannot read the preferences Claude remembers, in /config/preferences.json: it is not a preferences file SAW can read. The file is left as it is.";
    const { list } = await openClaudesMemory((fake) => {
      fake.preferencesRefused = why;
    });

    expect((await within(list).findByRole("alert")).textContent).toBe(why);
    expect(within(list).queryByRole("button", { name: "Delete All" })).toBeNull();
  });

  it("says how many of the oldest are not sent when the list is longer than Claude is given", async () => {
    const { list } = await openClaudesMemory((fake) => {
      fake.remembering = true;
      fake.preferencesKept = Array.from({ length: 12 }, (_, at) => ({ text: `${at} ${"x".repeat(190)}`, added: "2026-12-15" }));
    });

    expect(await within(list).findByText("The 3 oldest are not sent: Claude is sent the newest that fit.")).toBeTruthy();
  });
});

describe("Claude's Memory looks like Word Stresses", () => {
  const kept = (fake: Fake) => {
    fake.preferencesKept = [SWUNG, D_MINOR];
  };

  it("keeps Delete All as wide as its words", async () => {
    const { list } = await openClaudesMemory(kept);

    expect(list.classList).toContain("settings-kept");
    expect((await within(list).findByRole("button", { name: "Delete All" })).parentElement).toBe(list);
  });

  it("puts the Delete All question above its buttons, with room between them all", async () => {
    const { list, user } = await openClaudesMemory(kept);
    await user.click(await within(list).findByRole("button", { name: "Delete All" }));

    const asking = within(list).getByRole("group", { name: "Delete all preferences" });
    expect(asking.classList).toContain("settings-asking");
    expect(asking.firstElementChild?.tagName).toBe("P");
  });

  it("edits a preference in SAW's own text field", async () => {
    const { list, user } = await openClaudesMemory(kept);
    await user.click(await within(list).findByRole("button", { name: "Edit Likes swung drums" }));

    expect(within(list).getByRole("textbox", { name: "Preference" }).closest(".settings-kept")).toBe(list);
  });
});
