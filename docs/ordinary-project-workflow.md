# Ordinary project workflow

Approved scope: [product workflow plan](archive/product-workflow/approved-plan-b810bf1.md), including `b810bf1`.
Implementation preserves recovery/convergence and existing approved policies.
This contract describes delivered behavior; HANDOFF tracks remaining connected work.

## Setup and baseline

New initialization records project-local setup in `.waywr/workflow.json`; it uses
Git `info/exclude` for Waywr state instead of editing tracked `.gitignore`.
Root, nested directory and linked-worktree attachment resolve one canonical project
identity. Existing project setup and approvals are not replaced by new defaults.

F3 → 7 Project selects the baseline, working branch, local merge target,
completion method, retention and finite argv recipes. Scope approval
shows and freezes those choices. Saving preferences does not authorize execution.
First-time interactive setup asks for the working branch (default `waywr-work`)
and starting revision (default `HEAD`), then suggests a target for a confirmed
merge using the repository’s default branch or local branch names. In an empty folder Waywr initializes
`main` with an empty commit and creates the working branch there. In an existing
repository it creates the working branch at the chosen commit and leaves your
checkout on its current branch. An existing working branch keeps its tip.
Later plans start from that tip. Selecting `main` or `master` displays a warning
because delivery will advance it directly. Existing projects retain their saved
working branch. For local delivery directly to the configured target, `main`,
`master` or the known origin default branch, Waywr requires human acceptance
before advancing it. On a separate working branch such as `waywr-work`, the
service fast-forwards the branch as soon as combined checks pass on the
integration commit. **Ready to test on waywr-work** identifies the revision
you can try in your project checkout. QA runs on its assigned revision.
QA runs the available project checks even when one walkthrough step lacks a
prerequisite. F6 shows which criteria passed and which still need attention.
The coordinator can read the captured QA command output for that commit.
For repeatable gaps, the coordinator is instructed to arrange an in-scope
check and delegate verification. A browser walkthrough needs an executable
browser check or a person with access to the browser. An open walkthrough
can keep the request open for follow-up.
Confirm the merge to the target branch separately with `/deliverable`.

A folder with uncommitted initial files uses a hashed file list. Approval of
the first plan authorizes that import. Changed inputs require a new review.
Waywr excludes credential locations, application state, dependency directories
and symlinks. Checked local delivery advances the working branch after the
combined checks pass. If the checkout has staged edits or a conflicting file,
F9 → **Finish local delivery** shows which file needs attention.

## Corrections before integration

When review finds a defect in a submitted change, the coordinator can return the
submission to its original assignment. The worker starts a new attempt on its
submitted commit, with correction instructions and the same allowed paths. The
first submission and its review remain available. The coordinator reviews the
full replacement diff. If an independent reviewer was assigned, a passing
review of the replacement commit is required before integration.

## Continue from saved worker files

If an implementation worker stops before submitting, the coordinator can
continue its assignment from the files it left behind. The coordinator sees
whether Waywr verified the stopped attempt's local receipt. If settlement is
uncertain, it receives a reference to the saved assignment for inspection.
When the coordinator requests continuation, Waywr checks again that the
local attempt ended, the checkout still matches the saved work, and the same
profile still has permission to edit those paths. The TUI shows **Continuing
from saved work** when the coordinator takes this action. The worker inspects
the files and submits a commit for the usual review and checks.

If the files changed after the worker stopped, or the continued worker stops
again with identical files, Waywr reports the blocker to the coordinator.

### Assignment outcomes

Workers, reviewers and QA testers can report partial work, an inability to
finish, or a specific condition they are waiting for. The coordinator receives
the reason and any saved-work details. A finished review can request changes.
A completed QA run can report a failing check. Both give the coordinator
evidence for a repair.

After a delegated runtime exits, its runner gives remaining children a short
grace period, stops children it can identify as belonging to that attempt, and
confirms they have exited before publishing the result. Running assignments
can take as long as their work requires. A desktop, credential or other
external prerequisite can still require your help.

## Manage a local delivery

Open `/deliverable` after the coordinator and assignments finish. Review the
delivered task and review the preselected target branch or choose another local destination. Local merge, rebase and delete apply to the
working branch tip, which can include several deliveries.

- **Merge into…** lets you edit the merge commit title and body. Confirm to
  merge the work into the destination. If it already contains the work,
  Waywr reports success without adding a commit.
- **Rebase onto…** updates the working branch against the destination. You can
  inspect and test the rebased result before choosing Merge. The delivery
  record retains the commit that originally passed checks.
- **Delete working branch…** removes the local branch once the destination
  contains its tip. The checked delivery remains in history.

