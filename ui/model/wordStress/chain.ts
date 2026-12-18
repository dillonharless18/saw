import { bundledCmudict } from "./cmudictLoaded";
import { askedOneByOne, chainOf } from "./port";
import { spanishRules } from "./spanish";

export const WORD_STRESS = askedOneByOne(chainOf([bundledCmudict, spanishRules]));
