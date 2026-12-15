# Waywr handoff

The workflow and UI branch starts from the merged v0.1.0 publisher fix. F9
now opens a selectable inbox for the current topic. The chat banner previews a
request, D expands its explanation, and Enter opens the selected action.
Planning answers carry the chosen question ID and revision. Opening a request
preserves the chat draft.

The TUI regressions cover a blocked check, multiple questions, selection through
refresh and a superseded question. The coordinator now gets guidance to lead
with the prerequisite. Its wording in ordinary project use still needs a human
trial. Next, try a real prerequisite in this build, then simplify the approval
flow. Task-based QA remains a separate slice.

[Current plan](agents/usability-plan.md) · [Controls](tui-controls.md) ·
[Task-based QA](agents/task-profile-routing.md)
