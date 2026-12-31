import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import tauriConfig from "../../../src-tauri/tauri.conf.json";
import { acceptedChoices, choicesIn } from "./licenceChoice";
import { licenceOfText, licencesInText } from "./licenceText";
import { type CargoMetadata, cratesLinkedInto, type Lockfile, OVERRIDES, packagesBundledFrom, shippedItems } from "./shipped";
import { NOTICES_SHIPPED } from "../notices";
import { isUnshippable, noticeFor, noticesDocument, noticesFile, noticesRead, type ShippedItem, type ThirdPartyNotice } from "./thirdPartyNotices";

const REPO = join(__dirname, "../../..");
const NODE_MODULES = join(REPO, "node_modules");
const OVERRIDE_TEXT = (name: string) => readFileSync(join(__dirname, "overrides", name), "utf8");
const MIT = readFileSync(join(NODE_MODULES, "react/LICENSE"), "utf8");
const APACHE = readFileSync(join(NODE_MODULES, "@anthropic-ai/sdk/LICENSE"), "utf8");
const MPL = OVERRIDE_TEXT("MPL-2.0.txt");
const BSD_3 = OVERRIDE_TEXT("alloc-stdlib-BSD-3-Clause.txt");
const UNLICENSE = OVERRIDE_TEXT("midly-Unlicense.txt");
const UNICODE = `UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2023 Unicode, Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy of data files and any associated documentation (the "Data Files") or software and any associated documentation (the "Software") to deal in the Data Files or Software without restriction, provided that either (a) this copyright and permission notice appear with all copies of the Data Files or Software, or (b) this copyright and permission notice appear in associated Documentation.`;

const NOTICES_JSON = join(__dirname, "notices.json");
const NOTICES_DOCUMENT = join(REPO, "THIRD-PARTY-NOTICES.md");

const item = (licence: string, files: Record<string, string>, more: Partial<ShippedItem> = {}): ShippedItem => ({
  registry: "crates.io",
  name: "a-crate",
  version: "1.2.3",
  licence,
  repository: "https://example.org/a-crate",
  files: Object.entries(files).map(([name, text]) => ({ name, text, writtenBySaw: false })),
  ...more,
});

describe("which licences SAW takes an item under", () => {
  it("reads either, both, brackets and the old slash", () => {
    expect(choicesIn("MIT OR Apache-2.0")).toEqual([["MIT"], ["Apache-2.0"]]);
    expect(choicesIn("MIT/Apache-2.0")).toEqual([["MIT"], ["Apache-2.0"]]);
    expect(choicesIn("(MIT OR Apache-2.0) AND Unicode-3.0")).toEqual([
      ["MIT", "Unicode-3.0"],
      ["Apache-2.0", "Unicode-3.0"],
    ]);
    expect(choicesIn("Apache-2.0 WITH LLVM-exception")).toEqual([["Apache-2.0 WITH LLVM-exception"]]);
  });

  it("takes MIT first where there is a choice, as the licence audit says", () => {
    expect(acceptedChoices("Apache-2.0 OR MIT")[0]).toEqual(["MIT"]);
    expect(acceptedChoices("Zlib OR Apache-2.0 OR MIT")[0]).toEqual(["MIT"]);
    expect(acceptedChoices("BSD-3-Clause AND MIT")).toEqual([["MIT", "BSD-3-Clause"]]);
  });

  it("leaves out any choice with a licence the audit did not accept", () => {
    expect(acceptedChoices("GPL-3.0-only")).toEqual([]);
    expect(acceptedChoices("LGPL-3.0-only OR MIT")).toEqual([["MIT"]]);
    expect(acceptedChoices("Apache-2.0 WITH LLVM-exception")).toEqual([]);
  });

  it("refuses an expression it cannot read", () => {
    expect(() => choicesIn("(MIT OR Apache-2.0")).toThrow();
    expect(() => choicesIn("MIT Apache-2.0")).toThrow();
    expect(() => choicesIn("")).toThrow();
  });
});

