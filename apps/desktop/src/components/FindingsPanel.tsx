import { sortFindings } from "../findings";
import type { Finding } from "../types";

export function FindingsPanel({ findings }: { findings: Finding[] }) {
  const sorted = sortFindings(findings);
  return (
    <section aria-label="Findings" className="panel">
      <h2>Findings</h2>
      {sorted.length === 0 ? (
        <p className="muted">No findings.</p>
      ) : (
        <ul className="findings">
          {sorted.map((f, i) => (
            <li key={i} className={`finding sev-${f.severity}`} data-severity={f.severity}>
              <strong>{f.severity}</strong> <code>{f.code}</code>{" "}
              <span className="muted">{f.subject}</span>
              <p>{f.message}</p>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
