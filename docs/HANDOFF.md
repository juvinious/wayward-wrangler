# Waywr handoff

F3 Profiles supports adding a profile and removing the old default in one draft.
The sole remaining profile takes over its defaults, or the user picks among
several. Focused TUI and service tests cover one-save persistence and undo.
[Profile controls](provider-selection.md#runtime-and-model-selection)

New projects default to `waywr-work` and offer local branch actions through `/deliverable`. Disposable Git tests exercise divergence, conflict, merge messages and branch retirement. See [local deliveries](ordinary-project-workflow.md#manage-a-local-delivery).

Missing assignment credentials now pause new dispatch for that request. F9
offers sign-in, retry and an approved alternate when available. A two-assignment
regression exercises reopen, retry and fallback with simulated settled receipts.
See [assignment sign-in](provider-selection.md#when-an-assignment-needs-sign-in).

QA / Tester is a distinct role. F6 shows the tested commit, criterion and
result. The operator previously verified ordinary delivery, reattach, both
view modes and the delivery bell. Next ordinary checks are a live delegated
QA assignment and the F9 sign-in flow. [QA routing](agents/task-profile-routing.md#delegated-verification)
and the [larger application trial](roadmap.md#coordination-through-a-substantial-application)
describe the remaining coordination work.
