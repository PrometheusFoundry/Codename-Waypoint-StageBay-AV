import { formatMetres } from "../format";
import { sortFindings } from "../findings";
import type { CalculationResult, Um } from "../types";

function Value({ id, um }: { id: string; um: Um | null }) {
  return um === null ? (
    <strong data-testid={id} className="unresolved">
      UNRESOLVED
    </strong>
  ) : (
    <strong data-testid={id}>{formatMetres(um)}</strong>
  );
}

/** Shows the core's numbers only. It never adds lengths together. */
export function Breakdown({ result }: { result: CalculationResult }) {
  const blocking = sortFindings(result.findings).filter((f) => f.severity === "Error");
  const needsBlockers =
    result.required_length_um === null || result.measured_path_um === null;
  return (
    <section aria-label="Calculation" className="panel">
      <h2>Route {result.route_id}</h2>
      <ol className="contributions">
        {result.contributions.map((c, i) => (
          <li key={i}>
            <span>{c.label}</span>
            <span className="muted">
              {c.source.type === "Segment" ? c.source.source : `${c.source.kind} r${c.source.revision}`}
            </span>
            <span>{formatMetres(c.length_um)}</span>
          </li>
        ))}
      </ol>
      <dl className="totals">
        <dt>Measured path</dt>
        <dd>
          <Value id="measured-path" um={result.measured_path_um} />
        </dd>
        <dt>Required length</dt>
        <dd>
          <Value id="required-length" um={result.required_length_um} />
        </dd>
        <dt>Selected stock</dt>
        <dd>
          {result.stock.type === "Selected" ? (
            <strong data-testid="selected-stock">
              {formatMetres(result.stock.length_um)}{" "}
              <span className="muted">({result.stock.catalog_revision})</span>
            </strong>
          ) : (
            <strong data-testid="selected-stock" className="unresolved">
              UNRESOLVED
            </strong>
          )}
        </dd>
      </dl>
      {(needsBlockers || result.stock.type === "Unresolved") && blocking.length > 0 && (
        <div role="alert" className="blockers">
          <h3>Blocking findings</h3>
          <ul>
            {blocking.map((f, i) => (
              <li key={i}>
                <code>{f.code}</code> {f.subject}: {f.message}
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}
