import { cmudictEntries, cmudictSource } from "./cmudict";
import type { Stress, StressSource } from "./port";

let loading: Promise<ReadonlyMap<string, readonly Stress[]>> | null = null;

const bundle = () => import("./cmudict/bundled");

const bundledEntries = () => (loading ??= bundle().then(({ DICTIONARY }) => cmudictEntries(DICTIONARY)));

export const bundledCmudict: StressSource & { notice(): Promise<string> } = {
  ...cmudictSource(bundledEntries),
  notice: async () => (await bundle()).NOTICE,
};
