import type { Finding, Severity } from "./types";

const RANK: Record<Severity, number> = { Error: 0, Warning: 1, Info: 2 };

/** Error, then Warning, then Info; the core's order is kept within a severity. */
export function sortFindings(findings: Finding[]): Finding[] {
  return findings
    .map((f, i) => ({ f, i }))
    .sort((a, b) => RANK[a.f.severity] - RANK[b.f.severity] || a.i - b.i)
    .map(({ f }) => f);
}
