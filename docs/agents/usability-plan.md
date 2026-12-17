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

## Plan review checkpoint and next slice

Simple view opens a readable approval decision and accepts natural-language
revision requests. Advanced retains the detailed scope editor. Isolated
acceptance covers revising a plan and approving the updated revision.

Combined checks now surface recognizable missing tools and packages on the main
screen. F9 reruns the saved commands after setup. An isolated project exercised
failure, operator recheck and coordinator continuation on the same revision.
See [check prerequisites](../ordinary-project-workflow.md#when-a-check-needs-a-system-dependency).

Simple view pins the open topic’s activity and required action above the
composer. Both views show agent messages, live activity and elapsed time. Advanced includes inline usage and detailed service events. Simple offers usage through `/status`. Terminal checks cover
assignment, coordinator, checks, question and delivery, plus reconnecting and
a stopped scheduler. See [everyday status](../tui-controls.md).

Simple view now takes the coordinator from model and thinking selection to one
context-sharing confirmation. A stored switch applies after the current turn.
The isolated acceptance checks the active and pending labels, next-call routing
and worker profile after reopening. See [model selection](../provider-selection.md#runtime-and-model-selection).

The [team controls](../provider-selection.md#team-profiles-and-max-workers) support
role defaults, per-assignment choices and a project worker limit. Isolated checks
cover named-profile selection, mixed worker/reviewer packets, live project limits
and ceilings retained in approved requests. Simple plan review shows the team
and F6 shows reserved assignment models.

The operator verified revision, approval, delegation, detach, reopen and final
delivery on a live follow-up, and checked Simple, Advanced and `/status`.
The [larger application trial](../roadmap.md#coordination-through-a-substantial-application)
follows separately. Its live provider run needs operator authorization.

## Next coordination work before delegated QA

Make the effective call boundary visible when saving roles or profiles. A saved
worker default can affect the next eligible reservation. An active coordinator
switches at a settled turn boundary. Show whether a current request pins a
different profile or needs a policy change, and offer the applicable action
from that screen.

The first proposed recovery slice is a rate-limited coordinator on the shared
runtime. Today its post-send error can lose the refusal classification before
the scheduler sees it. Drive the real runtime against a local test endpoint:
one explicit refusal with a retry time, one already approved fallback, and one
in-flight worker. Verify that the next coordinator decision uses the same scope
and current worker results, the worker runs once, and detach/reopen preserves
the wait or switch. A dropped connection must not authorize automatic replay.

Then cover exhausted quota, missing credentials and context overflow separately.
Show a retry time only when known; offer an authorized model switch or sign-in
as appropriate. For a confirmed oversized input, rebuild the next call from
mandatory request state and paged evidence. If the minimum packet cannot fit,
explain the constraint and offer a suitable approved model. Verify output
truncation separately: partial decisions cannot start work. These are proposed
behaviors; delegated QA follows this work.

## Workflow recovery checkpoint

The operator confirmed the live task recovered and completed after its request
log exceeded the old reader limit. Waywr rebuilds model-facing history from
committed events and collapses repeated attention notices. History, Git output,
records and captured checks share the same paged evidence store. Provider context
limits and mandatory packet inputs still apply.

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
