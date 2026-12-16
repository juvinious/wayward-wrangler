# Waywr handoff

Local delivery preserves unrelated files. A checkout conflict now appears as
an action on the main screen and in F9. The notice names the affected path,
gives instructions for tracked edits or an incoming file collision, and clears
when the service resolves delivery. See [local delivery](ordinary-project-workflow.md).

A scheduler regression covers collisions, staged edits and automatic delivery.
The 80-column terminal regression opens the instructions with F9 and Enter,
checks refresh after resolution and preserves the chat draft. Verification used
isolated fixtures. Reopen the workflow preview to try it.

Next slice: show a missing prerequisite on the main screen, offer its check and
resume after success. See the [current plan](agents/usability-plan.md). Earlier
context/history test failures remain outside this checkpoint.
