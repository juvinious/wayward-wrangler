# Waywr handoff

Waywr v0.2.0 is ready for maintainer review. Release commit `7ee600c` produced
the local Linux bundle. An isolated installation of the published v0.1.0
upgraded through `waywr update` and reopened the same project with its draft,
saved settings history, custom profile, and branch selection intact. The
packaged installer and slow IPC checks passed. Both checks used local download
transport and direct project services.

Next: maintainer pushes the branch, reviews CI, merges into main, and tags the
reviewed main commit. The hosted build and public download follow the tag.
[Release guide](releases.md) · [Workboard trial](reports/workboard-review-repair.md)