Switch any checkout using the working branch to another branch before rebasing
or deleting it. Waywr protects primary branches from these two operations.
Conflicting changes leave both branch tips intact. If either tip moves while
you review an action, reopen the command to review the current branches.

## Repair an existing pull request

Before approving the repair, open **F3 → 7 Project** and set **Finish work via**
to **Update existing PR after confirmation**. Set **Existing PR number**, **GitHub
repository** (for example, `team/app`), **Target branch** (the PR base), and
**Git push remote**. For a fork, select the base repository's remote under
**PR base remote**. Set **Starting commit** to the PR head. `HEAD` works when
your checkout is already at that revision, even with staged or unstaged edits.
These project settings apply to future approvals until you change them.

New requests keep worker and integration branches in `.waywr/repository.git`.
The PR repair runs its combined checks there and reports **Ready to update PR
#…**. Open `/deliverable` and press **Enter** to preview. Waywr verifies the
open PR's identity and head and shows its branch, push remote and base.
**D** opens the diff. **Enter update existing PR** publishes the checked files
to that PR's branch. If its head moved, Waywr stops for a fresh review.
Your checkout, index and local branches stay available throughout.

Git displays remote-tracking names as `remote/branch`. For example,
`upstream/fix/privacy-and-release-checks` is the last observed tip of
`fix/privacy-and-release-checks` on the remote named `upstream`. In
`/deliverable`, check the observed PR head and CI status to see what reached
GitHub.

After publication, `/deliverable` shows the PR's draft status, CI results,
and the local topic's commit counts relative to the observed GitHub head.
When the local topic is only behind, **F** previews a fast-forward. **Enter**
confirms it. If the checkout has tracked edits or conflicting local files,
Waywr reports the blocker and preserves them. For an open draft, **M** then
**Enter** marks the PR ready for review on GitHub. **Esc** cancels either
confirmation. **R** refreshes the observations.

## Prepare a draft pull request

After a checked local delivery, open `/deliverable` and choose **Pull request…**.
In **F3 → 7 Project**, keep **Finish work via** set to **Local integration**.
Set **After local delivery** to **Prepare draft pull request** to preselect
this action. **Target branch** sets the PR base. **Git push remote** receives
the topic branch. Set **PR base remote** when the destination is a different
repository, such as an upstream project and your fork. **GitHub repository**,
if set, must match the base remote. Publishing uses your Git credentials and
a signed-in GitHub CLI with access to both repositories.

1. Review the suggested topic branch, title and body. Use **N**, **T**, or
   **B** to edit. Press **Enter** to fetch the base and preview the change.
   Waywr builds a squash commit from the selected delivery. The preview
   lists earlier unpublished commits separately. Press **I** to include
   them, then preview again.
2. Check the file summary or press **D** to read the diff. **L** prepares
   just the local topic branch. **Enter publish draft** pushes the reviewed
   commit and opens a draft PR. If Waywr finds a matching open PR whose commit
   is available locally, it shows that PR. After an interrupted publication,
   reopen the card and resume to check what reached GitHub.
3. The project service refreshes checks about every 45 seconds. Open
   `/deliverable` to see the PR number, URL and checks, or press **R** to
   refresh. A transition to passing or failing checks rings the attached TUI.
   On failure, press **Enter** to draft a coordinator request with the PR
   head, failed checks, links and any available failing GitHub Actions steps.
   Edit and send the request when ready.
4. When the checked repair directly follows the failed delivery, open
   `/deliverable` for the repair. Review the preview marked **Updates PR**
   and confirm to push to that PR's branch. Review and merge upstream on GitHub.

A repair can also start on the head of a PR opened outside Waywr. If the PR
baseline or the checked repair has exactly the same tracked files and modes as
the approved working tip under a different commit, Waywr can link the two
related histories on its integration branch. It reruns the saved checks on
the new commit before advancing the working branch. When the histories
diverge and the files differ from both revisions, the preview identifies the
branch and commits so you can choose the baseline. If the working branch
advanced from the approved tip during the request, the coordinator can use
`refresh_target` to integrate the new tip and check again.
The PR preview recognizes an open PR at the exact repair baseline across the
configured repositories. Confirm **Updates PR** to push the checked changes.
Publication can use that remote branch while your local PR checkout has edits.

## Project knowledge and recipes

The incremental project index records every eligible tracked ordinary blob's identity,
module path and instruction/convention classification at an exact commit. Commit
changes refresh changed/removed paths; mutable file hashes are separate observations.
Applicable root/nested AGENTS/CLAUDE instructions enter assignment/review context.
The complete index is paged through the existing immutable evidence mechanism;
initial summaries disclose selection, omissions and exact retrieval handles.
Credential paths, symlinks and submodules are excluded from automatic ingestion.

