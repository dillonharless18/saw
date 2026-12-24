import { cmudictEntries, cmudictSource, cmudictWays, type Sounds } from "./cmudict";
import type { StressSource } from "./port";

let loading: Promise<ReadonlyMap<string, readonly Sounds[]>> | null = null;

const bundle = () => import("./cmudict/bundled");

const bundledEntries = () => (loading ??= bundle().then(({ DICTIONARY }) => cmudictEntries(DICTIONARY)));

export const bundledWays = cmudictWays(bundledEntries);

export const bundledCmudict: StressSource & { notice(): Promise<string> } = {
  ...cmudictSource(bundledEntries),
  notice: async () => (await bundle()).NOTICE,
};
