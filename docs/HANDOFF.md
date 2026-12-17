# Waywr handoff

The operator verified a live follow-up through revision, approval, delegation,
detach, reopen and final delivery, and checked Simple, Advanced and `/status`.
They report that reattach now works and confirmed the delivery bell. Isolated
service tests also covered deferred cleanup and a genuine scheduler fault.

Coordinator context retains unlinked review notes and applies validated
dispositions to findings with known commit identities. The five earlier
context/history failures and the new review-note regression pass locally.
PR CI now includes them. The checks use isolated state and saved provider
responses.

The paired TUI reopened a disposable project after two same-filesystem moves,
including a different parent. Its draft, dirty worktree and history survived
and both old paths stayed absent. Late writes and missing-database reconnects
have focused regressions. See [moving a project](project-layout.md#moving-a-project-folder).

`/roles` shows whether Space adds or removes the selected profile for the
highlighted role, or how to replace its default. A rendered keyboard test covers
both toggle directions and the single-profile case. Simple
plan review shows role models and the approved limit. F6 shows which model took
each assignment. See [team profiles](provider-selection.md#team-profiles-and-max-workers).

An isolated project exercised capped and unlimited reservations, mixed provider
packets and a coordinator-selected worker profile. The limit applies across the
project’s outstanding assignments; the service allows one active parent workflow.
The live follow-up confirms delegation. Mixed-role routing and the worker limit
have fixture coverage.

PR and release builder setup now retries package downloads with refreshed indexes
after an Ubuntu mirror 404. Local bootstrap checks passed. Hosted validation
requires the next push.

Coordinator limits now reach the scheduler as typed outcomes. The retry deadline,
queued message and worker reservation survive reopen. Roles explains when new
settings take effect. See [coordinator limits](provider-selection.md#when-the-coordinator-hits-a-provider-limit)
and the [coordination checkpoint](agents/usability-plan.md#next-coordination-work-before-delegated-qa).
Verification used loopback providers and isolated project state. Live account
limits and real-provider fallback remain unverified.

Next: address the operator’s pending concern when supplied, then scope delegated
QA. Release preparation follows the [release guide](releases.md). The
[larger application trial](roadmap.md#coordination-through-a-substantial-application)
remains a later milestone.
