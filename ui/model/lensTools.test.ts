import { describe, expect, it } from "vitest";

import { LENSES } from "./lenses";
import { SET_LENS_SPEC } from "./lensTools";

describe("set_lens's description", () => {
  it("lists every lens by id, with its name only where the name is more than the id capitalised", () => {
    expect(SET_LENS_SPEC.description).toContain("Lenses: jazz, classical, pop, rock, country, electronic, hip-hop, rnb-gospel (R&B & Gospel), latin, ");
    for (const { id } of LENSES) expect(SET_LENS_SPEC.description).toMatch(new RegExp(`[ ,]${id}[,(. ]`));
  });
});
