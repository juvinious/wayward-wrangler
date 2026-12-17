# Waywr handoff

Reattach after delivery: the replacement service clears an inherited scheduler
warning on its first healthy pass. Cleanup defers when the project or Git lock
is held. Isolated service IPC and worktree tests covered stale recovery, resumed
cleanup and a genuine scheduler fault. Live reattach with this fix is unverified.

The operator verified a live follow-up through revision, approval, delegation,
detach, reopen and final delivery, and checked Simple, Advanced and `/status`.
An open TUI now rings on new delivery. A PTY test observed one bell per new
delivery, including a retained delivery received on reconnect. Worker progress
and startup history stayed quiet. Audible or visual presentation depends on
the operator’s terminal settings.

Coordinator context retains unlinked review notes and applies validated
dispositions to findings with known commit identities. The five earlier
context/history failures and the new review-note regression pass locally.
PR CI now includes them. The checks use isolated state and saved provider
responses.

The paired TUI reopened a disposable project after two same-filesystem moves,
including a different parent. Its draft, dirty worktree and history survived
and both old paths stayed absent. Late writes and missing-database reconnects
have focused regressions. See [moving a project](project-layout.md#moving-a-project-folder).

`/roles` sets project worker limits and profile choices for each role. Simple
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

Next: prepare the release.
The [larger application trial](roadmap.md#coordination-through-a-substantial-application)
remains a later milestone.
