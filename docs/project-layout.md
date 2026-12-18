# Canonical project layout and migration

New projects use `.waywr/project.toml`, `.waywr/coordinator.json`,
`.waywr/state/`, `.waywr/worktrees/` and
`.waywr/history/<UTC-timestamp>-<hash12>.log` with an adjacent compact summary.
For example: `20261016T143000Z-a1b2c3d4e5f6.log` (33 characters). The hash derives
from the initial prompt hash plus stable request identity, so repeated prompts
remain separate requests. A reserved/existing filename or sidecar extends the hash
instead of overwriting or mixing histories. Full request text, readable name, prompt
SHA-256 and request ID remain inside the history. Saved legacy paths are unchanged.
Explicit external state selections retain their selected history root.
Init creates no request, task sequence, mock profile or execution approval.

## Moving a project folder

Close the project view when work is idle, move the entire directory including
`.git` and `.waywr`, and run `waywr` in the new folder. For a same-filesystem
rename with project-local state, startup checks the registered identity and
consults the running service. It restarts the verified idle owner at the new
path. If the service was stopped, a directory identity saved on an earlier open
lets Waywr recognize the move.

If a view is still open during a rename, its draft and pending messages stay with
the moved session. Reopen Waywr in the new folder to reconnect.

During startup the coordinator service repairs its linked Git worktrees and
resolves its worktree, history and evidence references from the current project
root. New check output and evidence continuations use project-relative paths.
When a project has already moved with an older build, the service uses its saved
location history to find earlier evidence in the current folder and verifies
its original hash. Dirty files, approvals and execution receipts survive the move. A separate copy,
external state directory, or unresolved execution requires separate attention.
A project last opened by an older build can be recognized through its running
service. For a planned offline move, open it with the current build once first.

## Session compatibility

A canonical project's legacy `.waywr/release.json` is retained metadata. Normal
opening checks project identity, supported storage/semantic contracts and current
bundle integrity; it does not require or execute the recorded old build. A
compatible stopped project can reopen after that installation is removed. No
historical approval, packet or receipt is relabelled. Idle-service handover verifies exact process/socket ownership and positive
quiescence. Compatible busy owners remain attachable through the current UI;
execution keeps its original service/attempt identities until idle replacement.
During release handover the launcher can stop a leftover helper when the failed
assignment receipt and the transient systemd invocation identify the same exited
runner and attempt directory. It verifies the group has stopped before replacing
the service. The original failure and the pending user question remain recorded.

Normal startup renews obsolete provider settings/bindings, unsupported session
formats or a stranded host attempt carrying unresolved uncertain.json. It stops
the exact project service and its project-scoped operation cgroups, then moves
the old state/history and target/endpoint/release configuration out of live use
into private `.waywr/retired-sessions/<id>/`. A fresh state directory uses the
same project identity/location, current storage contract, valid shared model
preferences and workflow settings detected from the current source checkout.
Retired native preferences are replaced from the shared catalog. Old calls,
queues, context, budgets, approvals and model bindings are not imported. Source,
Git commits and dirty worktrees are untouched. Old execution outcomes stay
unknown; retirement is abandonment, not proof of nonexecution or a retry grant.

`.waywr/session-renewal.json` journals preparation, stopped processes, retirement
and completion. Startup resumes its own interrupted renewal. The startup lock is
outside the replaceable state; a renewed session is retained on later reopen.
Retired archives are diagnostic material only, never another launch target.
Explicit maintenance/layout migrations retain their separate constraints below.


For a legacy project, use a current installed release:

```bash
waywr --project PROJECT session migrate
```

Migration validates the target paired release's `waywr-v1` layout capability and
project identity. It refuses a live TUI or pending client delivery. The project
service receives the normal durable stop command, drains to paused, and stops.
Startup/supervision fences and exact host receipt/quiescence checks precede moving
anything. Uncertain execution is not replayed. No model calls or development job
are required for migration.

A persistent `.waywr-migration.json` journal makes interrupted relocation resumable.
A pre-existing `.waywr` is never overwritten or silently combined with legacy state.
Conflicts stay intact for explicit reconciliation. Re-running the migration repairs
its own recorded partial steps; it does not treat an unrelated directory as its own.

The legacy root moves to `.waywr`; Git's supported `worktree repair` updates linked
worktree references, including dirty retained trees. Only mutable worktree/history
location records and the exact project registry entry are relocated. Approval
payloads/hashes, task identities, code commits, packets, receipts and historical log
frames retain their bytes. The compatible release is bound through the existing
release-maintenance path. Migration leaves execution paused; ordinary startup
reconnects the new project service. `/resume` or `waywr resume` is an explicit user action.

Two validated compatibility symlinks preserve immutable old absolute references:
`.wayward-wrangler → .waywr` and `.waywr/state/history → ../history`. They point to
one physical canonical state/log tree, not copied writable state. New runtime writes
and Inspect paths use `.waywr`. Do not remove these aliases while evidence still
references them. Arbitrary links remain refused by maintenance checks.

Git local excludes retain existing contents and ignore canonical state, migration
metadata and the legacy alias without editing tracked application source. New init
updates project ignore rules. Runtime registration changes only this project key;
shared provider configuration, credentials and unrelated services are untouched.

Custom external `--state-dir` relocation is currently refused by `session migrate`;
those files remain in place. Cross-filesystem root relocation and active-view
migration are not supported. A migration error leaves its journal and evidence for
inspection/retry, never restores an old snapshot over accepted work.
