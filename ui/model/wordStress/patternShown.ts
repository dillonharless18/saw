import { STRESS_IN_WORDS, type Stress } from "./port";

const stressShown = (stress: Stress) => (stress === "primary" ? STRESS_IN_WORDS.primary.toUpperCase() : STRESS_IN_WORDS[stress]);

export const patternOf = (stresses: readonly Stress[] | null) => (stresses ? stresses.map((stress) => stressShown(stress)).join(" · ") : "no stress mark");
