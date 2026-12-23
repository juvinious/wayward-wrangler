# Current implementation plan for agents

Read the [product roadmap](../roadmap.md) for outcomes and
[AGENTS](../../AGENTS.md) for policy. [HANDOFF](../HANDOFF.md) selects the current
slice. This document is the implementation sequence, not a user guide or evidence
of completed ordinary use.

## Project privacy and release artifacts

The isolated project acceptance builds a release tarball containing a configured
literal absent from tracked source. The combined check rejects it and accepts
a clean rebuild. Incoming Git history is checked through the delivery path.
See [configuration and exact-content exceptions](../ordinary-project-workflow.md#checking-private-identifiers-and-release-tarballs).
Hosted artifact downloads and earlier published releases are outside this slice.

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
The subsequent [Workboard trial](../reports/workboard-review-repair.md) reached
local `main` after operator verification of the application and its editor handbook.

## Coordinator continuity and delegated QA

The [provider guide](../provider-selection.md#when-the-coordinator-hits-a-provider-limit)
describes the implemented call boundaries and recovery actions. Coverage includes
the shared bridge, two HTTP protocols through the runner, and a service handover
with a previously reserved worker and a reopened project. The scheduler test
uses saved receipts and a fixture worker result. Live account exhaustion remains
unverified. Keep discussion grants, request policy and task pins distinct when
extending routing. See [delegated verification](task-profile-routing.md#delegated-verification) for tester routing, observed results and verification limits.

## Assignment sizing and communication

The configured worker maximum is a
ceiling. A small edit should use one implementation assignment. Split a larger
request where work can proceed independently or has a clear handoff. Give each
assignment its own acceptance criteria, relevant files and dependency results.
Keep required independent review and QA in either case.

When one assignment needs another's input, route a short, addressed question
and reply through the project service. Keep the exchange scoped to the same
request, visible to its coordinator, and available after detach or restart.
A running agent should be able to receive the answer at a supported input
boundary. A waiting assignment should leave capacity for the agent that can
answer. Avoid broadcasting full transcripts or requiring every assignment to
discuss every change.

Acceptance example: an implementation worker asks its sibling to clarify an
interface. The reviewer and tester then compare the behavior and agree which
case to check. Preserve each role's findings and evidence, including any
disagreement for the coordinator to resolve. Agreement alone does not sign
off a revision. A simple independent task should complete without any exchange.

The service now freezes an assignment directory and compact dependency results.
The shared runtime supports addressed messages on these packets. Isolated SDK
tests exercise live receipt and reopening a conversation. The
[live comparison](../reports/coordination-trial-2026-12-22.md) measured a simple fix
and a dependent CSV delivery with two implementation workers, review and QA.
Isolated service and SDK checks now cover correcting QA plans in the same
assignment, waiting for a delegated result, and handling a result that arrives
during a wait decision. An authenticated comparison of the new behavior remains
open. See [team communication](../provider-selection.md#how-assignments-coordinate).

### Review and QA handoffs

When one assignment names another as a dependency, its worker should be able
to act on the saved submission, review or QA observations. The service includes
the disposition and revision. Isolated dispatch tests cover a tester receiving a
review finding and a reviewer receiving a tester’s observed criterion on a
specific commit. Keep these handoffs compact. They do not add a delivery gate,
schedule extra agents or replace independent verification.

A reviewer queued behind a failed or blocked QA assignment can inspect its
settled verdict when the tested commit matches a named review target. The
isolated regression exercises both outcomes, checks the review packet, and
keeps each revision ineligible for pinned QA approval.

## Workflow recovery checkpoint

A coordinator investigating partial work should see whether the service verified
the original attempt’s local receipt. The saved-work summary now reports verified or
unconfirmed settlement. The regression covers a stopped worker with staged and untracked changes,
a matching receipt, and a second observation with uncertain settlement.
Keep the ordinary continuation checks at dispatch. This slice does not add a
troubleshooter profile or authorize replay.

The isolated local-delivery regression covers a diverged approved working tip
with the same tree as the baseline or the checked repair. Both histories are
preserved and the saved checks run on the joined commit after reopening.
Distinct contents expose a baseline decision in the coordinator's checkout
summary. A typed confirmation still waits for the operator.

For recurring delivery failures, the service should verify the cause, apply
a scoped repair when it can prove the result, and report the outcome to the
coordinator. For unfamiliar failures, a proposed troubleshooting assignment
would let the coordinator delegate inspection of the affected task's Git
state, check results and receipts. It would return a diagnosis and a suggested
service operation. Ask the user when the alternatives would change their work
or require additional authority. A separate troubleshooting role is still a proposal.

The operator confirmed the live task recovered and completed after its request
log exceeded the old reader limit. Waywr rebuilds model-facing history from
committed events and collapses repeated attention notices. History, Git output,
records and captured checks share the same paged evidence store. Provider context
limits and mandatory packet inputs still apply.

Delivered follow-ups now get a fresh approvable workflow. F9 opens the current
topic's requests and accepts answers to individual questions while preserving
the draft. Both preceded this slice. QuickCalc completed the
[ordinary workflow trial](release-acceptance.md#quickcalc-live-result).
The operator also confirmed the terminal delivery bell.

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
