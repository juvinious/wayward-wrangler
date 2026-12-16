# Waywr handoff

The launcher now waits for transient contention while attaching to a running
project. An isolated service reproduced the reported startup error. The updated
launcher obtained one UI claim after the lock cleared, reused it on reconnect,
and refused a conflicting terminal. The live project was inspected read-only.

Simple plan review (`e47ebda`) is available in the workflow preview. The next
ordinary check is opening the project and reviewing a plan there. The operator
previously confirmed live workflow recovery and completion with `bbdcf4c`.

Next slice: show the missing prerequisite in the main view, offer a check
after the user supplies it, and resume when that check succeeds.

Five tests in the broader context and history groups predate the plan review
work. They cover review findings, discussion retrieval, packet fitting,
history labels and provider migration. See the [evidence contract](context-delivery.md)
and [current plan](agents/usability-plan.md).
