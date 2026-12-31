import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import { AboutWindow } from "./AboutWindow";
import tauriConfig from "../../src-tauri/tauri.conf.json";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);
afterEach(() => vi.unstubAllEnvs());

const CMUDICT_NOTICE = readFileSync(join(__dirname, "../model/wordStress/cmudict/LICENSE"), "utf8");

async function openFromTheSawMenu() {
  const bridge = createFakeBridge(project);
  await renderLoaded(<App bridge={bridge} />);
  act(() => bridge.chooseAboutFromMenu());
  const about = await screen.findByRole("dialog", { name: "About SAW" });
  return { bridge, about, user: userEvent.setup() };
}

describe("SAW ▸ About SAW", () => {
  it("shows SAW's version, the one Tauri stamps on the app", async () => {
    const { about } = await openFromTheSawMenu();

    expect(within(about).getByText(`Version ${tauriConfig.version}`)).toBeTruthy();
  });

  it("shows the commit a stable copy was built from", async () => {
    vi.stubEnv("VITE_SAW_COMMIT", "10bb50ef");
    const { about } = await openFromTheSawMenu();

    expect(within(about).getByText("Built from commit 10bb50ef")).toBeTruthy();
  });

  it("names no commit in a copy built without one, as the dev copy is", async () => {
    vi.stubEnv("VITE_SAW_COMMIT", "");
    const { about } = await openFromTheSawMenu();

    expect(within(about).queryByText(/Built from commit/)).toBeNull();
  });

  it("lists CMUdict under Licences with its full notice, as its file reads", async () => {
    const { about } = await openFromTheSawMenu();

    const licences = within(about).getByRole("region", { name: "Licences" });
    const cmudict = within(licences).getByRole("article", { name: "cmudict" });
    expect(cmudict.querySelector("pre")?.textContent).toBe(CMUDICT_NOTICE);
  });

  it("lists W3C's notice for the contrast sums the colour themes use", async () => {
    const { about } = await openFromTheSawMenu();

    const licences = within(about).getByRole("region", { name: "Licences" });
    const w3c = within(licences).getByRole("article", { name: "W3C, Web Content Accessibility Guidelines (WCAG) 2.2" });
    expect(w3c.querySelector("pre")?.textContent).toContain("includes material copied from or derived from Web Content Accessibility Guidelines (WCAG) 2.2");
  });

  it("lists every third-party crate and package under Third-party notices, each closed, with its version and licence", async () => {
    const { about } = await openFromTheSawMenu();

    const thirdParty = await within(about).findByRole("region", { name: "Third-party notices" });
    const react = await within(thirdParty).findByRole("group", { name: "react 19.3.1" });
    expect(react.hasAttribute("open")).toBe(false);
    expect(react.querySelector("summary")?.textContent).toBe("react 19.3.1 · MIT");
    expect(react.querySelector("pre")?.textContent).toBe(readFileSync(join(__dirname, "../../node_modules/react/LICENSE"), "utf8"));
    expect(within(thirdParty).getAllByRole("group").length).toBeGreaterThan(200);
  });

  it("says where the source of each MPL 2.0 crate is", async () => {
    const { about } = await openFromTheSawMenu();

    const symphonia = await within(about).findByRole("group", { name: "symphonia 0.5.5" });
    expect(symphonia.querySelector("p")?.textContent).toBe(
      "The source of symphonia 0.5.5, under the Mozilla Public License 2.0, is at https://crates.io/crates/symphonia/0.5.5 and https://github.com/pdeljanov/Symphonia. SAW uses it unchanged.",
    );
  });

  it("says when a notice's text was written out by SAW because the crate ships none", async () => {
    const { about } = await openFromTheSawMenu();

    const objc2 = await within(about).findByRole("group", { name: "objc2 0.6.5" });
    expect([...objc2.querySelectorAll("p")].map((line) => line.textContent)).toEqual([
      "objc2 0.6.5 ships no licence file of its own. This text is the licence its upstream repository gives, with the copyright line read there, written out by SAW.",
    ]);
  });

  it("tells the reader where else the notices are when they cannot be opened", async () => {
    render(<AboutWindow notices={[]} thirdPartyNotices={() => Promise.reject(new Error("no chunk"))} onClose={() => {}} />);

    const told = await screen.findByText("The third-party notices could not be opened. They are also in THIRD-PARTY-NOTICES.md, in SAW's Resources folder.");
    expect(told.getAttribute("role")).toBe("status");
  });

  it("closes on Done", async () => {
    const { about, user } = await openFromTheSawMenu();

    await user.click(within(about).getByRole("button", { name: "Done" }));

    expect(screen.queryByRole("dialog", { name: "About SAW" })).toBeNull();
  });

  it("closes on Escape, as the other sheets do", async () => {
    const { user } = await openFromTheSawMenu();

    await user.keyboard("{Escape}");

    expect(screen.queryByRole("dialog", { name: "About SAW" })).toBeNull();
  });
});
