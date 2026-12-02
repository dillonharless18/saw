import type { ModelMessage, ToolCall, ToolResult } from "./provider";
import { writeNotesRequest } from "./toolRequests";

export interface BarSpan {
  start: number;
  end: number;
}

export interface TrackWritten {
  track: string;
  bars: BarSpan[];
}

export interface WorkDone {
  steps: number;
  written: TrackWritten[];
  empty: string[];
}

interface Ran {
  call: ToolCall;
  result: ToolResult | undefined;
}

type Input = Record<string, unknown>;

const inputOf = (call: ToolCall): Input => (call.input ?? {}) as Input;

function callsRan(exchange: readonly ModelMessage[]): Ran[] {
  const results = exchange.flatMap((message) => (message.role === "toolResults" ? message.results : []));
  const calls = exchange.flatMap((message) => (message.role === "assistant" ? message.turn.toolCalls : []));
  return calls
    .map((call) => ({ call, result: results.find((result) => result.callId === call.id) }))
    .filter((ran) => ran.result !== undefined);
}

const succeeded = (name: string) => (ran: Ran) => ran.call.name === name && ran.result?.isError === false;

function merged(spans: readonly BarSpan[]): BarSpan[] {
  const sorted = [...spans].sort((a, b) => a.start - b.start);
  return sorted.reduce<BarSpan[]>((joined, span) => {
    const last = joined.at(-1);
    if (last && span.start <= last.end + 1) return [...joined.slice(0, -1), { start: last.start, end: Math.max(last.end, span.end) }];
    return [...joined, span];
  }, []);
}

function barsWritten({ call }: Ran): { track: string; span: BarSpan }[] {
  const checked = writeNotesRequest(call.input);
  if ("refusal" in checked) return [];
  const { track, startBar, endBar } = checked.request;
  return [{ track, span: { start: startBar, end: endBar } }];
}

function writtenBy(ran: readonly Ran[]): TrackWritten[] {
  const writes = ran.filter(succeeded("write_notes")).flatMap(barsWritten);
  const tracks = [...new Set(writes.map((write) => write.track))];
  return tracks.map((track) => ({ track, bars: merged(writes.filter((write) => write.track === track).map((write) => write.span)) }));
}

const ADDED = /Added the track ("(?:[^"\\]|\\.)*")/;

function nameAdded(content: string): string | null {
  const quoted = ADDED.exec(content)?.[1];
  return quoted === undefined ? null : (JSON.parse(quoted) as string);
}

const addsAnInstrumentTrack = (ran: Ran) => inputOf(ran.call).operation === "add" && inputOf(ran.call).sound !== "audio";

function tracksAdded(ran: readonly Ran[]): string[] {
  return ran
    .filter(succeeded("change_track"))
    .filter(addsAnInstrumentTrack)
    .map((added) => nameAdded(added.result?.content ?? ""))
    .filter((name): name is string => name !== null);
}

export function workDoneIn(exchange: readonly ModelMessage[]): WorkDone {
  const callsThatRan = callsRan(exchange);
  const written = writtenBy(callsThatRan);
  const writtenOn = new Set(written.map((w) => w.track));
  return { steps: callsThatRan.length, written, empty: tracksAdded(callsThatRan).filter((track) => !writtenOn.has(track)) };
}

export function barsInWords(bars: readonly BarSpan[]): string {
  const spans = bars.map(({ start, end }) => (start === end ? `${start}` : `${start} to ${end}`));
  const word = bars.length === 1 && bars[0].start === bars[0].end ? "bar" : "bars";
  return `${word} ${spans.join(" and ")}`;
}

const quoted = (name: string) => JSON.stringify(name);

function wroteInNote(written: readonly TrackWritten[]): string {
  if (written.length === 0) return "";
  const each = written.map(({ track, bars }) => `${quoted(track)} ${barsInWords(bars)}`);
  return ` You wrote ${each.join("; ")}, in a proposal the user had not yet accepted or rejected when you were stopped.`;
}

const emptyInNote = (empty: readonly string[]) =>
  empty.length === 0 ? "" : ` These tracks you added have no notes yet: ${empty.map(quoted).join(", ")}.`;

export function cutOffNote(work: WorkDone): string {
  return (
    `(You were stopped after ${work.steps} tool calls, the most one question can use, before you answered.` +
    wroteInNote(work.written) +
    emptyInNote(work.empty) +
    " If the user asks you to carry on, continue from where you stopped: do not redo what is done. If your proposal" +
    " is still open then, pass extend true on write_notes and copy_bars so what you write joins it.)"
  );
}