Project manifests suggest scoped Cargo/package-manager/Go argv recipes, labelled
unexecuted. Exact approved check/security/build/inspect recipes can run through supervised
finite check execution; preview recipes remain instructions and do not start services.
Existing tracked-script checks remain compatible. No model call occurs at discovery
or initialization. General project guidance never substitutes for exact receipts.

### When a submission contains a local path

Waywr scans incoming Git file contents for paths under the project directory
and the operator's home directory. This includes intermediate commits and raw
bytes in tracked binaries. A matching worker submission stays in its checkout.
The coordinator receives a finding with the Git blob ID and can assign a clean
replacement from the safe base. The same check runs before the working branch
advances. A later deletion alone leaves the original blob in incoming history.

The same scan flags private-key headers and recognized GitHub token formats.
Findings identify the category and Git blob ID. Matching text stays out of the
diagnostic.

### Running project security checks

In **F3 → Project → Project commands**, add a security check to the command
list, for example `{"kind":"security","argv":["sh","scripts/check-security.sh"]}`.
Save the project settings before approving the next request. Project setup
recognizes tracked `scripts/check-security.sh` and `scripts/check-privacy.sh`.
Use these checks for application-specific risks, dependencies, release archives,
and project-specific identifiers.

Waywr adds each approved security command to the combined checks on the
integration commit, even when the coordinator selects only ordinary tests.
A failing command blocks a passing check result. The receipt records the command
and exit status. Scanner output can contain sensitive values, so Waywr
suppresses it. Run the same command locally on the reported commit for details.

#### Checking private identifiers and release tarballs

Before approving a request, you can create `.waywr/privacy.json` in the
primary project folder. Waywr keeps this file local. For example, the
following policy checks incoming Git blobs for a case-sensitive literal and
also checks the package built from the integration commit.

```json
{
  "identifiers": [{"value": "example-private-label"}],
  "artifacts": ["dist/app.tar.gz"]
}
```

Either list can be omitted. Each artifact path is relative to the integration
checkout. Register the tracked packaging script as a **security** command if it
must run on every combined check, and have it write to a Git-ignored output
directory. For example, a command with `["sh","scripts/package.sh"]` should
produce `dist/app.tar.gz` for the configuration above.

Waywr checks incoming blobs across intermediate commits. After the combined
commands, it checks the archive bytes and the gzip-decoded tar data, including
member names and contents. A missing, unchanged, unreadable or symlinked output
blocks the result. Each passing artifact gets a SHA-256 in the check receipt.
Diagnostics identify the rule or artifact by its position in the local file.
Waywr also withholds a check command’s output when it contains a configured
literal. The approval records the policy digest. Changing the file requires a
fresh approval or restoring the approved copy.

For an intentional match, add an exception to that identifier:

- `allow_blobs` is an array of full lowercase Git blob IDs. Use
  `git rev-parse <commit>:<file>` to identify the exact content.
- `allow_artifacts` maps a declared archive path to its full lowercase SHA-256.
  Use `sha256sum dist/app.tar.gz` on the exact package you inspected.

Other rules still apply, including the built-in path and credential checks.
The archive check supports up to 16 local `.tar.gz` or `.tgz` files and
requires `gzip` and `tar` on the runner. Each archive is limited to 64 MiB compressed
and 256 MiB decoded. Use a project security command for nested compressed
payloads, other package formats or verification of a hosted download.

### When a check needs a system dependency

If a check reports a missing executable or build package, the main screen shows
the dependency name and the command that needed it. Make the tool or development
files available on the machine running Waywr. Press **F9**, select **Run checks
again**, and press **Enter**. Waywr runs the saved check commands on the same
integration commit. When they pass, the coordinator continues from that result.
To discuss another way to verify the work, use `/reply` on the request.

### Deferring a worker follow-up

Use `/defer` to open two lists. Left and Right switch between them.

- **Worker notes** shows limitations reported by workers when checks have passed
  and the coordinator has an open question. These notes never require individual
  decisions. The coordinator compares them with the approved requirements and
  later evidence, arranges any missing in-scope work, and summarizes limitations
  at delivery. Press Enter only to save a note you want to revisit. Answer the
  coordinator separately if it still needs a decision.
- **Deferred** shows saved items from across the project, including completed
  requests. Select an item and press Enter to draft a new request. You can edit
  it, send it for planning, or leave it as a draft. The original deferral stays
  in the request history.

