import { describe, expect, it } from "vitest";

import CASES from "../../crates/saw-core/tests/tool_input_cases.json";
import type { ToolName } from "../model/toolRequests";
import { FAKE_TOOL_CHECKS } from "./fakeToolChecks";

interface Case {
  readonly tool: ToolName;
  readonly fields: Readonly<Record<string, unknown>>;
  readonly said: string;
  readonly request?: unknown;
  readonly refusal?: string;
}

describe("the fake core's tool input checks", () => {
  it.each(CASES as readonly Case[])("give what the core gives for $tool $said", ({ tool, fields, said, ...outcome }) => {
    expect(FAKE_TOOL_CHECKS[tool](fields, said)).toEqual(outcome);
  });
});
