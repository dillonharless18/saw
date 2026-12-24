type ByLanguageAndWord = Readonly<Record<string, Readonly<Record<string, string>>>>;

export const inTextOrder = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

export const listedInWordOrder = <Listed>(kept: ByLanguageAndWord, listed: (language: string, word: string, held: string) => readonly Listed[]): Listed[] =>
  Object.keys(kept)
    .sort(inTextOrder)
    .flatMap((language) =>
      Object.keys(kept[language])
        .sort(inTextOrder)
        .flatMap((word) => listed(language, word, kept[language][word])),
    );
