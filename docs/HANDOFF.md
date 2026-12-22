# Waywr handoff

Start each session by checking the branch. Follow the
[Git and review boundary](../AGENTS.md#git-and-review-boundary) before editing,
creating a branch, or performing GitHub operations involving `main`. PR #29 merged at `f6f4a21`. Work continues on `feat/agent-coordination`.
Release preparation is on hold.

On this branch, assignments exchange scoped messages and receive compact
handoffs from named dependencies. QA sees the commits and blocking findings
from a prerequisite review. Reviewers see the tested revision and observed
criteria from prerequisite QA. Implementation handoffs use the submitted
summary. The [live coordination comparison](reports/coordination-trial-2026-12-22.md)
delivered both temporary projects. The simple fix used one implementation
worker. The CSV task added a second worker after QA requested a runnable
harness. Combined checks passed. Two separate QA attempts failed, including
one over the criterion byte limit. Four coordinator waits consumed 104,103
input tokens. The coordinator can now delegate and request a wake on new input or
settlement in one turn. Late waits no longer cause a rejection. QA gives
field-specific feedback and lets the tester correct its plan in the same
assignment. Isolated service and SDK tests cover the two trial failures.
Next is operator review. Live token savings and provider behavior with the
new scheduling choice remain unmeasured.
See [team coordination](provider-selection.md#how-assignments-coordinate).

For partial implementations the coordinator now receives the local settlement
diagnosis when preparing its next decision. A verified attempt can request a
guarded continuation. An uncertain attempt points back to its saved evidence.
Isolated service coverage includes explicit PARTIAL reports, observed exits
without provider results, changed files and uncertain receipts.
See [saved worker recovery](ordinary-project-workflow.md#continue-from-saved-worker-files).
The [troubleshooting assignment](agents/usability-plan.md#workflow-recovery-checkpoint)
is a separate outstanding proposal.

After PR publication, `/deliverable` shows draft status and how the same-named
local topic compares to the PR head. The operator can confirm a local
fast-forward or mark a draft ready for review. The isolated repair trial
covered stale heads, a dirty checkout, and both confirmations using a bare
Git remote and simulated GitHub responses. Hosted actions from this card
remain unverified. See [PR delivery](ordinary-project-workflow.md#repair-an-existing-pull-request).

New ordinary requests keep worker and integration branches in the project’s
private Git repository. F3 → Project can select an existing GitHub PR as the
destination. After checks, `/deliverable` previews and confirms an update to
that PR. Local delivery and already initialized requests retain their saved
destinations. The isolated trial exercised two worker submissions, the real
combined check, publication against a bare remote, and preservation of staged
and unstaged topic edits. GitHub responses were simulated. Next is operator
review of the branch and a hosted PR trial. See
[repair an existing pull request](ordinary-project-workflow.md#repair-an-existing-pull-request).

Worker-reported limitations are now advisory. The active workflow reclassifies
legacy worker entries and sends a checked closeout back to the coordinator for
one reassessment. Assigned requirements and explicit deferrals retain their
status. The Sumshade trial exposed 26 open worker entries on one PR repair.
The changed service has not been run against that live request.

The TUI now retrieves saved worker follow-ups across the project after
delivery. The picker shows the originating request and task and supports
categories, including labeling older deferrals. Enter on a saved item opens
an editable new request. Isolated service and TUI tests exercised deferral,
delivery, categorization, and drafting. The next operator check is to open
`/defer` in Sumshade after updating. See
[closeout follow-ups](ordinary-project-workflow.md#deferring-a-worker-follow-up).

After v0.2.0, worker submissions and working-branch delivery scan incoming Git
blobs, including intermediate commits and tracked binaries, for project/home
paths, private-key headers and recognized GitHub tokens. Approved project
security commands run with the combined checks. A failing scanner blocks a
passing result, and its output stays out of the receipt.
See [project checks](ordinary-project-workflow.md#running-project-security-checks).

Left-drag copies visible chat and read-only panel text on release. The scripted
TUI exercised real mouse events, terminal OSC 52 output and an isolated X11
clipboard. See [TUI controls](tui-controls.md). Wayland clipboard integration
and authenticated model execution were not exercised in this slice.

The clipboard feature added base64 to the shipped crates. Its notices are now
included. The isolated source-install check rebuilt and updated through the
installed launcher and verified that existing project state survived.

Open privacy work includes project-specific identifiers, exceptions, and
checking the actual distribution artifacts. Project recipes can cover these
today. Four previously observed backend failures also occur on the pre-privacy
baseline (native worker result, capacity continuation, neutral planning and
default profile validation). Changes are local for review.
