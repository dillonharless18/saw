import { screen, within } from "@testing-library/react";
import type userEvent from "@testing-library/user-event";
import { expect } from "vitest";

import type { ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "./askClaude";
import type { createFakeBridge } from "./fakeBridge";
import { asks, says, type Script } from "./scriptedProvider";

const WROTE_BAR_1 = "I wrote bar 1.";

const writeBarOne: ToolCall = {
  id: "w1",
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", variation: "", extend: false, summary: "A test change." },
};

export const PROPOSES_BAR_1: Script[] = [asks(writeBarOne), says(WROTE_BAR_1)];

export async function askForBarOne(user: ReturnType<typeof userEvent.setup>) {
  await askClaude(user, "write bar 1", WROTE_BAR_1);
}

export async function openBarOneProposal(user: ReturnType<typeof userEvent.setup>): Promise<HTMLElement> {
  await askForBarOne(user);
  return screen.getByRole("group", { name: "Proposed change" });
}

export async function expectSetAsideByAnEdit(card: HTMLElement) {
  expect(await within(card).findByRole("button", { name: "Bring back" })).toBeTruthy();
  expect(within(card).getByText("Set aside by an edit")).toBeTruthy();
}

export function respondSettingTheProposalAside(bridge: ReturnType<typeof createFakeBridge>, project: ProjectView) {
  bridge.respond = () => {
    bridge.setOpenProposalAside("handEdit");
    return { project, notes: [] };
  };
}
