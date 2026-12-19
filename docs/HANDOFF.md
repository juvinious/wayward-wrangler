# Waywr handoff

Waywr v0.2.0 is ready for maintainer review. Release commit `7ee600c` produced
the local Linux bundle. An isolated installation of the published v0.1.0
upgraded through `waywr update` and reopened the same project with its draft,
saved settings history, custom profile, and branch selection intact. The
packaged installer and slow IPC checks passed. Both checks used local download
transport and direct project services.

PR #26 passed audit and CodeQL on `c6757ab`. Linux CI expected detailed
usage in Simple view. The corrected reopen check verifies the compact summary,
switches to Advanced, and verifies the usage and saved profile after reopening.
The exact CI invocation passed locally. Next: push the test fix and confirm
hosted Linux CI before merging and tagging the reviewed main commit.
[Release guide](releases.md) · [Workboard trial](reports/workboard-review-repair.md)
