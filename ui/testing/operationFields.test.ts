import { describe, expect, it } from "vitest";
import { changeFrom, operationsChecking, type OperationTable } from "./operationFields";

const isText = (value: unknown): value is string => typeof value === "string";
const isCount = (value: unknown): value is number => typeof value === "number" && value > 0;

const operation = operationsChecking({ label: isText, count: isCount });

type Change = { stamped: string; times: number } | { cleared: boolean };

const TABLE: OperationTable<Change> = {
  stamp: operation({ label: "needed", count: "optional" }, ({ label, count }) => ({ stamped: label, times: count ?? 1 })),
  clear: operation({}, () => ({ cleared: true })),
};

describe("a table of the fields each operation uses", () => {
  it("makes the operation's change from the fields it needs and those it may have", () => {
    expect(changeFrom(TABLE, "stamp", { label: "a", count: 3 })).toEqual({ stamped: "a", times: 3 });
    expect(changeFrom(TABLE, "stamp", { label: "a", count: null })).toEqual({ stamped: "a", times: 1 });
  });

  it("counts a field that is missing as not given", () => {
    expect(changeFrom(TABLE, "stamp", { label: "a" })).toEqual({ stamped: "a", times: 1 });
  });

  it("makes nothing when a needed field is not given or does not pass its check", () => {
    expect(changeFrom(TABLE, "stamp", { label: null, count: 3 })).toBeNull();
    expect(changeFrom(TABLE, "stamp", { count: 3 })).toBeNull();
    expect(changeFrom(TABLE, "stamp", { label: 7, count: 3 })).toBeNull();
  });

  it("makes nothing when a field the operation may have is given and does not pass its check", () => {
    expect(changeFrom(TABLE, "stamp", { label: "a", count: -2 })).toBeNull();
  });

  it("ignores the fields an operation does not use, whatever they hold", () => {
    expect(changeFrom(TABLE, "clear", { label: 7, count: -2 })).toEqual({ cleared: true });
  });

  it("hands the change only the fields its operation uses", () => {
    const seen: object[] = [];
    const table = { look: operation({ label: "needed" }, (given) => seen.push(given)) };

    changeFrom(table, "look", { label: "a", count: 3, extra: true });

    expect(seen).toEqual([{ label: "a" }]);
  });

  it("says the fields each operation uses, in the order it names them", () => {
    expect(TABLE.stamp.fields).toEqual(["label", "count"]);
    expect(TABLE.clear.fields).toEqual([]);
  });

  it("makes nothing when the fields given are not among the values the operation allows", () => {
    const table = {
      many: operation({ label: "needed", count: "needed" }, ({ label, count }) => ({ stamped: label, times: count }), ({ count }) => count > 1),
    };

    expect(changeFrom(table, "many", { label: "a", count: 2 })).toEqual({ stamped: "a", times: 2 });
    expect(changeFrom(table, "many", { label: "a", count: 1 })).toBeNull();
  });

  it("asks whether the values are allowed only of fields that pass their own checks", () => {
    const asked: object[] = [];
    const table = {
      many: operation(
        { count: "needed" },
        ({ count }) => ({ stamped: "", times: count }),
        (given) => {
          asked.push(given);
          return true;
        },
      ),
    };

    changeFrom(table, "many", { count: -2 });

    expect(asked).toEqual([]);
  });

  it("makes nothing for an operation not in the table", () => {
    for (const unknown of ["tidy", "toString", "", null, 3, undefined]) {
      expect(changeFrom(TABLE, unknown, { label: "a" }), String(unknown)).toBeNull();
    }
  });
});
