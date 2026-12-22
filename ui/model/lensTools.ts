import type { Bridge, LensBlend, ProjectView, SavedLensesRead, SavedLensesTrouble } from "../bridge";
import type { Tool } from "./chat";
import { BLEND_ID, LENSES, NO_LENS_WORD, type Lens } from "./lenses";
import { lensAsked, lensTold, PARTS_LISTED, SAVE_LENS_OPERATIONS, saveLensAsked, type SaveLensAsked } from "./lensRequest";
import { wasChosen } from "./questions";
import { DELETE_IT, deleteQuestion, notSaved, RENAME_IT, renameQuestion, START_NEW, startNewQuestion, unreadable, renamed, savedListed, savedNamed, withoutSaved, withSaved } from "./savedLenses";
import type { ToolSpec } from "./provider";
import { fromCore, requested, type Checked } from "./toolRequests";
import type { AskTheUser } from "./tools";

const withTroubleSaid = <Request>(checked: Checked<Request>, trouble: SavedLensesTrouble | null): Checked<Request> =>
  "refusal" in checked && trouble !== null ? { refusal: `${checked.refusal} ${trouble.said}` } : checked;

const lensChoice = ({ id, name }: Pick<Lens, "id" | "name">): string => (name.toLowerCase() === id ? id : `${id} (${name})`);

const lensChoices = LENSES.map(lensChoice).join(", ");

export const SET_LENS_SPEC: ToolSpec = {
  name: "set_lens",
  strict: false,
  description:
    "Set the project's lens: a genre's way of working that you follow while it is picked. Its card, which says which " +
    "rules and suggestions fit the genre, comes in a <lens> block when it is picked; the user reads every card under " +
    `Lens in the chat. Lenses: ${lensChoices}. Set one when the user asks, or when the song's genre becomes clear ` +
    "and no lens is picked, and always tell the user you set it. Once a lens is picked, suggest another rather " +
    `than switching it yourself, unless the user asks. It changes no music. A blend takes parts of lenses, one of each ` +
    `kind, when the user asks for one: lens "${BLEND_ID}" and parts as <lens>.<kind>, such as jazz.harmony. Lenses ` +
    `with each kind: ${PARTS_LISTED}.`,
  inputSchema: {
    type: "object",
    properties: {
      lens: { type: "string", description: `A lens id, a saved lens's name (save_lens list), "${BLEND_ID}", or "${NO_LENS_WORD}" to take it away.` },
      parts: { type: "array", items: { type: "string" }, description: `A blend's parts; [] unless lens is "${BLEND_ID}".` },
    },
    required: ["lens", "parts"],
    additionalProperties: false,
  },
};

const savedNow = (bridge: Pick<Bridge, "savedLenses">): Promise<SavedLensesRead> => bridge.savedLenses().catch(unreadable);

export function setLensTool(bridge: Pick<Bridge, "setLens" | "savedLenses">, onLensSet: (project: ProjectView) => void): Tool {
  return {
    spec: SET_LENS_SPEC,
    async run(input) {
      const { lenses, trouble } = await savedNow(bridge);
      const asked = requested(withTroubleSaid(lensAsked(input, lenses), trouble));
      onLensSet(await fromCore(bridge.setLens(asked.lens)));
      return lensTold(asked);
    },
  };
}

export const SAVE_LENS_SPEC: ToolSpec = {
  name: "save_lens",
  strict: false,
  description:
    "The user's saved lenses, theirs in every project. save: keep parts (as set_lens's) under name; rename: name to " +
    "to; delete: both asked on a card; start_new: if the list is damaged, set it aside, also on a card. Projects keep their own copy, so these change no project; to use one, " +
    "set_lens with its name.",
  inputSchema: {
    type: "object",
    properties: {
      operation: { type: "string", enum: [...SAVE_LENS_OPERATIONS] },
      name: { type: "string", description: '"" for list' },
      to: { type: "string", description: '"" unless rename' },
      parts: { type: "array", items: { type: "string" }, description: "[] unless save" },
    },
    required: ["operation", "name", "to", "parts"],
    additionalProperties: false,
  },
};

type SavedLensesStore = Pick<Bridge, "savedLenses" | "keepSavedLenses" | "startNewSavedLenses">;

async function savedOrRefused(bridge: SavedLensesStore): Promise<LensBlend[]> {
  const { lenses, trouble } = await fromCore(bridge.savedLenses());
  if (trouble !== null) throw new Error(trouble.said);
  return lenses;
}

async function deleted(bridge: SavedLensesStore, saved: LensBlend[], name: string, ask: AskTheUser, signal?: AbortSignal): Promise<string> {
  const was = savedNamed(saved, name);
  if (was === undefined) throw new Error(notSaved(name));
  const answers = await ask([deleteQuestion(was.name)], signal);
  if (!wasChosen(answers, DELETE_IT)) return `"${was.name}" is kept. ${answers}`;
  await fromCore(bridge.keepSavedLenses(requested(withoutSaved(await savedOrRefused(bridge), was.name))));
  return `The user deleted "${was.name}". Projects using it keep their copy.`;
}

async function renamedAsked(bridge: SavedLensesStore, saved: LensBlend[], name: string, to: string, ask: AskTheUser, signal?: AbortSignal): Promise<string> {
  const was = savedNamed(saved, name)?.name;
  if (was === undefined) throw new Error(notSaved(name));
  requested(renamed(saved, was, to));
  const answers = await ask([renameQuestion(was, to.trim())], signal);
  if (!wasChosen(answers, RENAME_IT)) return `"${was}" keeps its name. ${answers}\nDon't ask to rename it again unless the user asks.`;
  await fromCore(bridge.keepSavedLenses(requested(renamed(await savedOrRefused(bridge), was, to))));
  return `The user renamed "${was}" to "${to.trim()}". Projects using it keep their copy under its old name.`;
}

async function startedNew(bridge: SavedLensesStore, ask: AskTheUser, signal?: AbortSignal): Promise<string> {
  const { trouble } = await fromCore(bridge.savedLenses());
  if (trouble === null) return "Nothing is wrong with the user's saved lenses: nothing changed.";
  if (trouble.cause !== "damaged") throw new Error(trouble.said);
  const answers = await ask([startNewQuestion(trouble.said)], signal);
  if (!wasChosen(answers, START_NEW)) return `The damaged list is left as it is. ${answers}`;
  await fromCore(bridge.startNewSavedLenses());
  return "A new, empty list of saved lenses is started; the damaged one is kept beside it under a new name.";
}

async function saveLensRun(bridge: SavedLensesStore, asked: SaveLensAsked, ask: AskTheUser, signal?: AbortSignal): Promise<string> {
  if (asked.operation === "start_new") return startedNew(bridge, ask, signal);
  const saved = await savedOrRefused(bridge);
  switch (asked.operation) {
    case "list":
      return savedListed(saved);
    case "save":
      await fromCore(bridge.keepSavedLenses(requested(withSaved(saved, asked.lens))));
      return [`Saved "${asked.lens.name.trim()}": ${asked.lens.parts.join(", ")}. It is in every project's Lens menu.`, ...asked.notes].join("\n");
    case "rename":
      return renamedAsked(bridge, saved, asked.name, asked.to, ask, signal);
    case "delete":
      return deleted(bridge, saved, asked.name, ask, signal);
  }
}

export function saveLensTool(bridge: SavedLensesStore, ask: AskTheUser): Tool {
  return {
    spec: SAVE_LENS_SPEC,
    run: (input, signal) => saveLensRun(bridge, requested(saveLensAsked(input)), ask, signal),
  };
}
