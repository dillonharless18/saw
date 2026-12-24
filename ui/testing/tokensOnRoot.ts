const root = () => document.documentElement;

export function nameTokensOnRoot(tokens: readonly string[]): void {
  for (const token of tokens) root().style.setProperty(token, token.slice(2));
}

export function takeTokensOffRoot(tokens: readonly string[]): void {
  for (const token of tokens) root().style.removeProperty(token);
}
