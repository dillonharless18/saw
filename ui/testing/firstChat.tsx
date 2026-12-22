import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import App from "../App";
import type { Preference, ProjectView } from "../bridge";
import { createFakeBridge } from "./fakeBridge";
import { renderLoaded } from "./renderLoaded";
import { createScriptedProvider, says, type Script } from "./scriptedProvider";

export interface FirstChat {
  project: ProjectView;
  kept: readonly Preference[];
  question: string;
}

export async function requestsOfAChat({ project, kept, question }: FirstChat, ...scripts: Script[]) {
  const provider = createScriptedProvider(says("Sure."), ...scripts);
  const bridge = createFakeBridge(project);
  bridge.remembering = true;
  bridge.preferencesKept = [...kept];
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  await user.click(screen.getByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
  await screen.findByText("Sure.");
  return { provider, user };
}
