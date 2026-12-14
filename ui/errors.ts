export const messageOf = (error: unknown): string => (error instanceof Error ? error.message : String(error));

export async function withFailureWords<T>(failureWords: string, work: () => Promise<T>): Promise<T> {
  try {
    return await work();
  } catch (error) {
    throw new Error(`${failureWords}: ${messageOf(error)}`);
  }
}
