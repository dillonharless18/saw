const fromHere = import.meta.glob<string>(["../**/*.{ts,tsx}", "!../**/*.test.{ts,tsx}", "!../testing/**", "!../node_modules/**"], {
  query: "?raw",
  import: "default",
  eager: true,
});

const fromThePage = (path: string) => path.replace(/^\.\.\//, "./");

export const pageSources: Readonly<Record<string, string>> = Object.fromEntries(Object.entries(fromHere).map(([path, source]) => [fromThePage(path), source]));

export const pageFilesHaving = (pattern: RegExp): string[] =>
  Object.entries(pageSources)
    .filter(([, source]) => pattern.test(source))
    .map(([path]) => path);
