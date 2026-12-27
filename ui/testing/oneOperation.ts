import { listedFieldsOfEach } from "../model/toolRequests";
import type { ToolSpec } from "../model/provider";

const OPERATION_FIELDS = listedFieldsOfEach("transform_notes", "operations");

const isFields = (input: unknown): input is Readonly<Record<string, unknown>> => typeof input === "object" && input !== null && !Array.isArray(input);

export function asOneOperation(input: unknown): unknown {
  if (!isFields(input)) return input;
  const operation = Object.fromEntries(Object.entries(input).filter(([field]) => OPERATION_FIELDS.includes(field)));
  const rest = Object.fromEntries(Object.entries(input).filter(([field]) => !OPERATION_FIELDS.includes(field)));
  return { extend: false, ...rest, operations: [operation] };
}

interface Described {
  readonly type: string;
  readonly description: string;
  readonly enum: readonly string[];
}

interface EachOperation {
  readonly properties: Readonly<Record<string, Described>>;
  readonly required: readonly string[];
  readonly additionalProperties: boolean;
}

export const operationOf = (spec: ToolSpec): EachOperation => (spec.inputSchema as { properties: { operations: { items: EachOperation } } }).properties.operations.items;
