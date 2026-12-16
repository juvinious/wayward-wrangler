# Waywr handoff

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
Operator feedback and live inference with these changes remain unverified.

PR and release builder setup now retries package downloads with refreshed indexes
after an Ubuntu mirror 404. Local bootstrap checks passed. Hosted validation
requires the next push.

Next is the [larger application trial](roadmap.md#coordination-through-a-substantial-application).
Earlier context/history test failures remain outside this checkpoint.
