# Changelog

User-visible changes. Versioned entries become the release notes for matching tags.

## [Unreleased]

- QA runs available checks and shares their output with the coordinator even when another step is blocked.
- Attach a project text file to a coordinator reply with Ctrl-O in chat or the inbox. Review the copy before sending.

- Reopening after an update cleans up a verified helper left by an older failed worker so the updated service can take over. When an update must wait, the launcher shows the reason.

- Checked local work is available on the configured working branch while QA or a human walkthrough is pending. The TUI shows the branch and commit to test.

- Workers, reviewers and QA testers can report partial work or a specific blocker. Waywr cleans up lingering assignment processes before collecting the result.

- Chat shows your timestamped candidate acceptance or feedback in your own words, followed by the action result. Reopening restores earlier candidate responses from saved records.

- Configure a working branch for checked local deliveries and a separate target for confirmed merges. Review finished work from the working branch.
- Reopening an older request awaiting acceptance offers to place its checked commit on the working branch for review. Waywr recognizes a commit already there and explains when the branch has moved.

- New coordinator questions ring the terminal bell. Shift+← opens an answer in chat or the inbox for multiple requests. Saved workflow questions offer Go ahead, Decline and Custom reply. A proposed change offers Approve.

- The coordinator can continue a stopped implementation worker from its saved files using the same approved profile.

- The coordinator can send a submitted change back to its worker for repair before integration.

- Name profiles in F3 and freely edit role membership before saving. Removing a role’s default selects its next profile. Save highlights any empty role.
- Replace a default profile in F3 and save once. Newly added profiles can take over its roles immediately in the draft.

- When an assignment needs provider sign-in, Waywr pauses the request and opens a choice in F9. Sign in to retry or continue with an approved fallback.

- New projects deliver to `waywr-work` by default. Choose a starting revision at setup and use `/deliverable` to merge, rebase or retire the working branch locally.

- Choose a QA / Tester profile in Roles. F6 shows the tested commit, check results and any prerequisite the tester identified.

- Coordinator calls can wait or switch to an approved fallback after a confirmed provider limit. Oversized inputs can retry with paged evidence. Roles shows when a profile change takes effect.

- Reopening a finished project clears stale recovery warnings after a healthy service check. Background cleanup waits while the project is busy.

- An open Waywr TUI rings the terminal bell when work is delivered.

- The coordinator keeps the text of unresolved review findings when a saved review has no linked commit.

- Moving an idle project keeps unsent drafts in the moved folder. Late client and service writes no longer recreate its former directory.

- Use `/roles` to mix coordinator, worker and reviewer profiles and set **Max workers**. The default is two. The footer shows whether Space adds or removes the selected profile. Simple plan review shows the team and limit, and F6 shows the models used on assignments.

- In Simple view, `/model` switches the coordinator model and thinking level in one review. `/thinking` changes the level alone. The header shows which model is active while a switch waits.

- Simple view shows who is working on the current request, when checks are running, and when you need to act. Both views show agent activity and elapsed time. Open `/status` for token usage and remaining context, or use Advanced to see them inline.

- When a combined check reports a missing tool or build package, Waywr names it on the main screen. After setup, choose **Run checks again** in F9 to continue.

- Local delivery preserves unrelated untracked files. When a local file blocks delivery, the main screen names it and explains what to do. F9 opens the full instructions. Delivery resumes automatically once the checkout is ready.

- Open a renamed project folder directly. Waywr verifies the idle owner, reconnects from the new location and repairs linked worktrees. Coordinators and workers can use prior check output and continue from saved evidence in the new folder.

- Opening a project now waits briefly when background work holds the project lock, then attaches automatically.

- Review a ready plan in Simple view, approve it directly, or ask the coordinator for changes. Choose Advanced with `/mode` for the detailed workflow.

- Coordinators and reviewers can read long request histories, diffs and check output in pages. Repeated attention notices take one entry in model history.

- When a coordinator request ends locally without a usable reply, F9 offers one **Retry coordinator** action. Submitted work and the chat draft are preserved.

- Reopening a project can recover a finished coordinator response whose runner exited before recording its receipt. Waywr verifies the saved response without repeating the model call.

- Finishing a coordinator call now waits for a busy project lock to record its result. The TUI stops the timer for a blocked operation and shows when a coordinator result is unconfirmed.

- Approve a follow-up plan in the same conversation after delivery. Reopening a project also restores approval for follow-ups saved against completed work by earlier builds.
- F9 opens a selectable inbox for the current topic. Read the details or answer a specific coordinator question while keeping your chat draft.

## [0.1.0] - 2026-12-15

- Open a project in the terminal, approve a plan, and follow delegated work through review, checks and local delivery.
- Choose provider, model and thinking level from searchable catalogs. Sign in from the TUI, switch coordinators and refresh model lists without rebuilding.
- Steer a running coordinator, queue follow-ups and read pending requests with F9. Detach and return while work continues.
- Reopen projects across compatible Waywr builds. Busy services retain their work, and idle services switch when reopened.
- Build from source or install the Linux x86_64 bundle over HTTPS with checksum verification. Run `waywr update` to rebuild the original checkout or select a published release.
