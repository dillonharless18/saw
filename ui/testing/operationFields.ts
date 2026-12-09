import { listedOperations, throwUnlessAsListed, type ToolName } from "../model/toolRequests";

type FieldUse = "needed" | "optional";

type FieldChecks<Fields> = { readonly [Field in keyof Fields]: (value: unknown) => value is Fields[Field] };

type FieldUses<Fields> = { readonly [Field in keyof Fields]?: FieldUse };

type GivenFields<Fields, Uses extends FieldUses<Fields>> = {
  readonly [Field in keyof Uses & keyof Fields]: Uses[Field] extends "needed" ? Fields[Field] : Fields[Field] | null;
};

export interface Operation<Change> {
  readonly fields: readonly string[];
  readonly fromFields: (fields: Readonly<Record<string, unknown>>) => Change | null;
}

export type OperationTable<Change> = Readonly<Record<string, Operation<Change>>>;

export function everyListedOperation<Table extends Readonly<Record<string, unknown>>>(tool: ToolName, table: Table): Table {
  throwUnlessAsListed(`the fake core's ${tool} operations`, listedOperations(tool), Object.keys(table));
  return table;
}

const passes = (check: (value: unknown) => boolean, use: FieldUse | undefined, value: unknown) =>
  (use === "optional" && value === null) || check(value);

export function operationsChecking<Fields>(checks: FieldChecks<Fields>) {
  return <const Uses extends FieldUses<Fields>, Change>(
    uses: Uses,
    change: (given: GivenFields<Fields, Uses>) => Change,
    allowed: (given: GivenFields<Fields, Uses>) => boolean = () => true,
  ): Operation<Change> => {
    const used = Object.keys(uses) as (keyof Fields & string)[];
    return {
      fields: used,
      fromFields(fields) {
        const given: Readonly<Record<string, unknown>> = Object.fromEntries(used.map((field) => [field, fields[field] ?? null]));
        if (!used.every((field) => passes(checks[field], uses[field], given[field]))) return null;
        const checked = given as GivenFields<Fields, Uses>;
        return allowed(checked) ? change(checked) : null;
      },
    };
  };
}

export function changeFrom<Change>(table: OperationTable<Change>, operation: unknown, fields: Readonly<Record<string, unknown>>): Change | null {
  if (typeof operation !== "string" || !Object.hasOwn(table, operation)) return null;
  return table[operation].fromFields(fields);
}
