# Waywr handoff

Long evidence no longer prevents coordinator preparation at the old 32 MiB
file limit. Request history is rebuilt from committed events. New attention
events carry the reason and question. Snapshot reads verify individual blocks;
a fresh preparation can repair a damaged block from its source.

The operator confirmed the affected live task recovered and completed. This
closes the recovery trial for `bbdcf4c`. The isolated check also verified
retrieval through the last page of the rebuilt history.

Five tests in the broader context and history groups also fail at the parent
checkpoint. They cover review findings, discussion retrieval, packet fitting,
history labels and provider migration. See the [evidence contract](context-delivery.md)
and [current plan](agents/usability-plan.md).
