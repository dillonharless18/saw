export interface Oklch {
  l: number;
  c: number;
  h: number;
}

type Triple = readonly [number, number, number];
type Matrix = readonly [Triple, Triple, Triple];

export const VISIONS = ["protanopia", "deuteranopia"] as const;
export type Vision = (typeof VISIONS)[number];

const clamp01 = (value: number) => Math.min(1, Math.max(0, value));

const times = (matrix: Matrix, [x, y, z]: Triple): Triple => [
  matrix[0][0] * x + matrix[0][1] * y + matrix[0][2] * z,
  matrix[1][0] * x + matrix[1][1] * y + matrix[1][2] * z,
  matrix[2][0] * x + matrix[2][1] * y + matrix[2][2] * z,
];

const each = (triple: Triple, change: (value: number) => number): Triple => [change(triple[0]), change(triple[1]), change(triple[2])];

const SRGB_LINEAR_BELOW = 0.04045;
const LINEAR_SRGB_BELOW = 0.0031308;
const decoded = (value: number) => (value <= SRGB_LINEAR_BELOW ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
const encoded = (value: number) => (value <= LINEAR_SRGB_BELOW ? 12.92 * value : 1.055 * value ** (1 / 2.4) - 0.055);

export const screenParts = (hex: string): Triple => [parseInt(hex.slice(1, 3), 16), parseInt(hex.slice(3, 5), 16), parseInt(hex.slice(5, 7), 16)];
const screenNumbers = (hex: string): Triple => each(screenParts(hex), (part) => part / 255);
const hexOf = (screen: Triple) => `#${screen.map((value) => Math.round(clamp01(value) * 255).toString(16).padStart(2, "0")).join("")}`;

const linearOf = (hex: string) => each(screenNumbers(hex), decoded);
const hexOfLinear = (linear: Triple) => hexOf(each(linear, (value) => encoded(clamp01(value))));

const OKLAB_CONES_FROM_LINEAR: Matrix = [
  [0.4122214708, 0.5363325363, 0.0514459929],
  [0.2119034982, 0.6806995451, 0.1073969566],
  [0.0883024619, 0.2817188376, 0.6299787005],
];
const OKLAB_FROM_CONE_ROOTS: Matrix = [
  [0.2104542553, 0.793617785, -0.0040720468],
  [1.9779984951, -2.428592205, 0.4505937099],
  [0.0259040371, 0.7827717662, -0.808675766],
];
const CONE_ROOTS_FROM_OKLAB: Matrix = [
  [1, 0.3963377774, 0.2158037573],
  [1, -0.1055613458, -0.0638541728],
  [1, -0.0894841775, -1.291485548],
];
const LINEAR_FROM_OKLAB_CONES: Matrix = [
  [4.0767416621, -3.3077115913, 0.2309699292],
  [-1.2684380046, 2.6097574011, -0.3413193965],
  [-0.0041960863, -0.7034186147, 1.707614701],
];

const oklabOfLinear = (linear: Triple) => times(OKLAB_FROM_CONE_ROOTS, each(times(OKLAB_CONES_FROM_LINEAR, linear), Math.cbrt));
const linearOfOklab = (lab: Triple) => times(LINEAR_FROM_OKLAB_CONES, each(times(CONE_ROOTS_FROM_OKLAB, lab), (root) => root ** 3));
const oklabOf = (hex: string) => oklabOfLinear(linearOf(hex));

const DEGREES = 180 / Math.PI;
const onTheWheel = (hue: number) => ((hue % 360) + 360) % 360;

const linearOfOklch = ({ l, c, h }: Oklch) => linearOfOklab([l, c * Math.cos(h / DEGREES), c * Math.sin(h / DEGREES)]);

const OFF_SCREEN_BY = 0.0005;
const onScreen = (linear: Triple) => linear.every((value) => value >= -OFF_SCREEN_BY && value <= 1 + OFF_SCREEN_BY);

const CHROMA_HALVINGS = 18;

function mostColourOnScreen(colour: Oklch): Oklch {
  if (onScreen(linearOfOklch(colour))) return colour;
  let shows = 0;
  let tooVivid = colour.c;
  for (let halving = 0; halving < CHROMA_HALVINGS; halving += 1) {
    const between = (shows + tooVivid) / 2;
    if (onScreen(linearOfOklch({ ...colour, c: between }))) shows = between;
    else tooVivid = between;
  }
  return { ...colour, c: shows };
}

export const oklchToHex = ({ l, c, h }: Oklch): string => hexOfLinear(linearOfOklch(mostColourOnScreen({ l: clamp01(l), c: Math.max(0, c), h: onTheWheel(h) })));

export function hexToOklch(hex: string): Oklch {
  const [l, a, b] = oklabOf(hex);
  return { l, c: Math.hypot(a, b), h: onTheWheel(Math.atan2(b, a) * DEGREES) };
}

export function hueDistance(one: number, other: number): number {
  const around = Math.abs(one - other) % 360;
  return around > 180 ? 360 - around : around;
}

function relativeLuminance(hex: string): number {
  const [red, green, blue] = linearOf(hex);
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

export function contrastRatio(one: string, other: string): number {
  const [lighter, darker] = [relativeLuminance(one), relativeLuminance(other)].sort((a, b) => b - a);
  return (lighter + 0.05) / (darker + 0.05);
}

export function laidOver(top: string, strength: number, under: string): string {
  const above = screenNumbers(top);
  const below = screenNumbers(under);
  const mixed = (at: 0 | 1 | 2) => above[at] * strength + below[at] * (1 - strength);
  return hexOf([mixed(0), mixed(1), mixed(2)]);
}

export function oklabDistance(one: string, other: string): number {
  const a = oklabOf(one);
  const b = oklabOf(other);
  return Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
}

const LINEAR_AS_SEEN: Record<Vision, Matrix> = {
  protanopia: [
    [0.11238, 0.88762, 0],
    [0.11238, 0.88762, 0],
    [0.00401, -0.00401, 1],
  ],
  deuteranopia: [
    [0.29275, 0.70725, 0],
    [0.29275, 0.70725, 0],
    [-0.02234, 0.02234, 1],
  ],
};

export const seenWith = (hex: string, vision: Vision): string => hexOfLinear(times(LINEAR_AS_SEEN[vision], linearOf(hex)));
