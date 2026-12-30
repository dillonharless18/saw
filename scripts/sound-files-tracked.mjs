import { execFileSync } from "node:child_process";
import { closeSync, existsSync, openSync, readSync } from "node:fs";

const RENDERED_AGAIN = "SAW's own engine rendered it, and the golden tests render it again with UPDATE_GOLDEN=1";

const ALLOWED = [
  "crates/saw-engine/tests/golden/demo_two_bars.i16",
  "crates/saw-engine/tests/golden/drums_turned_down_before_the_strips.f32",
  "crates/saw-engine/tests/golden/filter_wobble_an_eighth_at_140.i16",
  "crates/saw-engine/tests/golden/two_tracks_before_the_strips.f32",
].map((path) => ({ path, because: RENDERED_AGAIN }));

const SOUND_ENDINGS = [
  "wav", "wave", "aif", "aiff", "aifc", "flac", "mp3", "m4a", "m4b", "aac", "ogg", "oga", "opus",
  "caf", "wma", "amr", "au", "snd", "mka", "weba", "webm", "mp4", "mov", "3gp", "pcm", "raw", "i16", "f32",
];

const HEAD_BYTES = 12;

const ascii = (bytes, from, to) => String.fromCharCode(...bytes.slice(from, to));

const UTF_16_BYTE_ORDER_MARK = [0xff, 0xfe];

const isMpegFrame = (head) =>
  !(head[0] === UTF_16_BYTE_ORDER_MARK[0] && head[1] === UTF_16_BYTE_ORDER_MARK[1]) &&
  head[0] === 0xff &&
  (head[1] & 0xe0) === 0xe0 &&
  (head[1] & 0x18) !== 0x08 &&
  (head[1] & 0x06) !== 0x00 &&
  (head[2] & 0xf0) !== 0xf0 &&
  (head[2] & 0x0c) !== 0x0c;

const SOUND_HEADS = [
  { name: "a WAV file", is: (head) => ascii(head, 0, 4) === "RIFF" && ascii(head, 8, 12) === "WAVE" },
  { name: "an AIFF file", is: (head) => ascii(head, 0, 4) === "FORM" && ["AIFF", "AIFC"].includes(ascii(head, 8, 12)) },
  { name: "a FLAC file", is: (head) => ascii(head, 0, 4) === "fLaC" },
  { name: "an Ogg file", is: (head) => ascii(head, 0, 4) === "OggS" },
  { name: "an MP3 file", is: (head) => ascii(head, 0, 3) === "ID3" || isMpegFrame(head) },
  { name: "a Core Audio file", is: (head) => ascii(head, 0, 4) === "caff" },
  { name: "an MPEG-4 or QuickTime file", is: (head) => ascii(head, 4, 8) === "ftyp" },
  { name: "a Sun audio file", is: (head) => ascii(head, 0, 4) === ".snd" },
];

function soundIn(path, head) {
  const ending = path.includes(".") ? path.slice(path.lastIndexOf(".") + 1).toLowerCase() : "";
  if (SOUND_ENDINGS.includes(ending)) return `its name ends in .${ending}`;
  const kind = SOUND_HEADS.find((sound) => head.length >= 4 && sound.is(head));
  return kind ? `it starts as ${kind.name} does` : null;
}

function soundFilesOutsideTheAllowList(files) {
  return files
    .filter(({ path }) => !ALLOWED.some((allowed) => allowed.path === path))
    .map(({ path, head }) => ({ path, why: soundIn(path, head) }))
    .filter(({ why }) => why !== null);
}

const bytes = (text) => [...text].map((letter) => letter.charCodeAt(0));

const EXAMPLES = [
  { path: "crates/saw-engine/tests/fixtures/take.wav", head: [], found: true },
  { path: "ui/assets/Hum.M4A", head: [], found: true },
  { path: "crates/saw-engine/tests/fixtures/take.bin", head: bytes("RIFF\0\0\0\0WAVE"), found: true },
  { path: "docs/voice", head: bytes("ID3\u0004\0\0\0\0\0\0\0\0"), found: true },
  { path: "docs/clip.dat", head: [0xff, 0xfb, 0x90, 0x00], found: true },
  { path: "docs/phone-memo", head: bytes("\0\0\0\u0020ftypM4A "), found: true },
  { path: "crates/saw-engine/tests/golden/demo_two_bars.i16", head: [], found: false },
  { path: "crates/saw-engine/tests/golden/a_take_renamed.i16", head: [], found: true },
  { path: "src-tauri/icons/icon.png", head: [0x89, 0x50, 0x4e, 0x47], found: false },
  { path: "docs/photo.jpg", head: [0xff, 0xd8, 0xff, 0xe0], found: false },
  { path: "docs/notes-in-utf-16", head: [0xff, 0xfe, 0x48, 0x00], found: false },
  { path: "crates/saw-engine/src/wav.rs", head: bytes("use std::io"), found: false },
];

function examplesHold() {
  const wrong = EXAMPLES.filter(
    ({ path, head, found }) => (soundFilesOutsideTheAllowList([{ path, head }]).length > 0) !== found,
  );
  wrong.forEach(({ path, found }) =>
    console.error(`The sound-file check's own example went wrong: ${path} should ${found ? "" : "not "}be found.`),
  );
  return wrong.length === 0;
}

function headOf(path) {
  const head = new Uint8Array(HEAD_BYTES);
  const file = openSync(path, "r");
  const read = readSync(file, head, 0, HEAD_BYTES, 0);
  closeSync(file);
  return [...head.slice(0, read)];
}

function trackedFiles() {
  return execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" })
    .split("\0")
    .filter((path) => path !== "")
    .map((path) => ({ path, head: existsSync(path) ? headOf(path) : [] }));
}

function main() {
  if (!examplesHold()) return 1;
  const found = soundFilesOutsideTheAllowList(trackedFiles());
  found.forEach(({ path, why }) =>
    console.error(
      `${path} is a sound file (${why}). SAW's repo is public, so it keeps no recordings: ` +
        "a test makes the sound it needs with code, and a real take stays on your Mac in " +
        "crates/saw-engine/tests/real-takes/, which git ignores (ADR 206). " +
        "A sound SAW renders itself may go in the allow-list in scripts/sound-files-tracked.mjs, with its reason.",
    ),
  );
  return found.length === 0 ? 0 : 1;
}

process.exitCode = main();
