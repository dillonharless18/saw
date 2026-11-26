type FieldUse = "needed" | "optional";

type FieldChecks<Fields> = { readonly [Field in keyof Fields]: (value: unknown) => value is Fields[Field] };

type FieldUses<Fields> = { readonly [Field in keyof Fields]?: FieldUse };

type GivenFields<Fields, Uses extends FieldUses<Fields>> = {
  readonly [Field in keyof Uses & keyof Fields]: Uses[Field] extends "needed" ? Fields[Field] : Fields[Field] | null;
};

export interface Operation<Change> {
  readonly fromFields: (fields: Readonly<Record<string, unknown>>) => Change | null;
}

export type OperationTable<Change> = Readonly<Record<string, Operation<Change>>>;

const passes = (check: (value: unknown) => boolean, use: FieldUse | undefined, value: unknown) =>
  (use === "optional" && value === null) || check(value);

export function operationsChecking<Fields>(checks: FieldChecks<Fields>) {
  return <const Uses extends FieldUses<Fields>, Change>(
    uses: Uses,
    change: (given: GivenFields<Fields, Uses>) => Change,
  ): Operation<Change> => ({
    fromFields(fields) {
      const used = Object.keys(uses) as (keyof Fields & string)[];
      const given = Object.fromEntries(used.map((field) => [field, fields[field] ?? null]));
      const fits = used.every((field) => passes(checks[field], uses[field], given[field]));
      return fits ? change(given as GivenFields<Fields, Uses>) : null;
    },
  });
}

export function changeFrom<Change>(table: OperationTable<Change>, operation: unknown, fields: Readonly<Record<string, unknown>>): Change | null {
  if (typeof operation !== "string" || !Object.hasOwn(table, operation)) return null;
  return table[operation].fromFields(fields);
}
