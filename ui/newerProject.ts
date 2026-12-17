import type { ProjectView } from "./bridge";
import { sharedWhereEqual } from "./sharedWhereEqual";

export const isOlderThanShown = (shown: ProjectView | null, sent: ProjectView): boolean => shown !== null && sent.edition < shown.edition;

export const newerProjectOf = (shown: ProjectView | null, sent: ProjectView): ProjectView => (shown !== null && isOlderThanShown(shown, sent) ? shown : sent);

export const projectToShow = (shown: ProjectView | null, sent: ProjectView): ProjectView => {
  const newer = newerProjectOf(shown, sent);
  return shown === null || newer === shown ? newer : { ...sharedWhereEqual(shown, newer) };
};
