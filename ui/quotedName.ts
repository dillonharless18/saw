export const quotedName = (name: string): string => JSON.stringify(name).replace(/</g, "\\u003c").replace(/>/g, "\\u003e");
