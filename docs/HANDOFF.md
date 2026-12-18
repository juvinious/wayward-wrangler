# Waywr handoff

Workboard's installed build included working-branch review, but its project service
still ran the previous build. The handbook check passed at `54ed7e1`; the working
branch was at `b3a7727`. A failed older worker had left a live systemd group.
Reopening can now collect a helper with matching failure receipt, invocation and
attempt directory before handing over. Active and unidentified attempts still
defer the update. Next live check is the service handover and handbook branch tip.
[Session compatibility](project-layout.md#session-compatibility) ·
[Working branch and review](ordinary-project-workflow.md#setup-and-baseline)

New runners already clean up owned assignment children. The earlier sign-in and
delivery observations are in the [Workboard trial](reports/workboard-review-repair.md).