describe("what licence a text is", () => {
  it("knows each licence the shipped items carry by its own words", () => {
    expect([MIT, APACHE, MPL, BSD_3, UNLICENSE, UNICODE].map(licenceOfText)).toEqual(["MIT", "Apache-2.0", "MPL-2.0", "BSD-3-Clause", "Unlicense", "Unicode-3.0"]);
  });

  it("tells ISC from 0BSD by its condition", () => {
    const grant = "Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted";
    expect(licenceOfText(`Copyright (c) Someone\n\n${grant}, provided that the above copyright notice and this permission notice appear in all copies.`)).toBe("ISC");
    expect(licenceOfText(`${grant}.`)).toBe("0BSD");
  });

  it("does not take a pointer to a licence for its text", () => {
    expect(licenceOfText("Licensed under either of Apache License, Version 2.0 or MIT license at your option.")).toBeNull();
  });

  it("finds both licences in a file that holds two, without calling it either alone", () => {
    expect(licencesInText(`${APACHE}\n\n${MIT}`)).toEqual(["Apache-2.0", "MIT"]);
    expect(licenceOfText(`${APACHE}\n\n${MIT}`)).toBeNull();
  });
});

describe("an item's notice", () => {
  it("carries the text of the licence SAW takes it under, with its name and version", () => {
    expect(noticeFor(item("MIT OR Apache-2.0", { "LICENSE-APACHE": APACHE, "LICENSE-MIT": MIT }))).toEqual({
      registry: "crates.io",
      name: "a-crate",
      version: "1.2.3",
      licence: "MIT",
      source: null,
      note: null,
      texts: [MIT],
    });
  });

  it("takes the next choice when the first one's text is missing", () => {
    expect(noticeFor(item("MIT OR Apache-2.0", { "LICENSE-APACHE": APACHE }))).toMatchObject({ licence: "Apache-2.0", texts: [APACHE] });
  });

  it("carries every text a licence of both asks for", () => {
    expect(noticeFor(item("(MIT OR Apache-2.0) AND Unicode-3.0", { "LICENSE-MIT": MIT, "LICENSE-UNICODE": UNICODE }))).toMatchObject({
      licence: "MIT AND Unicode-3.0",
      texts: [MIT, UNICODE],
    });
  });

  it("uses a file holding two licences when no file holds the one alone", () => {
    expect(noticeFor(item("Apache-2.0", { LICENSE: `${MIT}\n\n${APACHE}` }))).toMatchObject({ licence: "Apache-2.0", texts: [`${MIT}\n\n${APACHE}`] });
  });

  it("passes on a NOTICE file beside the licence", () => {
    expect(noticeFor(item("Apache-2.0", { LICENSE: APACHE, NOTICE: "Made by someone." }))).toMatchObject({ texts: [APACHE, "Made by someone."] });
  });

  it("says where the source is for an MPL 2.0 item, as that licence asks", () => {
    expect(noticeFor(item("MPL-2.0", { LICENSE: MPL }))).toMatchObject({
      source: "The source of a-crate 1.2.3, under the Mozilla Public License 2.0, is at https://crates.io/crates/a-crate/1.2.3 and https://example.org/a-crate. SAW uses it unchanged.",
    });
    expect(noticeFor(item("MPL-2.0", { LICENSE: MPL }, { registry: "npm", repository: null }))).toMatchObject({
      source: "The source of a-crate 1.2.3, under the Mozilla Public License 2.0, is at https://www.npmjs.com/package/a-crate/v/1.2.3. SAW uses it unchanged.",
    });
  });

  it("says so when its text was written out by SAW, because the item ships none", () => {
    const written = { name: "objc2-MIT.txt", text: MIT, writtenBySaw: true };
    expect(noticeFor({ ...item("MIT", {}), files: [written] })).toMatchObject({
      note: "a-crate 1.2.3 ships no licence file of its own. This text is the licence its upstream repository gives, with the copyright line read there, written out by SAW.",
      texts: [MIT],
    });
  });

  it("names its repository without the .git ending", () => {
    expect(noticeFor(item("MPL-2.0", { LICENSE: MPL }, { repository: "https://example.org/a-crate.git" }))).toMatchObject({
      source: "The source of a-crate 1.2.3, under the Mozilla Public License 2.0, is at https://crates.io/crates/a-crate/1.2.3 and https://example.org/a-crate. SAW uses it unchanged.",
    });
  });

  it("cannot be made for a licence outside the accepted list", () => {
    expect(noticeFor(item("GPL-3.0-only", { COPYING: "GNU GENERAL PUBLIC LICENSE" }))).toEqual({
      name: "a-crate",
      version: "1.2.3",
      why: "its licence, GPL-3.0-only, is not one the licence audit accepted",
    });
  });

  it("cannot be made from a licence expression it cannot read, and says which", () => {
    expect(noticeFor(item("MIT or Apache-2.0", { "LICENSE-MIT": MIT }))).toEqual({
      name: "a-crate",
      version: "1.2.3",
      why: "its licence, MIT or Apache-2.0, cannot be read as a licence expression",
    });
  });

  it("cannot be made when no file holds the licence's text", () => {
    expect(noticeFor(item("MIT", { "README.md": "MIT licensed." }))).toEqual({ name: "a-crate", version: "1.2.3", why: "no text of MIT was found in its files" });
  });
});

