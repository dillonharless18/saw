/** The readable part of anything thrown (Tauri rejects with plain strings). */
export const messageOf = (error: unknown): string => (error instanceof Error ? error.message : String(error));
