import { undoneWords, type Standing } from "./entries";

export function UndoneNote({ standing }: { standing: Standing }) {
  const words = undoneWords(standing);
  return words && <p className="muted small">{words}</p>;
}
