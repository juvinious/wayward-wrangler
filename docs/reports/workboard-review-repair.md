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
