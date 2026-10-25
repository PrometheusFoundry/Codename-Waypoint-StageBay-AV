// Mirror of CalculationResult from docs/ui/ui-contract.md. Do not diverge.
export type Um = number; // integer micrometres
export type Severity = "Info" | "Warning" | "Error";
export type RuleKind = "VerticalTransition" | "Slack" | "ServiceLoop" | "Allowance";
export type ContributionSource =
  | { type: "Segment"; segment_id: string; source: string }
  | { type: "Rule"; rule_id: string; kind: RuleKind; revision: number };
export interface Contribution {
  label: string;
  source: ContributionSource;
  length_um: Um;
}
export interface Finding {
  severity: Severity;
  code: string;
  subject: string;
  message: string;
}
export type StockSelection =
  | { type: "Selected"; length_um: Um; catalog_revision: string }
  | { type: "Unresolved" };
export interface CalculationResult {
  engine_version: string;
  route_id: string;
  contributions: Contribution[];
  measured_path_um: Um | null;
  required_length_um: Um | null;
  stock: StockSelection;
  findings: Finding[];
  resolved: boolean; // computed by the core (is_resolved), never by the UI
}
