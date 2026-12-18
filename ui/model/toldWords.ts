export const listed = (items: readonly string[], joining = "and") => (items.length < 2 ? items.join("") : `${items.slice(0, -1).join(", ")} ${joining} ${items.at(-1)}`);

export const plural = (count: number, word: string) => `${count} ${word}${count === 1 ? "" : "s"}`;
