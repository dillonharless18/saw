import type { Bridge, ProjectView } from "../bridge";
import type { Tool } from "./chat";
import { BLEND_ID, LENSES } from "./lenses";
import { lensAsked, lensTold, NO_LENS_WORD, PARTS_LISTED } from "./lensRequest";
import type { ToolSpec } from "./provider";
import { fromCore, requested } from "./toolRequests";

const lensChoices = LENSES.map(({ id, name }) => `${id} (${name})`).join(", ");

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
      lens: { type: "string", enum: [...LENSES.map(({ id }) => id), BLEND_ID, NO_LENS_WORD], description: `A lens, "${BLEND_ID}", or "${NO_LENS_WORD}" to take it away.` },
      parts: { type: "array", items: { type: "string" }, description: `A blend's parts; [] unless lens is "${BLEND_ID}".` },
    },
    required: ["lens", "parts"],
    additionalProperties: false,
  },
};

export function setLensTool(bridge: Pick<Bridge, "setLens">, onLensSet: (project: ProjectView) => void): Tool {
  return {
    spec: SET_LENS_SPEC,
    async run(input) {
      const asked = requested(lensAsked(input));
      onLensSet(await fromCore(bridge.setLens(asked.lens)));
      return lensTold(asked);
    },
  };
}
