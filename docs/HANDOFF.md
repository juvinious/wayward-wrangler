# Waywr handoff

Branch: `plan/usability-and-installation`; security task base `77b6024`.
Current checkpoint: patched new Rust/npm/Python security findings. Read
[AGENTS](../AGENTS.md), then the [dated findings](reports/security-update-2026-12-14.md).
The user owns all remote delivery; no push, merge or publication.

## Implemented and checked

Patched JSON/URL/ws dependencies and replaced yanked Rust releases. Optional
Python dependencies now use upstream meteorjson releases; orjson is absent.
Both strict Rust audits, npm audit and Python OSV checks are clean. Compilation,
frozen packet bytes, IPC/runtime fixtures, Python checkpoint persistence and real
isolated packaged startup/detach pass. Rust remains at 1.99.0; provider SDK pins unchanged.
No operator installation/service/configuration or model calls were involved.

## Next action and limits

User reviews/pushes local fixes. Main is still 085cc6c with older vulnerabilities;
feature-branch checks alone cannot clear its scheduled audit. A security-only main
patch is prepared at `target/security-review/2026-12-14/main-security.patch`, checked
against file fixtures. Main's full build/hosted rerun and dependency PR updates remain.
Meteorjson's upstream security window ends May 31, 2027; reassess optional Python
support before then. The dated report carries exact scope and verification limits.

The user has not run the significant trial and wants other changes first. Keep
that trial pending: [Workboard brief](../examples/release-acceptance-brief.md),
[acceptance notes](agents/release-acceptance.md). No new feature request or model-run
permission is inferred. The usability PR stays unmerged pending the accepted trial.
Public installer/release automation exist; CLI update/uninstall and first
publication remain separate work.
