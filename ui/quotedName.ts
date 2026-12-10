export const jsonForContext = (value: unknown): string => JSON.stringify(value).replace(/</g, "\\u003c").replace(/>/g, "\\u003e");

export const quotedName = (name: string): string => jsonForContext(name);
