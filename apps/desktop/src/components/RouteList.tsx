import type { CalculationResult } from "../types";

interface Props {
  results: CalculationResult[];
  selectedId: string | null;
  onSelect: (routeId: string) => void;
}

export function RouteList({ results, selectedId, onSelect }: Props) {
  return (
    <nav aria-label="Routes" className="panel">
      <h2>Routes</h2>
      <ul className="route-list">
        {results.map((r) => (
          <li key={r.route_id}>
            <button
              type="button"
              aria-current={r.route_id === selectedId ? "true" : undefined}
              onClick={() => onSelect(r.route_id)}
            >
              <span>{r.route_id}</span>
              <span className={r.resolved ? "badge ok" : "badge bad"}>
                {r.resolved ? "Resolved" : "UNRESOLVED"}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}
