# Waywr handoff

Branch: `plan/usability-and-installation`; audited source `dc9b342`.
Current task: investigate the reported Rust audit failure. The current branch
already has the fixes; main and Dependabot PR14 still contain affected versions.
Read [AGENTS](../AGENTS.md), then task-relevant notes. Remote delivery stays with
the user; no push, merge or release is authorized.

## Checkpoint

[Rust audit follow-up](reports/rust-audit-2026-11-17.md) identifies the failing
heads and the existing security commit `5937110`. Both local lockfiles pass today's
strict audit; locked workspace compilation and notices also pass. Rust stays at 1.99.0.
Security-only patches for main and PR14 are prepared under the ignored directory
`target/security-review/2026-11-17/`; fixture application and before/after audits
pass. Neither target branch was changed; full target builds/hosted reruns remain.
The user reported the usability PR's checks passing after the
[local pre-push correction](reports/ci-review-2026-11-12.md).

## Next action

User reviews/lands the separate security fixes and reruns the affected hosted
checks. Keep the usability PR unmerged until the significant proposal → coordinator
→ workers → working app journey succeeds: [brief](../examples/release-acceptance-brief.md)
and [acceptance notes](agents/release-acceptance.md). Native-run permission and
role/model choices remain pending; human approval must cover the actual scope.
No operator app/service/configuration changes or model calls occurred.

Public install and [release automation](reports/release-pipeline-2026-11-11.md)
are implemented; CLI update/uninstall and first publication remain separate work.
