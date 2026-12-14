import { describe, expect, it } from "vitest";

import { messageOf, withFailureWords } from "./errors";

describe("the readable part of what was thrown", () => {
  it("is an error's message", () => {
    expect(messageOf(new Error("the disk is full"))).toBe("the disk is full");
  });

  it("is a plain string as it is, since Tauri rejects with plain strings", () => {
    expect(messageOf("no such track")).toBe("no such track");
  });
});

describe("work done with failure words", () => {
  it("gives back what the work made", async () => {
    await expect(withFailureWords("the theme was not changed", async () => 3)).resolves.toBe(3);
  });

  it("fails with its words before what went wrong", async () => {
    await expect(
      withFailureWords("the theme was not changed", () => Promise.reject("no such theme")),
    ).rejects.toThrow("the theme was not changed: no such theme");
  });
});
