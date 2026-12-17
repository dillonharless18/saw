import { PRICES_READ_ON, PRICES_SOURCE } from "../model/prices";
import { tokenTotal, type Spent } from "../model/usage";
import { spentBreakdown, spentSummary } from "./spentWords";

export const RESTORED_LABEL = "The first ask, which brought the earlier conversation back";

export interface SpentSummaryProps {
  label: string;
  name: string;
  spent: Spent;
  className?: string;
  restored?: Spent;
  lensCost?: string | null;
}

export function SpentSummary({ label, name, spent, className = "", restored, lensCost = null }: SpentSummaryProps) {
  return (
    <details className={`spent ${className}`.trim()} aria-label={name}>
      <summary>
        {spentSummary(label, spent)}
        {lensCost && ` · ${lensCost}`}
      </summary>
      <dl>
        {spentBreakdown(spent).map(([kind, count]) => (
          <div key={kind}>
            <dt>{kind}</dt>
            <dd>{count}</dd>
          </div>
        ))}
      </dl>
      {restored && tokenTotal(restored.tokens) > 0 && <p>{spentSummary(RESTORED_LABEL, restored)}</p>}
      <p>
        Priced at Anthropic's published rates, read <time dateTime={PRICES_READ_ON}>{PRICES_READ_ON}</time> from{" "}
        <span className="spent-source">{PRICES_SOURCE.replace("https://", "")}</span>.
      </p>
    </details>
  );
}
