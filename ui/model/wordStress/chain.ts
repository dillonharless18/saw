import { bundledCmudict } from "./cmudictLoaded";
import { chainOf } from "./port";
import { spanishRules } from "./spanish";

export const WORD_STRESS = chainOf([bundledCmudict, spanishRules]);
