import type { ProjectView } from "./bridge";

export const isOlderThanShown = (shown: ProjectView | null, sent: ProjectView): boolean => shown !== null && sent.edition < shown.edition;

export const newerProjectOf = (shown: ProjectView | null, sent: ProjectView): ProjectView => (shown !== null && isOlderThanShown(shown, sent) ? shown : sent);
