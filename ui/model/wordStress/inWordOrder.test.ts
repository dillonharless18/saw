import { describe, expect, it } from "vitest";
import { listedInWordOrder } from "./inWordOrder";

describe("listedInWordOrder", () => {
  it("lists languages, then the words in each, by their characters' codes, so capitals come before small letters", () => {
    const kept = { es: { b: "2", a: "1" }, en: { zoo: "4", Zed: "3" } };

    expect(listedInWordOrder(kept, (language, word, held) => [`${language} ${word} ${held}`])).toEqual(["en Zed 3", "en zoo 4", "es a 1", "es b 2"]);
  });

  it("leaves out a word whose lister gives nothing", () => {
    expect(listedInWordOrder({ en: { kept: "1", dropped: "" } }, (_, word, held) => (held ? [word] : []))).toEqual(["kept"]);
  });
});
