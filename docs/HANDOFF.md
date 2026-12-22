# Waywr handoff

Start each session by checking the branch. Follow the
[Git and review boundary](../AGENTS.md#git-and-review-boundary) before editing,
creating a branch, or performing GitHub operations involving `main`. PR #28 merged at `56e56ac`. The current branch is `feat/pr-delivery-and-ci`.

Checked local deliveries now offer explicit draft PR publication, separate
base and push remotes, local-only preparation, and an editable coordinator
request for failed CI. A checked follow-up can update the same PR. The
isolated acceptance test used real Git branches, a bare remote and simulated
GitHub responses, including an interrupted create. TUI tests cover explicit
preview, publication and the repair draft. Hosted publication, real CI status
and authenticated coordinator repair remain operator verification. The Sumshade
trial exposed divergent PR and working-branch histories with identical starting
trees. The service now joins those histories on its integration branch and
reruns the saved checks. Reopened blocked work and publication to an existing
PR with a dirty local checkout were exercised in isolated fixtures. The next
step is branch review. See [draft pull requests](ordinary-project-workflow.md#prepare-a-draft-pull-request).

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
