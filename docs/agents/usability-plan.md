# Current implementation plan for agents

Read the [product roadmap](../roadmap.md) for outcomes and
[AGENTS](../../AGENTS.md) for policy. [HANDOFF](../HANDOFF.md) selects the current
slice. This document is the implementation sequence, not a user guide or evidence
of completed ordinary use.

## Product order

1. Broad provider/model support through the shared runtime. It is implemented;
   do not reintroduce native model allowlists or provider-specific coordinators.
2. Application fluidity and distribution. Interrupt/leave/pause, live input,
   compatible busy attachment and obsolete-session renewal are implemented.
   Public install and update shipped in v0.1.0. Uninstall remains planned.
3. Coordination through a substantial application. Use actual task delivery across
   selected models to improve it; catalog coverage and fixtures are insufficient.

## Current priority

A coordinator whose shared runtime has exited without a usable response must
leave one actionable request. The operator can request a fresh decision in F9.
Preserve the failed call and approved work. Keep incomplete host attempts,
worker effects and checks outside this recovery path. An older service stopped
on a validated failed decision should be eligible for idle handover.

Delivered follow-ups now get a fresh approvable workflow. F9 opens the current
topic's requests and accepts answers to individual questions while preserving
the draft. Both preceded this slice. QuickCalc completed the
[ordinary workflow trial](release-acceptance.md#quickcalc-live-result).
Task-based QA and desktop notifications remain separate work.

The [installer report](../reports/public-installer-2026-11-11.md) records the
earlier local acceptance. The [release guide](../releases.md) covers publication.

## Preserve while implementing

Keep source, Git history, dirty worktrees, exact execution ownership and frozen
approval/result checks. Old Waywr configuration/context can be retired through
startup renewal; it must not remain a live dependency. Compatibility with retired
native provider routes is not a migration goal. Catalogs/options stay outside core
coordination, and model capabilities do not imply equal model quality.

Use one observable acceptance failure, focused underlying TDD and proportionate
verification. A broken harness/compiler is not behavioral red. Account calls and
operator installation are not inferred from a fixture. Git writes stay local.
See [development approach](development-approach.md) and AGENTS for the full rules.

## Selective prior evidence

The [earlier implementation plan](../archive/usability/2026-11-11-implementation-plan-before-doc-split.md)
retains completed slices and their observations; do not load it by default.
[Distribution notes](distribution.md), [interaction checks](../reports/interaction-verification-2026-11-11.md)
and [security findings](../reports/security-audit-2026-11-08.md) retain focused evidence.
Use these only when relevant; old permissions/status are not current authority.
