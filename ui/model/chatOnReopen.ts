export const CHATS_ON_REOPEN = ["whole", "summary", "nothing"] as const;

export type ChatOnReopen = (typeof CHATS_ON_REOPEN)[number];

export const CHAT_ON_REOPEN_AS_BUILT: ChatOnReopen = "summary";
