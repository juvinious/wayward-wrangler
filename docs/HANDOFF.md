# Waywr handoff

Local project setup and F3 → Project now distinguish the working branch from
the target for a confirmed merge. Checked work lands on the working branch.
Direct local delivery to the target or primary branch requires acceptance.
The operator reviews on the working branch and promotes through `/deliverable`.
[Project workflow](ordinary-project-workflow.md#manage-a-local-delivery)

Shift+← answers a single coordinator question in chat. F9 handles a queue
and keeps the selected question visible while replying. Both entry points
offer Go ahead, Decline and Custom reply for saved open-ended questions.
The custom editor starts focused. New coordinator
questions and deliveries ring the terminal bell while attached.
[Controls](tui-controls.md) · [Project workflow](ordinary-project-workflow.md)

Focused tests cover inline and inbox replies, preserving drafts across question
changes, a typed coordinator confirmation followed by a decline, and plain chat
feedback. A disposable PTY checks new questions, duplicate observations,
delivery and reconnect. These are local tests with no provider calls.

Workboard reached browser review at `b3a77279`; the operator's screenshot
reports passing combined checks and CSV QA. That request was approved under
the earlier pre-delivery validation policy and is awaiting disposition. The
updated trial brief puts browser review after delivery for future runs.
[Trial checkpoint](reports/workboard-review-repair.md) · [Trial procedure](agents/release-acceptance.md)

Assignment sign-in recovery still awaits ordinary verification when credentials
are needed. [Profile and role controls](provider-selection.md)