Type to filter by request, task, category, or item text. Use Up and Down to read
the matches. Ctrl-G lets you choose Cleanup, Verification, Publication,
Enhancement, or Uncategorized. During closeout the category is recorded when
you defer the item. In Deferred you can change the category of a saved item,
including an older deferral listed under Uncategorized. All categories have the
same effect on closeout. Plan requirements, review findings, and approval gates
have their own controls.

## Candidate and resource lifecycle

New requests use their one readable governing `/integration` branch. Legacy aliases
remain compatible. Coordinator `candidate`/`complete` decisions supply typed,
project-specific environment, prerequisites, build/run/inspection, expected result
and shutdown instructions. Suggestions remain distinct from actual check receipts.
A saved candidate binds scope/generation, commit, reviews, checks and obligations.
Its conversation card is marked presented only after it is visible. Inspect retains
full details; conversation shows a concise selection.

If an older request is still waiting for review after an update, open Waywr in
the project as usual. It checks the saved commit against the working branch.
If the commit is already there, review it in your normal checkout. If the
branch is still at the approved starting point, **Review on working branch**
offers to place the checked commit there. Press Enter to proceed or Esc to
decide later. F9 reopens the request. Any required human review stays pending,
and promotion to the configured target is a separate decision. If the working
branch moved or is missing, the inbox explains how to review the saved candidate.

After required validation is selected, the service persists a handoff, verifies a
clean exact governing checkout and detaches it, freeing the branch for ordinary
`git switch`. Say `check out candidate` to switch a clean registered primary
checkout through the TUI. Dirty or competing ownership refuses without overwrite.
The service holds governing writes during validation; independent workers continue.
`accept candidate` or `looks good` accepts only the exact presented candidate bound
to that input. Chat shows your timestamped message and then the result. Both
appear again when you reopen the project. `candidate feedback: …` returns scoped feedback to coordination.
Clear source-bound feedback in normal chat can also be classified by the live
coordinator through existing steering output; it becomes exact candidate feedback,
not a new approval or an unbound generation change.
`include committed changes` explicitly imports committed human edits as a submitted
unit needing review and fresh combined checks. `end validation` releases ownership;
required acceptance remains outstanding without repeated inference. A scope change
while a checkout is held asks for release/feedback first; it never strands an old
handoff by silently changing its generation. Ending a handoff leaves the user's checkout
detached at the actual input; it never restores an earlier branch silently.
Quoted/imported text and stale drafts cannot accept a different candidate.

Default `retire-clean-owned` retention removes eligible service-created temporary
worktrees/branches after disposition, positive settlement and cleared dependencies,
obligations and recovery. Cleanup saves exact intent and archival non-branch Git refs
before removal, then reconciles that same intent after restart. Unknown, changed, preexisting or user-owned content remains with a recorded reason.
F3 → Project can declare `generated_outputs` as exact relative output roots such as
`["target", "package/__pycache__"]`; these are included visibly in scope/policy
approval, default empty, and never amend an existing approval. No globs, state or
dependency directories are accepted. Worker/check execution saves immutable before
and terminal inventories. Retirement can unlink only newly produced ignored regular
files under those roots, at the recorded commit and unchanged hashes. Ignore rules
alone grant nothing; symlinks, nested repositories, nonignored or uninventoried files
remain. Hash manifests stay with execution evidence. Later checks carry forward output
ownership only when prior hashes still match at their start and the producing commit
is an ancestor of the new input; rebuilds then inventory their resulting bytes.
A user-modified preexisting output never regains ownership merely by being ignored. A new output declaration does
not retroactively classify old build products. There is no
force removal or broad prune. After confirmed delivery, the governing resource is
also retired when clean and unowned by the user; `refs/waywr/archive/REQUEST/governing`
keeps the combined commit reachable. Receipts/history and exact evidence remain.

`checked-local` uses expected-target/ref checks and clean target ownership. A newly
advanced target supersedes an unstarted promotion intent and can be integrated with coordinator `refresh_target`, then reviewed
and checked again. Non-fast-forward target changes need a substantive baseline decision. `github-pr` freezes owner/repository, remote, base and merge method
at scope approval. The service pushes the exact checked governing SHA, reconciles a
request-marked PR, waits for normal checks/reviews and merges without admin/force
bypass. Lost create/push responses with no matching identity remain explicit blockers;
no duplicate publication is guessed. Confirmed remote delivery does not silently reset
or advance the local target. Remote branch deletion is deferred to repository policy;
local owned resources follow the retention rules above.

Source owners: `candidate.rs`, `project_resources.rs`, `project_publication.rs` and
existing development/coordination/context/history/host machinery. Automated Git and
transport fixtures cover changed mechanisms; ordinary native end-to-end use and
GitHub publication are not established by those fixtures. Waywr remains experimental.
