export const listed = (items: readonly string[]) => (items.length < 2 ? items.join("") : `${items.slice(0, -1).join(", ")} and ${items.at(-1)}`);

export const plural = (count: number, word: string) => `${count} ${word}${count === 1 ? "" : "s"}`;
