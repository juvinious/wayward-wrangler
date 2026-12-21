# Waywr handoff

Start each session by checking the branch. Follow the
[Git and review boundary](../AGENTS.md#git-and-review-boundary) before editing,
creating a branch, or performing GitHub operations involving `main`. The
approved branch `fix/delivery-privacy-and-closeout` contains the four local
commits through `71c6529`. Local `main` also points to that commit. Moving
local `main` requires a separate decision.

After Sumshade closeout, discuss the contribution workflow: keep local delivery
available and let a reviewed deliverable become a subject-named PR branch based
on its intended upstream target. Branch naming, publication and merge behavior
are design questions for that discussion.

Checked closeout now supports `/defer` for individual worker follow-ups. In
an isolated workflow, a saved user selection resumed the coordinator, preserved
the check receipt, and reached local delivery with the item still deferred.
The Sumshade workflow was inspected read-only. After updating, the operator can
select the audit mirror item in the TUI. See [closeout follow-ups](ordinary-project-workflow.md#deferring-a-worker-follow-up).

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
