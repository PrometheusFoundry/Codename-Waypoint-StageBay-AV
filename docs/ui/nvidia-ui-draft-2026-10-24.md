# UI Draft (NVIDIA) 2026-10-24

> **UNVERIFIED draft, not integrated.** Text-only output from an NVIDIA model; not compiled, not reviewed, not in the repo.
>
> - Date: 2026-10-24
> - Command: `node ~/.claude/bin/nv.mjs strong <prompt-file>`
> - Requested model: nvidia/nemotron-3.5-lightning-30b-a3b (the helper's `strong` tier, remapped in nv.mjs on 2026-10-24 17:37; earlier today `strong` was nemotron-3.5-super-vl-120b-a12b)
> - Served model (API-reported): nvidia/nemotron-3.5-lightning-30b-a3b
> - Tokens: 209 prompt + 1689 completion = 1898
> - Status: see [[CablePath Status]]

---

Here is the concise specification for the first screen of the AV cable takeoff app.

### 1. Component Tree
```text
App
├── Sidebar
│   └── RouteList
├── MainContent
│   ├── BreakdownPanel
│   │   ├── AuditableSum
│   │   └── StockSelector
│   └── FindingsPanel
│       ├── FindingsList
│       └── SeverityFilter
└── StatusBar
```

### 2. TypeScript Types (mirroring Rust result)
```typescript
type Severity = 'Info' | 'Warning' | 'Error';

interface Contribution {
  label: string;
  source: string;       // route segment or rule name
  length_um: number;    // integer micrometres
}

interface StockSelection {
  length_m: number;     // selected length in metres (null if unresolved)
  catalog_revision: string;
  unresolved: boolean;  // true if catalog match failed
}

interface Finding {
  severity: Severity;
  code: string;
  subject: string;
  message: string;
}

interface TakeoffResult {
  contributions: Contribution[];
  measured_path_m: number;
  required_length_m: number;
  stock: StockSelection;
  findings: Finding[];
}
```

### 3. Tauri Command Signature (`src-tauri/src.rs`)
```rust
#[tauri::command]
pub fn calculate(
  route: Vec<f64>,       // waypoints or segments
  rules: Vec<String>,    // selection rules
  catalog: CatalogData   // stock catalog lookup
) -> Result<TakeoffResult, String> {
  // ... implementation returning the types above
}
```

### 4. React + CSS for the Main Screen
**`App.tsx`**
```tsx
import { useState } from 'react';
import { invoke } from '@tauri/api/tauri';
import RouteList from './Components/Sidebar';
import Breakdown from './Components/Breakdown';
import Findings from './Components/Findings';

export default function App() {
  const [result, setResult] = useState<TakeoffResult | null>(null);

  const runTakeoff = async () => {
    const route = [0.0, 1.5, 3.2]; // example data
    const rules = ['standard', 'high-density'];
    const catalog = {}; // loaded from file
    const data = await invoke<TakeoffResult>('calculate', { route, rules, catalog });
    setResult(data);
  };

  return (
    <div className="app">
      <button onClick={runTakeoff}>Calculate Takeoff</button>
      {result && (
        <div className="layout">
          <RouteList />
          <Breakdown result={result} />
          <Findings result={result} />
        </div>
      )}
    </div>
  );
}
```

**`Components/Breakdown.tsx`**
```tsx
import { Contribution, StockSelection, Finding } from '../types';

interface BreakdownProps { result: TakeoffResult; }

export const Breakdown: BreakdownProps = ({ result }) => {
  const totalMicrometres = result.contributions.reduce(
    (sum, c) => sum + c.length_um, 0
  );
  const totalMetres = (totalMicrometres / 1_000_000).toFixed(3);

  const { length: stockLength, catalog_revision, unresolved } = result.stock;

  return (
    <div className="breakdown">
      <h2>Contribution Breakdown</h2>
      <div className="auditable-sum">
        {result.contributions.map((c, i) => (
          <div key={i} className="contribution">
            <span className="label">{c.label}</span>
            <span className="source">{c.source}</span>
            <span className="length">
              {((c.length_um / 1_000_000).toFixed(3))} m
            </span>
          </div>
        ))}
        <hr />
        <strong>Measured Path: {result.measured_path_m.toFixed(3)} m</strong>
        <strong>Required Length: {totalMetres} m</strong>
      </div>

      {unresolved && (
        <div className="unresolved-notice">
          ⚠️ Stock selection unresolved. No guessed length displayed.
        </div>
      )}

      {result.stock.length !== undefined && !unresolved && (
        <div>
          <strong>Selected Stock:</strong> {result.stock.length.toFixed(3)} m 
          (Catalog Rev: {catalog_revision})
        </div>
      )}
    </div>
  );
};
```

**`Components/Findings.tsx`**
```tsx
import { Finding } from '../types';

interface FindingsProps { result: TakeoffResult; }

export const Findings: FindingsProps = ({ result }) => {
  // Sort: Errors first, then Warnings, then Info
  const sorted = [...result.findings].sort((a, b) => 
    (a.severity === 'Error' ? 0 : a.severity === 'Warning' ? 1 : 2) -
    (b.severity === 'Error' ? 0 : b.severity === 'Warning' ? 1 : 2)
  );

  return (
    <div className="findings-panel">
      <h2>Findings ({result.findings.length})</h2>
      <ul>
        {sorted.map((f, i) => (
          <li key={i} className={`finding ${f.severity.toLowerCase()}`}>
            <span className="code">[{f.code}]</span>
            <strong>{f.subject}</strong>: {f.message}
          </li>
        ))}
      </ul>
    </div>
  );
};
```

**`src/index.css` (essential styles)**
```css
.app { font-family: system-ui, sans-serif; padding: 2rem; }
.layout { display: grid; grid-template-columns: 200px 1fr 300px; gap: 2rem; align-items: start; }
.sidebar { background: #f4f4f4; padding: 1rem; border-radius: 4px; }
.breakdown { background: #fff; padding: 1.5rem; border-radius: 4px; box-shadow: 0 2px 4px rgba(0,0,0,0.1); }
.auditable-sum { border-top: 1px solid #eee; padding-top: 1rem; margin-top: 1rem; }
.contribution { display: flex; justify-content: space-between; margin-bottom: 0.5rem; }
.unresolved-notice { background: #fff3cd; color: #856404; padding: 0.5rem; border-radius: 4px; margin-top: 1rem; border: 1px solid #ffeeba; }
.findings-panel { background: #fff; padding: 1.5rem; border-radius: 4px; box-shadow: 0 2px 4px rgba(0,0,0,0.1); }
.finding { padding: 0.5rem; margin-bottom: 0.5rem; border-radius: 4px; }
.finding.error { background: #f8d7da; color: #842029; }
.finding.warning { background: #fff3cd; color: #856404; }
.finding.info { background: #d1e7dd; color: #0f5132; }
```
