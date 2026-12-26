import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { LensBlend, ProjectView, SavedLensesRead } from "../bridge";
import { lensBlock, lensOf } from "../model/lenses";
import type { ModelRequest, ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const jazzMetal: LensBlend = { name: "Jazz-metal", parts: ["jazz.harmony", "metal.groove"] };

async function renderApp(start: ProjectView, kept: SavedLensesRead, scripts: Script[] = []) {
  const bridge = createFakeBridge(start);
  bridge.savedLensesKept = kept;
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const saving = (...lenses: LensBlend[]): SavedLensesRead => ({ lenses, trouble: null });

const chat = () => within(screen.getByRole("complementary", { name: "Chat" }));

const strip = () => within(screen.getByRole("navigation", { name: "Panels" }));

const lensesPanel = () => within(screen.getByRole("region", { name: "Lenses" }));

const radio = (name: string) => lensesPanel().getByRole("radio", { name }) as HTMLInputElement;

async function openLenses(user: ReturnType<typeof userEvent.setup>, button = "Lens") {
  await user.click(strip().getByRole("button", { name: button }));
}

async function openSaved(user: ReturnType<typeof userEvent.setup>, name: string) {
  await user.click(await lensesPanel().findByRole("button", { name: `More about ${name}` }));
}

const toolResultsOf = (request: ModelRequest) => {
  const told = request.messages.at(-1);
  return told && "results" in told ? told.results.map((result) => result.content) : [];
};

describe("saving a blend by hand", () => {
  it("names the grid's blend with Save as…, and it shows under Your lenses, ready to pick", async () => {
    const { bridge, user } = await renderApp(project, saving());

    await openLenses(user);
    expect(lensesPanel().getByText(/None saved yet/)).toBeTruthy();
    await user.click(lensesPanel().getByRole("button", { name: "Blend…" }));
    const grid = within(lensesPanel().getByRole("region", { name: "Blend" }));
    await user.selectOptions(grid.getByRole("combobox", { name: "Harmony" }), "jazz");
    await user.selectOptions(grid.getByRole("combobox", { name: "Groove & drums" }), "metal");
    await user.click(grid.getByRole("button", { name: "Save as…" }));
    await user.type(grid.getByRole("textbox", { name: "Name for this blend" }), "Jazz");
    await user.click(grid.getByRole("button", { name: "Save" }));

    expect(await lensesPanel().findByText(/"Jazz" is a built-in lens's name/)).toBeTruthy();
    expect(bridge.keepSavedLensesCalls).toEqual([]);

    await user.clear(grid.getByRole("textbox", { name: "Name for this blend" }));
    await user.type(grid.getByRole("textbox", { name: "Name for this blend" }), "Jazz-metal");
    await user.click(grid.getByRole("button", { name: "Save" }));

    expect(await lensesPanel().findByRole("radio", { name: "Jazz-metal" })).toBeTruthy();
    expect(bridge.keepSavedLensesCalls).toEqual([[jazzMetal]]);
    expect(bridge.lensCalls).toEqual([]);
    await openSaved(user, "Jazz-metal");
    expect(lensesPanel().getByLabelText("What your Jazz-metal lens tells Claude").textContent).toBe(lensOf(jazzMetal)!.card);

    await user.click(radio("Jazz-metal"));

    expect(bridge.lensCalls).toEqual([jazzMetal]);
    expect(await strip().findByRole("button", { name: "Lens: Jazz-metal" })).toBeTruthy();
    expect(radio("Jazz-metal").checked).toBe(true);
    expect(lensesPanel().queryByRole("radio", { name: /^Blend:/ })).toBeNull();
  });

  it("is SAW's, not the project's: a project that has never used it lists it", async () => {
    const { user } = await renderApp({ ...project, lens: "rock" }, saving(jazzMetal));

    await openLenses(user, "Lens: Rock");

    expect(((await lensesPanel().findByRole("radio", { name: "Jazz-metal" })) as HTMLInputElement).checked).toBe(false);
    expect(radio("Rock").checked).toBe(true);
  });
});

describe("renaming and deleting a saved lens by hand", () => {
  it("leaves a project that uses it unchanged, with its copy", async () => {
    const { bridge, user } = await renderApp({ ...project, lens: jazzMetal }, saving(jazzMetal));

    await openLenses(user, "Lens: Jazz-metal");
    expect((await lensesPanel().findByRole("radio", { name: "Jazz-metal" }) as HTMLInputElement).checked).toBe(true);
    await openSaved(user, "Jazz-metal");

    await user.click(lensesPanel().getByRole("button", { name: "Rename Jazz-metal" }));
    const newName = lensesPanel().getByRole("textbox", { name: "New name for Jazz-metal" });
    await user.clear(newName);
    await user.type(newName, "Metal-jazz");
    await user.click(lensesPanel().getByRole("button", { name: "Rename" }));

    expect(await lensesPanel().findByRole("radio", { name: "Metal-jazz" })).toBeTruthy();
    expect(bridge.keepSavedLensesCalls.at(-1)).toEqual([{ ...jazzMetal, name: "Metal-jazz" }]);
    expect(radio("Metal-jazz").checked).toBe(false);
    expect(radio("Blend: Jazz-metal").checked).toBe(true);

    await user.click(lensesPanel().getByRole("button", { name: "Delete Metal-jazz" }));
    const asking = within(lensesPanel().getByRole("group", { name: "Delete Metal-jazz?" }));
    expect(asking.getByText("Delete Metal-jazz? Projects using it keep their copy.")).toBeTruthy();
    await user.click(asking.getByRole("button", { name: "Delete" }));

    await waitFor(() => expect(lensesPanel().queryByRole("radio", { name: "Metal-jazz" })).toBeNull());
    expect(bridge.keepSavedLensesCalls.at(-1)).toEqual([]);
    expect(radio("Blend: Jazz-metal").checked).toBe(true);
    expect(bridge.lensCalls).toEqual([]);
    expect(strip().getByRole("button", { name: "Lens: Jazz-metal" })).toBeTruthy();
  });

  it("asks before deleting, and Keep it keeps it", async () => {
    const { bridge, user } = await renderApp(project, saving(jazzMetal));

    await openLenses(user);
    await openSaved(user, "Jazz-metal");
    await user.click(await lensesPanel().findByRole("button", { name: "Delete Jazz-metal" }));
    await user.click(lensesPanel().getByRole("button", { name: "Keep it" }));

    expect(radio("Jazz-metal")).toBeTruthy();
    expect(bridge.keepSavedLensesCalls).toEqual([]);
  });
});

describe("deleting a saved lens from the keyboard", () => {
  it("asks with the keyboard on Keep it, so Return pressed twice on Delete keeps the lens", async () => {
    const { bridge, user } = await renderApp(project, saving(jazzMetal));

    await openLenses(user);
    await openSaved(user, "Jazz-metal");
    (await lensesPanel().findByRole("button", { name: "Delete Jazz-metal" })).focus();
    await user.keyboard("{Enter}");
    const asking = within(lensesPanel().getByRole("group", { name: "Delete Jazz-metal?" }));
    expect(document.activeElement).toBe(asking.getByRole("button", { name: "Keep it" }));
    await user.keyboard("{Enter}");

    expect(lensesPanel().queryByRole("group", { name: "Delete Jazz-metal?" })).toBeNull();
    expect(radio("Jazz-metal")).toBeTruthy();
    expect(bridge.keepSavedLensesCalls).toEqual([]);
  });

  it("dismissed by Return on Keep it, puts the keyboard back on the lens's Delete", async () => {
    const { user } = await renderApp(project, saving(jazzMetal));

    await openLenses(user);
    await openSaved(user, "Jazz-metal");
    (await lensesPanel().findByRole("button", { name: "Delete Jazz-metal" })).focus();
    await user.keyboard("{Enter}");
    await user.keyboard("{Enter}");

    expect(lensesPanel().queryByRole("group", { name: "Delete Jazz-metal?" })).toBeNull();
    expect(document.activeElement).toBe(lensesPanel().getByRole("button", { name: "Delete Jazz-metal" }));
  });
});

describe("the question before deleting a saved lens", () => {
  it("dismissed by a click on Keep it, leaves the keyboard with no control", async () => {
    const { user } = await renderApp(project, saving(jazzMetal));

    await openLenses(user);
    await openSaved(user, "Jazz-metal");
    await user.click(await lensesPanel().findByRole("button", { name: "Delete Jazz-metal" }));
    await user.click(lensesPanel().getByRole("button", { name: "Keep it" }));

    expect(lensesPanel().queryByRole("group", { name: "Delete Jazz-metal?" })).toBeNull();
    expect(document.activeElement).toBe(document.body);
  });

  it("says its warning to a screen reader as the description of the question and of Keep it, where the keyboard lands", async () => {
    const { user } = await renderApp(project, saving(jazzMetal));
    const warning = "Delete Jazz-metal? Projects using it keep their copy.";

    await openLenses(user);
    await openSaved(user, "Jazz-metal");
    await user.click(await lensesPanel().findByRole("button", { name: "Delete Jazz-metal" }));

    expect(lensesPanel().getByRole("group", { name: "Delete Jazz-metal?", description: warning })).toBeTruthy();
    expect(lensesPanel().getByRole("button", { name: "Keep it", description: warning })).toBe(document.activeElement);
  });
});

describe("a saved lens whose part no longer exists", () => {
  it("is shown and used without it, and says so", async () => {
    const { bridge, user } = await renderApp(project, saving({ name: "Polka-jazz", parts: ["jazz.harmony", "polka.groove"] }));

    await openLenses(user);
    expect(await lensesPanel().findByText("polka.groove is left out: no lens has that part now.")).toBeTruthy();
    await user.click(radio("Polka-jazz"));

    expect(bridge.lensCalls).toEqual([{ name: "Polka-jazz", parts: ["jazz.harmony"] }]);
  });
});

describe("a saved lens none of whose parts exist now", () => {
  it("can't be picked, says so on its folded line, and opens to Rename and Delete", async () => {
    const { user } = await renderApp(project, saving({ name: "Polka", parts: ["polka.groove"] }));

    await openLenses(user);
    expect(await lensesPanel().findByText("None of its parts exist now: polka.groove is left out: no lens has that part now.")).toBeTruthy();
    expect(radio("Polka").disabled).toBe(true);
    await openSaved(user, "Polka");

    expect(lensesPanel().getByRole("button", { name: "Rename Polka" })).toBeTruthy();
    expect(lensesPanel().getByRole("button", { name: "Delete Polka" })).toBeTruthy();
  });
});

describe("finding a saved lens", () => {
  it("finds it by its parts' words under Your lenses, which comes before the built-in lenses", async () => {
    const { user } = await renderApp(project, saving(jazzMetal));

    await openLenses(user);
    await user.type(await lensesPanel().findByRole("searchbox", { name: "Find a lens" }), "double kick");

    const yours = lensesPanel().getByRole("list", { name: "Your lenses" });
    expect(within(yours).getByRole("radio", { name: "Jazz-metal" }).closest("li")!.textContent).toContain("Groove & drums:");
    expect(lensesPanel().getByRole("heading", { name: "Your lenses (1)" })).toBeTruthy();
    expect(yours.compareDocumentPosition(lensesPanel().getByRole("list", { name: "Built in" })) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("hides Your lenses when none of them has the words sought", async () => {
    const { user } = await renderApp(project, saving(jazzMetal));

    await openLenses(user);
    await user.type(await lensesPanel().findByRole("searchbox", { name: "Find a lens" }), "shuffle");

    expect(lensesPanel().queryByRole("list", { name: "Your lenses" })).toBeNull();
    expect(lensesPanel().queryByRole("heading", { name: /^Your lenses/ })).toBeNull();
  });
});

describe("a saved lens list SAW can't read", () => {
  it("says so when damaged, and Start a new list sets it aside", async () => {
    const said = "SAW cannot read your saved lenses, in /x/saved-lenses.json: it is not a saved lens file SAW can read. Start a new list to set it aside, kept under a new name.";
    const { bridge, user } = await renderApp(project, { lenses: [], trouble: { cause: "damaged", said } });

    await openLenses(user);
    const alert = within(await lensesPanel().findByRole("alert"));
    expect(alert.getByText(said)).toBeTruthy();
    await user.click(alert.getByRole("button", { name: "Start a new list" }));

    await waitFor(() => expect(lensesPanel().queryByRole("alert")).toBeNull());
    expect(bridge.startNewSavedLensesCalls).toBe(1);
    expect(lensesPanel().getByText(/A new list of saved lenses is started/)).toBeTruthy();
  });

  it("says so when a newer SAW wrote it, and offers no way to replace it", async () => {
    const said = "SAW cannot read your saved lenses, in /x/saved-lenses.json: a newer SAW wrote it. Open it with that SAW; this one leaves it as it is.";
    const { user } = await renderApp(project, { lenses: [], trouble: { cause: "newer", said } });

    await openLenses(user);
    const alert = within(await lensesPanel().findByRole("alert"));

    expect(alert.getByText(said)).toBeTruthy();
    expect(alert.queryByRole("button")).toBeNull();
  });
});

const saveLens = (id: string, input: Record<string, unknown>): ToolCall => ({ id, name: "save_lens", input: { name: "", to: "", parts: [], ...input } });

async function askToRename(user: ReturnType<typeof userEvent.setup>, question: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
}

describe("Claude's saved lenses", () => {
  it("saves with save_lens, and lists them", async () => {
    const save = saveLens("s1", { operation: "save", name: "Jazz-metal", parts: ["metal.groove", "jazz.harmony"] });
    const list = saveLens("s2", { operation: "list" });
    const { bridge, provider, user } = await renderApp(project, saving(), [asks(save), asks(list), says("Saved.")]);

    await askClaude(user, "save that blend as jazz-metal", "Saved.");

    expect(bridge.keepSavedLensesCalls).toEqual([[jazzMetal]]);
    expect(toolResultsOf(provider.requests[1])).toEqual([`Saved "Jazz-metal": jazz.harmony, metal.groove. It is in every project's Lens menu.`]);
    expect(toolResultsOf(provider.requests[2])).toEqual([`The user's saved lenses:\n"Jazz-metal": jazz.harmony, metal.groove`]);
    expect(chat().getByText(`Saved a lens as "Jazz-metal": Jazz harmony, Metal groove & drums`)).toBeTruthy();
    expect(bridge.lensCalls).toEqual([]);
  });

  it("is refused a built-in lens's name, saying why", async () => {
    const save = saveLens("s1", { operation: "save", name: "Metal", parts: ["jazz.harmony"] });
    const { bridge, provider, user } = await renderApp(project, saving(), [asks(save), says("Pick another name?")]);

    await askClaude(user, "save it as metal", "Pick another name?");

    expect(toolResultsOf(provider.requests[1])[0]).toContain(`"Metal" is a built-in lens's name`);
    expect(bridge.keepSavedLensesCalls).toEqual([]);
  });

  it("deletes only when the user accepts the card", async () => {
    const remove = saveLens("d1", { operation: "delete", name: "Jazz-metal" });
    const { bridge, provider, user } = await renderApp(project, saving(jazzMetal), [asks(remove), says("Deleted."), asks({ ...remove, id: "d2" }), says("Kept.")]);

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("delete jazz-metal{Enter}");
    const card = await screen.findByRole("group", { name: "Claude asks" });
    expect(within(card).getByText(`Delete your saved lens "Jazz-metal"? Projects using it keep their copy.`)).toBeTruthy();
    expect(bridge.keepSavedLensesCalls).toEqual([]);
    await user.click(within(card).getByRole("button", { name: /^Delete/ }));
    await screen.findByText("Deleted.");

    expect(bridge.keepSavedLensesCalls).toEqual([[]]);
    expect(toolResultsOf(provider.requests[1])).toEqual([`The user deleted "Jazz-metal". Projects using it keep their copy.`]);

    bridge.savedLensesKept = saving(jazzMetal);
    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard("delete it again{Enter}");
    await waitFor(() => expect(screen.getAllByRole("group", { name: "Claude asks" })).toHaveLength(2));
    const again = screen.getAllByRole("group", { name: "Claude asks" })[1];
    await user.click(within(again).getByRole("button", { name: /^Keep it/ }));
    await screen.findByText("Kept.");

    expect(bridge.keepSavedLensesCalls).toEqual([[]]);
    expect(toolResultsOf(provider.requests[3])[0]).toMatch(/^"Jazz-metal" is kept\. .*The user chose "Keep it"\.$/);
    expect(chat().getAllByText(`Asked to delete your saved lens "Jazz-metal"`)).toHaveLength(2);
    expect(chat().queryByText(/^Deleted your saved lens/)).toBeNull();
  });

  it("renames only when the user presses Rename on the card", async () => {
    const rename = saveLens("r1", { operation: "rename", name: "jazz-metal", to: "Metal-jazz" });
    const { bridge, provider, user } = await renderApp(project, saving(jazzMetal), [asks(rename), says("Renamed.")]);

    await askToRename(user, "call jazz-metal metal-jazz");
    const card = await screen.findByRole("group", { name: "Claude asks" });
    expect(within(card).getByText(`Rename your saved lens "Jazz-metal" to "Metal-jazz"? Projects using it keep their copy under its old name.`)).toBeTruthy();
    expect(bridge.keepSavedLensesCalls).toEqual([]);
    await user.click(within(card).getByRole("button", { name: /^Rename/ }));
    await screen.findByText("Renamed.");

    expect(bridge.keepSavedLensesCalls).toEqual([[{ ...jazzMetal, name: "Metal-jazz" }]]);
    expect(toolResultsOf(provider.requests[1])).toEqual([`The user renamed "Jazz-metal" to "Metal-jazz". Projects using it keep their copy under its old name.`]);
    expect(chat().getByText(`Asked to rename your saved lens "jazz-metal" to "Metal-jazz"`)).toBeTruthy();
  });

  it("keeps the name when the user presses Keep the name, and tells Claude not to ask again", async () => {
    const rename = saveLens("r1", { operation: "rename", name: "Jazz-metal", to: "Metal-jazz" });
    const { bridge, provider, user } = await renderApp(project, saving(jazzMetal), [asks(rename), says("Kept.")]);

    await askToRename(user, "call it metal-jazz");
    await user.click(within(await screen.findByRole("group", { name: "Claude asks" })).getByRole("button", { name: /^Keep the name/ }));
    await screen.findByText("Kept.");

    expect(bridge.keepSavedLensesCalls).toEqual([]);
    expect(chat().getByText(`Asked to rename your saved lens "Jazz-metal" to "Metal-jazz"`)).toBeTruthy();
    expect(chat().queryByText(/^Renamed/)).toBeNull();
    expect(toolResultsOf(provider.requests[1])[0]).toMatch(/^"Jazz-metal" keeps its name\. .*The user chose "Keep the name"\.\nDon't ask to rename it again unless the user asks\.$/);
  });

  it("keeps the name when the user writes a message instead of choosing", async () => {
    const rename = saveLens("r1", { operation: "rename", name: "Jazz-metal", to: "Metal-jazz" });
    const { bridge, provider, user } = await renderApp(project, saving(jazzMetal), [asks(rename), says("Kept.")]);

    await askToRename(user, "call it metal-jazz");
    await screen.findByRole("group", { name: "Claude asks" });
    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard("actually, never mind{Enter}");
    await screen.findByText("Kept.");

    expect(bridge.keepSavedLensesCalls).toEqual([]);
    expect(toolResultsOf(provider.requests[1])[0]).toMatch(/^"Jazz-metal" keeps its name\. .*wrote this instead: "actually, never mind"/);
  });

  it("keeps the name when the user stops the reply while the card waits", async () => {
    const rename = saveLens("r1", { operation: "rename", name: "Jazz-metal", to: "Metal-jazz" });
    const { bridge, user } = await renderApp(project, saving(jazzMetal), [asks(rename), says("Renamed.")]);

    await askToRename(user, "call it metal-jazz");
    await screen.findByRole("group", { name: "Claude asks" });
    await user.click(chat().getByRole("button", { name: "Stop" }));

    expect(await within(await screen.findByRole("group", { name: "Claude asks" })).findByText("Not answered")).toBeTruthy();
    expect(bridge.keepSavedLensesCalls).toEqual([]);
  });

  it("refuses a name that would be refused, with no card", async () => {
    const rename = saveLens("r1", { operation: "rename", name: "Jazz-metal", to: "Metal" });
    const { bridge, provider, user } = await renderApp(project, saving(jazzMetal), [asks(rename), says("Pick another name?")]);

    await askClaude(user, "call it metal", "Pick another name?");

    expect(toolResultsOf(provider.requests[1])[0]).toContain(`"Metal" is a built-in lens's name`);
    expect(screen.queryByRole("group", { name: "Claude asks" })).toBeNull();
    expect(bridge.keepSavedLensesCalls).toEqual([]);
  });

  it("refuses on Rename a name taken while the card waited, and the lens keeps its name", async () => {
    const rename = saveLens("r1", { operation: "rename", name: "Jazz-metal", to: "Metal-jazz" });
    const { bridge, provider, user } = await renderApp(project, saving(jazzMetal), [asks(rename), says("That name is taken now.")]);

    await askToRename(user, "call it metal-jazz");
    const card = await screen.findByRole("group", { name: "Claude asks" });
    bridge.savedLensesKept = saving(jazzMetal, { name: "Metal-jazz", parts: ["metal.harmony"] });
    await user.click(within(card).getByRole("button", { name: /^Rename/ }));
    await screen.findByText("That name is taken now.");

    expect(bridge.keepSavedLensesCalls).toEqual([]);
    expect(toolResultsOf(provider.requests[1])[0]).toContain(`You already have a saved lens named "Metal-jazz"`);
  });

  it("refuses on Rename when the lens was deleted while the card waited", async () => {
    const rename = saveLens("r1", { operation: "rename", name: "Jazz-metal", to: "Metal-jazz" });
    const { bridge, provider, user } = await renderApp(project, saving(jazzMetal), [asks(rename), says("It's gone.")]);

    await askToRename(user, "call it metal-jazz");
    const card = await screen.findByRole("group", { name: "Claude asks" });
    bridge.savedLensesKept = saving();
    await user.click(within(card).getByRole("button", { name: /^Rename/ }));
    await screen.findByText("It's gone.");

    expect(bridge.keepSavedLensesCalls).toEqual([]);
    expect(toolResultsOf(provider.requests[1])[0]).toContain(`There is no saved lens named "Jazz-metal"`);
  });

  it("uses a saved lens through set_lens by its name: the project gets its copy and Claude its block", async () => {
    const use: ToolCall = { id: "l1", name: "set_lens", input: { lens: "jazz-metal", parts: [] } };
    const { bridge, provider, user } = await renderApp(project, saving(jazzMetal), [asks(use), says("Using Jazz-metal.")]);

    await askClaude(user, "use my jazz-metal lens", "Using Jazz-metal.");

    expect(bridge.lensCalls).toEqual([jazzMetal]);
    expect(toolResultsOf(provider.requests[1])[0]).toContain(lensBlock(lensOf(jazzMetal)!));
    expect(chat().getByText(`Set the project's lens to your saved lens "jazz-metal"`)).toBeTruthy();
    expect(strip().getByRole("button", { name: "Lens: Jazz-metal" })).toBeTruthy();
  });

  it("starts a new list only when the list is damaged and the user accepts the card", async () => {
    const said = "SAW cannot read your saved lenses, in /x/saved-lenses.json: it is not a saved lens file SAW can read. Start a new list to set it aside, kept under a new name.";
    const startNew = saveLens("n1", { operation: "start_new" });
    const { bridge, provider, user } = await renderApp(project, { lenses: [], trouble: { cause: "damaged", said } }, [asks(startNew), says("Started."), asks({ ...startNew, id: "n2" }), says("All fine.")]);

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("fix my saved lenses{Enter}");
    const card = await screen.findByRole("group", { name: "Claude asks" });
    expect(within(card).getByText(`${said} Start a new list?`)).toBeTruthy();
    expect(bridge.startNewSavedLensesCalls).toBe(0);
    await user.click(within(card).getByRole("button", { name: /^Start a new list/ }));
    await screen.findByText("Started.");

    expect(bridge.startNewSavedLensesCalls).toBe(1);
    expect(toolResultsOf(provider.requests[1])[0]).toMatch(/^A new, empty list of saved lenses is started/);
    expect(chat().getByText("Asked to start a new list of your saved lenses")).toBeTruthy();

    await askClaude(user, "and again", "All fine.");

    expect(bridge.startNewSavedLensesCalls).toBe(1);
    expect(toolResultsOf(provider.requests[3])).toEqual(["Nothing is wrong with the user's saved lenses: nothing changed."]);
  });

  it("leaves a damaged list when the user declines, and never sets a newer SAW's list aside", async () => {
    const damaged = { cause: "damaged" as const, said: "It is damaged." };
    const startNew = saveLens("n1", { operation: "start_new" });
    const { bridge, provider, user } = await renderApp(project, { lenses: [], trouble: damaged }, [asks(startNew), says("Left."), asks({ ...startNew, id: "n2" }), says("Newer.")]);

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("fix my saved lenses{Enter}");
    await user.click(within(await screen.findByRole("group", { name: "Claude asks" })).getByRole("button", { name: /^Leave it/ }));
    await screen.findByText("Left.");
    expect(toolResultsOf(provider.requests[1])[0]).toMatch(/^The damaged list is left as it is\. /);

    bridge.savedLensesKept = { lenses: [], trouble: { cause: "newer", said: "A newer SAW wrote it." } };
    await askClaude(user, "try again", "Newer.");

    expect(toolResultsOf(provider.requests[3])[0]).toContain("A newer SAW wrote it.");
    expect(bridge.startNewSavedLensesCalls).toBe(0);
  });

  it("is told why set_lens can't find a saved lens when the list can't be read, and built-in lenses still work", async () => {
    const trouble = { cause: "damaged" as const, said: "It is damaged." };
    const mine: ToolCall = { id: "l1", name: "set_lens", input: { lens: "Jazz-metal", parts: [] } };
    const jazz: ToolCall = { id: "l2", name: "set_lens", input: { lens: "jazz", parts: [] } };
    const { bridge, provider, user } = await renderApp(project, { lenses: [], trouble }, [asks(mine), asks(jazz), says("Jazz, then.")]);

    await askClaude(user, "use jazz-metal", "Jazz, then.");

    expect(toolResultsOf(provider.requests[1])[0]).toMatch(/lens must be one of: .* It is damaged\.$/);
    expect(bridge.lensCalls).toEqual(["jazz"]);
  });

  it("is told what is wrong when SAW can't read the list", async () => {
    const list = saveLens("s1", { operation: "list" });
    const trouble = { cause: "newer" as const, said: "SAW cannot read your saved lenses: a newer SAW wrote it." };
    const { provider, user } = await renderApp(project, { lenses: [], trouble }, [asks(list), says("A newer SAW has them.")]);

    await askClaude(user, "what lenses have I saved?", "A newer SAW has them.");

    expect(toolResultsOf(provider.requests[1])[0]).toContain(trouble.said);
  });
});
