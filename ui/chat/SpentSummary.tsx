import { PRICES_READ_ON, PRICES_SOURCE } from "../model/prices";
import type { Spent } from "../model/usage";
import { spentBreakdown, spentSummary } from "./spentWords";

export interface SpentSummaryProps {
  label: string;
  name: string;
  spent: Spent;
  className?: string;
}

export function SpentSummary({ label, name, spent, className = "" }: SpentSummaryProps) {
  return (
    <details className={`spent ${className}`.trim()} aria-label={name}>
      <summary>{spentSummary(label, spent)}</summary>
      <dl>
        {spentBreakdown(spent).map(([kind, count]) => (
          <div key={kind}>
            <dt>{kind}</dt>
            <dd>{count}</dd>
          </div>
        ))}
      </dl>
      <p>
        Priced at Anthropic's published rates, read <time dateTime={PRICES_READ_ON}>{PRICES_READ_ON}</time> from{" "}
        <span className="spent-source">{PRICES_SOURCE.replace("https://", "")}</span>.
      </p>
    </details>
  );
}
