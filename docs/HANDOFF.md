# Waywr handoff

PR #30 merged coordination and working-branch recovery into `main` at
`76aa89e`. The `feat/project-privacy-checks` integration combines that revision
with the private identifier rules and release archive checks from `3c96304`.
The [workflow guide](ordinary-project-workflow.md#checking-private-identifiers-and-release-tarballs)
covers configuration, exact-content exceptions, and archive limits.

[Team coordination](provider-selection.md#how-assignments-coordinate) covers
scoped messages and revision-specific review and QA handoffs. Isolated tests
exercise those handoffs, saved worker continuation, and local delivery across
equivalent Git histories. The privacy fixture builds a package with a generated
private identifier, observes the refusal, and verifies the clean rebuild.

Next is hosted review of the combined privacy branch. After integration, the
remaining [recovery work](agents/usability-plan.md#workflow-recovery-checkpoint)
is a read-only troubleshooting assignment and an inactivity policy for quiet
workers. Then compare token use on the same workload. The
[earlier trial](reports/coordination-trial-2026-12-22.md) used different
workloads. Hosted PR repair through Waywr and a privacy check on a downloaded
artifact still need end-to-end verification. Release remains on hold.

The prior baseline recorded four unrelated backend failures involving native
worker results, capacity continuation, neutral planning and default profile
validation.