const notice = (name: string, texts: readonly string[], registry: ThirdPartyNotice["registry"] = "crates.io"): ThirdPartyNotice => ({
  registry,
  name,
  version: "1.0.0",
  licence: "MIT",
  source: null,
  note: null,
  texts,
});

describe("the notices files", () => {
  it("keeps each text once, in name order, crates then packages, and reads back the same", () => {
    const notices = [notice("zeta", ["Z"]), notice("react", ["R"], "npm"), notice("alpha", ["A", "Z"])];
    const file = noticesFile(notices);
    expect(file.texts).toEqual(["A", "Z", "R"]);
    expect(file.notices.map(({ name, texts }) => [name, texts])).toEqual([
      ["alpha", [0, 1]],
      ["zeta", [1]],
      ["react", [2]],
    ]);
    expect(noticesRead(file)).toEqual([notices[2], notices[0], notices[1]]);
  });

  it("lists each item, then each text once with the items it covers", () => {
    const document = noticesDocument([notice("zeta", ["Shared"]), notice("alpha", ["Shared"])], [{ name: "A dictionary", text: "Its notice." }]);
    expect(document).toContain("| alpha | 1.0.0 | crates.io | MIT |\n| zeta | 1.0.0 | crates.io | MIT |");
    expect(document).toContain("### Text 1\n\nFor alpha 1.0.0, zeta 1.0.0.\n\n~~~~~~~~\nShared\n~~~~~~~~");
    expect(document).not.toContain("### Text 2");
    expect(document).toContain("## Data and material SAW ships\n\n### A dictionary\n\n~~~~~~~~\nIts notice.\n~~~~~~~~");
  });
});

const crate = (id: string, more: { source?: string | null; procMacro?: boolean } = {}) => ({
  id,
  name: id,
  version: "1.0.0",
  license: "MIT",
  license_file: null,
  repository: null,
  source: more.source === undefined ? "registry" : more.source,
  manifest_path: `/registry/${id}/Cargo.toml`,
  targets: [{ kind: more.procMacro === true ? ["proc-macro"] : ["lib"] }],
});

const dependsOn = (pkg: string, kind: string | null = null) => ({ pkg, dep_kinds: [{ kind }] });

