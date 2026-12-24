export type RightPane = "chat" | "lyrics" | "lens";

export const toggledPane = (now: RightPane, asked: RightPane): RightPane => (now === asked ? "chat" : asked);
