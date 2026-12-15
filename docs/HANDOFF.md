# Waywr handoff

The runner now waits for the project and operation locks to publish a finished
call’s receipt. The TUI stops timing an operation blocked on that exact result
and keeps timing independent work. The task footer explains an unconfirmed
coordinator result and points to the retained diagnostics.

An isolated host runner with a localhost provider reproduced losing the receipt
after writing its result during lock contention. With the fix it publishes a
validated receipt after the lock releases. The TUI regression covers the blocked
operation, an independent worker and an unrelated recovery record.

The previously exited operator attempt has a settled decoder result but no final
receipt. Its state was inspected read-only. A safe recovery path for an already
stranded result remains open. Next, establish which original evidence can bind
that result to its attempt and cancellation history before allowing adoption.

[Current plan](agents/usability-plan.md) · [Controls](tui-controls.md) ·
[Task-based QA](agents/task-profile-routing.md)