describe("what ships", () => {
  it("links the crates the app reaches through normal dependencies, never build, test or macro crates, nor SAW's own", () => {
    const metadata: CargoMetadata = {
      packages: [crate("app", { source: null }), crate("saw-core", { source: null }), crate("linked"), crate("deeper"), crate("built"), crate("tested"), crate("macro", { procMacro: true }), crate("in-macro")],
      resolve: {
        nodes: [
          { id: "app", deps: [dependsOn("saw-core"), dependsOn("built", "build"), dependsOn("tested", "dev"), dependsOn("macro")] },
          { id: "saw-core", deps: [dependsOn("linked")] },
          { id: "linked", deps: [dependsOn("deeper")] },
          { id: "macro", deps: [dependsOn("in-macro")] },
        ],
      },
    };
    expect(
      cratesLinkedInto("app", metadata)
        .map((found) => found.name)
        .sort(),
    ).toEqual(["deeper", "linked"]);
  });

  it("bundles the packages the lockfile does not mark as for development only", () => {
    const lockfile: Lockfile = {
      packages: {
        "": { version: "0.1.0" },
        "node_modules/react": { version: "19.0.0", license: "MIT" },
        "node_modules/@scope/kit": { version: "2.0.0", license: "Apache-2.0" },
        "node_modules/vite": { version: "8.0.0", license: "MIT", dev: true },
      },
    };
    expect(packagesBundledFrom(lockfile, REPO, () => true).map(({ name, version, licence }) => [name, version, licence])).toEqual([
      ["react", "19.0.0", "MIT"],
      ["@scope/kit", "2.0.0", "Apache-2.0"],
    ]);
  });
});

describe("the third-party notices SAW ships", () => {
  const items = shippedItems(REPO);
  const made = items.map(noticeFor);
  const notices = made.filter((one): one is ThirdPartyNotice => !isUnshippable(one));

  it("has a notice, under an accepted licence, for every crate linked into the app and every package bundled into the page", () => {
    expect(made.filter(isUnshippable)).toEqual([]);
    expect(items.filter((one) => one.registry === "crates.io").length).toBeGreaterThan(200);
    expect(items.filter((one) => one.registry === "npm").length).toBeGreaterThan(5);
  });

  it("are the files written from what ships today (UPDATE_NOTICES=1 writes them again)", () => {
    const json = `${JSON.stringify(noticesFile(notices), null, 1)}\n`;
    const document = noticesDocument(notices, NOTICES_SHIPPED);
    if (process.env.UPDATE_NOTICES === "1") {
      writeFileSync(NOTICES_JSON, json);
      writeFileSync(NOTICES_DOCUMENT, document);
    }
    expect(existsSync(NOTICES_JSON) && readFileSync(NOTICES_JSON, "utf8") === json, "ui/about/thirdParty/notices.json is out of date: run UPDATE_NOTICES=1 npx vitest run ui/about/thirdParty").toBe(true);
    expect(existsSync(NOTICES_DOCUMENT) && readFileSync(NOTICES_DOCUMENT, "utf8") === document, "THIRD-PARTY-NOTICES.md is out of date: run UPDATE_NOTICES=1 npx vitest run ui/about/thirdParty").toBe(true);
  });

  it("names, in each override, only an item that ships", () => {
    const shipped = new Set(items.map(({ registry, name }) => `${registry} ${name}`));
    const overridden = Object.entries(OVERRIDES).flatMap(([registry, names]) => Object.keys(names).map((name) => `${registry} ${name}`));
    expect(overridden.filter((one) => !shipped.has(one))).toEqual([]);
  });

  it("goes into the app bundle's resources beside the page", () => {
    expect(tauriConfig.bundle.resources).toEqual({ "../THIRD-PARTY-NOTICES.md": "THIRD-PARTY-NOTICES.md" });
  });

  it("are checked before each release build, which stops while they are out of date", () => {
    expect(tauriConfig.build.beforeBuildCommand).toBe("npx vitest run ui/about/thirdParty && npm run build");
  });
});
