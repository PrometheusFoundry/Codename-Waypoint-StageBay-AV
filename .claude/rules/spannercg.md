# SpannerCG code-graph workflow

SpannerCG is the shared local code-knowledge graph for this developer's projects. It is an auxiliary navigation and impact-analysis index, not the source of truth.

## When to use it
- Before non-trivial architectural changes, broad refactors, cross-module bug fixes, or changes to shared interfaces, check whether the SpannerCG MCP tools are available.
- Use `spannercg_explore` to trace relevant symbols, callers/callees, imports, dependencies, and likely impact before editing.
- Use `spannercg_list_repos` when cross-repository context is relevant to the task.
- Prefer targeted graph exploration over repeatedly opening unrelated files, but inspect the actual source files before making changes.

## Reliability and boundaries
- If SpannerCG is unavailable, the local Spanner Omni service is stopped, or this repository is not indexed, say so briefly and continue with ordinary source inspection. Never imply a graph query succeeded when it did not.
- Treat graph results as navigation hints. The checked-out source, tests, project documentation, and runtime behavior remain authoritative.
- Verify symbol names, signatures, call sites, and dependencies against the current working tree before editing.
- Do not assume the graph is current after code changes. Re-index/sync using the installed SpannerCG CLI when required by the local workflow.
- Do not put credentials, tokens, private keys, customer data, production exports, or other secrets into the graph. Respect this repository's existing ignore rules and data-handling constraints.
- Do not change SpannerCG backend configuration, database identity, global agent permissions, or MCP trust settings from a project task.
- Keep each repository's graph identity distinct. Cross-repository queries are for dependency/context discovery, not permission to modify another repository.

## Expected change workflow
1. Identify the task and relevant source-of-truth docs.
2. Explore the graph for the key symbols and impact radius when useful.
3. Read the actual affected source and tests.
4. Implement the smallest coherent change.
5. Run the repository's required checks.
6. Refresh the local graph with the documented SpannerCG workflow when the index is stale or after a significant structural change, then verify the graph reflects the current tree.
