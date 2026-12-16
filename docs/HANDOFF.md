# Waywr handoff

Opening a renamed, idle project now consults the running owner and restarts it
at the verified location. The coordinator service repairs linked worktrees and
mutable history paths before scheduling. The same-filesystem move and older
service limits are in [project layout](project-layout.md#moving-a-project-folder).

The [isolated startup check](../tests/moved_project_startup.py) reached the
terminal after live and offline moves, retained dirty Git work, and read the
updated history projection. A copy and an undelivered command stayed fenced.
The rebuilt preview also reopened the moved operator project, repaired its
linked worktree, and displayed a connected session. All three delivered workflows
and the request log were present after reconnecting.

Next slice: show a missing prerequisite on the main screen, offer its check and
resume after success. See the [current plan](agents/usability-plan.md). Five
earlier context/history regressions remain outside this checkpoint.
