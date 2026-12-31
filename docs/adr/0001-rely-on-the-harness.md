# Lemnos relies on what the harness reports

Lemnos shows and keeps the steps a harness reports and does not investigate on its own. Comparing the work folder before and after each run was considered, because recorded runs changed files through commands without reporting a file change. It was rejected for simplicity.

## Consequences

- The files listed for a run may be incomplete, so Lemnos never says that no files were changed.
- A diff is shown only where the harness gave one.
