import type { ProjectView } from "./bridge";

export const newerOf = (shown: ProjectView | null, sent: ProjectView): ProjectView =>
  shown !== null && sent.edition < shown.edition ? shown : sent;
