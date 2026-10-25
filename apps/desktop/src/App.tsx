import { useEffect, useState } from "react";
import { isTauri, loadFixtureResults } from "./api";
import { Breakdown } from "./components/Breakdown";
import { FindingsPanel } from "./components/FindingsPanel";
import { RouteList } from "./components/RouteList";
import type { CalculationResult } from "./types";

export function App() {
  const [results, setResults] = useState<CalculationResult[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const tauri = isTauri();

  useEffect(() => {
    if (tauri) return; // route listing arrives with the Tauri shell; nothing is invented here
    loadFixtureResults()
      .then((r) => {
        setResults(r);
        setSelected(r[0]?.route_id ?? null);
      })
      .catch((e) => setError(String(e)));
  }, [tauri]);

  const current = results.find((r) => r.route_id === selected) ?? null;

  return (
    <main className="layout">
      {error && <p role="alert">{error}</p>}
      {tauri && results.length === 0 && (
        <p className="muted">Route listing is not wired to the Tauri shell yet.</p>
      )}
      <RouteList results={results} selectedId={selected} onSelect={setSelected} />
      {current ? <Breakdown result={current} /> : <section className="panel" />}
      <FindingsPanel findings={current?.findings ?? []} />
    </main>
  );
}
