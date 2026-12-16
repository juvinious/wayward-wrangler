# Waywr handoff

The moved project reached final local delivery. Sumshade's combined checks
passed. Two unrelated untracked files in the target checkout held up its
fast-forward. Local delivery now preserves unrelated files, identifies tracked
changes and conflicting untracked or ignored paths, and resumes the saved
delivery after the conflict clears. Exact identity and execution fences still
apply. See [local delivery](ordinary-project-workflow.md).

Regression coverage exercises the scheduler through a blocked and completed
fast-forward and checks the terminal message. The operator can detach the old
view and reopen the workflow preview to pick up the fix.

Next slice: show a missing prerequisite on the main screen, offer its check and
resume after success. See the [current plan](agents/usability-plan.md). Earlier
context/history test failures remain outside this checkpoint.
