export interface Span {
  from: number;
  to: number;
}

function joined(spans: readonly Span[]): Span[] {
  return [...spans]
    .sort((one, other) => one.from - other.from)
    .reduce<Span[]>((all, next) => {
      const last = all.at(-1);
      return last && next.from <= last.to ? [...all.slice(0, -1), { from: last.from, to: Math.max(last.to, next.to) }] : [...all, next];
    }, []);
}

export function insideOf<S extends Span>(stretches: readonly S[], spans: readonly Span[]): S[] {
  const cuts = joined(spans);
  return stretches.flatMap((stretch) =>
    cuts.flatMap(({ from, to }) => {
      const start = Math.max(stretch.from, from);
      const end = Math.min(stretch.to, to);
      return start < end ? [{ ...stretch, from: start, to: end }] : [];
    }),
  );
}

export function outsideOf<S extends Span>(stretches: readonly S[], spans: readonly Span[]): S[] {
  const cuts = joined(spans);
  return stretches.flatMap((stretch) => {
    const left: S[] = [];
    let from = stretch.from;
    for (const cut of cuts) {
      if (cut.to <= from || cut.from >= stretch.to) continue;
      if (cut.from > from) left.push({ ...stretch, from, to: cut.from });
      from = Math.max(from, cut.to);
    }
    if (from < stretch.to) left.push({ ...stretch, from, to: stretch.to });
    return left;
  });
}
