import { describe, expect, it } from "vitest";

import { claudeCodeLine, configSnippet } from "./connectLines";

const HELPER = "/Users/ada/Library/Application Support/com.saw.app/saw-mcp-helper";

describe("the lines an AI app is given", () => {
  it("adds SAW to Claude Code for every project, with the helper's path quoted for the shell", () => {
    expect(claudeCodeLine(HELPER)).toBe(`claude mcp add --scope user --transport stdio saw -- '${HELPER}'`);
  });

  it("keeps a quote in the path inside the shell's quoting", () => {
    expect(claudeCodeLine("/Users/o'neil/saw-mcp-helper")).toBe("claude mcp add --scope user --transport stdio saw -- '/Users/o'\\''neil/saw-mcp-helper'");
  });

  it("gives other apps an MCP config naming the helper as SAW's command", () => {
    expect(JSON.parse(configSnippet(HELPER))).toEqual({ mcpServers: { saw: { command: HELPER } } });
    expect(configSnippet(HELPER)).toContain("\n");
  });
});
