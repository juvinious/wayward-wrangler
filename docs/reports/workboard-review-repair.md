# Workboard trial — repair before integration

Waywr build `8229e93`, Workboard baseline `955db0c`, proposal revision 1.
The operator approved the proposal. Codex coordinated and Opus submitted
`workboard-foundation` at `f57a43c`. Codex identified a case where invalid
input could be accepted and dispatched a separate Codex review of that commit.

The coordinator’s decision at sequence 24 requested a service-owned repair
checkout at the submitted revision. A dependency-free implementation assignment
had encountered overlapping write ownership. A repair with the foundation as
its start dependency was recorded, but the foundation was still submitted.
The repair had neither a checkout nor a base commit. Integration, `waywr-work`
and `main` all remained at the baseline. No browser candidate or CSV QA result
had been produced.

In the service, `start_dependencies_ready` admits review and QA on submitted
targets. An implementation assignment with the same dependency waits for a
later status. The coordinator could express its desired repair in prose but
could not start it on the reviewed commit through that path.

The regression to reproduce is a submitted change requiring rework on a path
owned by its original assignment. The repair should start from that exact
submission once its writer is settled, preserve the original review evidence,
and return a new submission for review. Check that a stale revision or an
unsettled writer prevents dispatch and that the delivery branch advances only
after the repaired result passes the ordinary gates.

## Repair checkpoint

Build `0a79cad` adds the coordinator's repair action. The isolated service
regression reproduced the stalled submission, then dispatched a new attempt on
the same local Git branch before integration. A simulated worker response
submitted the corrected descendant. The test verified the first result stayed
archived and a review of the prior commit could not authorize the replacement.
The first live handover found an attached TUI. After detach, the running
service executable was confirmed at build `0a79cad`. An ordinary reply to the
question saved by the old coordinator resumed the approved request. The service
recorded the foundation assignment running under Opus on attempt 2 with repair
parent `f57a43c`. Live resubmission and review were pending at this checkpoint.

The foundation was subsequently repaired at `57a283c` and integrated at
`7601276`. The next blocker arose during UI implementation. The local runner
published a failure receipt after a provider request, with no complete response,
valid result or submitted commit. Its checkout retained modified tracked files
and new UI, asset and script files. The runtime gave a generic provider error;
the specific cause is unknown. The coordinator asked how to resume from those
files. This case requires a fresh attempt on retained partial input. The
submitted-commit repair action does not cover it.

## Continuation from partial files

The new regression first failed with “Invalid coordinator decision” after the
service recorded a worker failure in a disposable Git project. The continuation
uses the existing checkout, starts a fresh operation with the original profile,
and archives the failed assignment in the same transaction. The fixture
simulates the local runner receipt and model replies. It exercises staged
and untracked files, a changed asset, competing ownership, an uncertain local
attempt, and a second failure with identical input. The live Workboard inbox
question still belongs to the operator. No chat reply is part of this change.

## Operator verification

The operator ran the application from `waywr-work`, followed the README
walkthrough and confirmed it worked. Waywr recorded candidate acceptance for
`b3a77279` and reported local delivery to that branch. The operator also
reported that the typed acceptance appeared only inside a service activity
entry. That finding led to the chat transcript change.

After the transcript fix, the operator confirmed acceptance, verified delivery
on `waywr-work`, and used `/deliverable` to merge the reviewed work into the
local `main` branch.

## Assignment sign-in recovery

During the editor handbook follow-up, `editor-handbook-docs` paused for xAI
sign-in at 10:29. At 10:30 the operator retried, and F6 showed the same
handbook assignment running on `xai/grok-4.5` under its existing approval.
The operator confirmed recovery while the worker was still writing the handbook.

The retry subsequently returned a completed model response and exited with
code 0. The runner recorded a failed receipt because a descendant still had
the worker checkout open. A read-only host check matched the invocation and
found a Node process running `main.js` in that checkout. The coordinator tried
to continue the saved draft, then asked the operator to confirm settlement
when the service rejected continuation. Sign-in and redispatch worked.
A later recovery assignment integrated the handbook. Combined checks passed at
`54ed7e1`, and the coordinator saved a question requesting the browser walkthrough.

After the next development update the launcher selected `b5be66f` while the
Workboard service still ran `cc0ca80`. The working branch still pointed to
`b3a7727`. The original failed worker's transient unit remained active with
MainPID zero and matched its receipt's invocation and attempt directory. A
separate systemd test reproduced that unit lifecycle and verified cleanup by
the updated launcher. The live walkthrough was still pending at inspection.

The handbook subsequently reached `waywr-work` at `54ed7e1`. The tester had
reported a blocked browser walkthrough at `57afa63` without selecting a check.
The passing combined checks on the integrated revision covered only part of
the walkthrough. The operator later reported running the editor steps and
referenced a local CSV in a workflow reply. The coordinator received the
filename and asked for the contents.

On 2026-12-19 the operator confirmed verification and delivery of the editor
handbook into Workboard’s `main`. This completed the follow-up.
