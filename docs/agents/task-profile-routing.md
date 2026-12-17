# Assigning profiles by work type

[Team profiles](../provider-selection.md#team-profiles-and-max-workers) describes
the operator controls. A project can start with one profile for all four roles.
The coordinator can select any eligible profile for an assignment within the
approved request policy. Existing requests need an explicit grant to add QA.

## Delegated verification

The coordinator assigns a named behavior to QA against the integration head or
one submitted implementation task. A tester gets the exact commit, assignment,
candidate paths and approved policy. Its structured response proposes commands
or identifies a prerequisite. The service retains the assignment slot, runs the
commands on that revision in a separate worktree, and records per-criterion
observations. The coordinator receives those results in its next context. F6
shows the result and how to reproduce a failed check.

Use implementation assignments for fixes and new test code. Repeat QA on the
repaired revision. A request that pins a QA profile requires a pass from that
profile on the final head. Ordinary combined checks still govern delivery.

The `delegated_qa` regression uses an isolated calculator, saved coordinator and tester responses
and real Python execution. It checks failure before repair, success after repair,
and the revision required by a request pin. Independent review and QA can use
the same model or different profiles. Project-defined specialties remain a
possible extension if ordinary work demonstrates a need.
