# Changelog

User-visible changes. Versioned entries become the release notes for matching tags.

## [Unreleased]

- Check private project identifiers in incoming Git history and locally built release tarballs. Exceptions apply to exact content.

- Recover local delivery when the approved working branch already contains the checked files under a different commit. Explain which revisions diverged when a baseline decision is needed.

- Reviewers queued behind QA can inspect failed checks and missing prerequisites on the submission they are reviewing.

- QA can correct an oversized criterion or unapproved `env` wrapper in the same assignment.
- The coordinator can delegate and wait for results in one turn. A result that arrives during a wait wakes coordination without a rejection.

- The coordinator sees whether a stopped worker’s local receipt was verified before choosing how to recover partial work.

- Workers, reviewers and QA can exchange addressed messages. Named dependencies share submitted summaries, open review findings and QA check results for the relevant commits.

- Show draft status and local branch differences after PR publication. Confirm a fast-forward or mark the PR ready from `/deliverable`.

- Keep new worker branches private and send a checked repair directly to a selected pull request from `/deliverable`.

- Worker-reported limitations no longer block delivery or require individual deferrals. Active requests reassess old closeout questions.

- Recheck PR repairs automatically when the working branch and PR started with identical files under different commits. The delivery preview can update the existing PR even when it was opened outside Waywr.

- Preview a checked delivery in `/deliverable`, prepare a local topic branch or publish a draft GitHub PR, and send failed CI checks to the coordinator for a repair on the same PR.

- Use `/defer` to set aside worker follow-ups at closeout, categorize them, and draft a new request from a saved item after delivery.

- Worker submissions and local deliveries flag embedded project and home-directory paths, including in intermediate commits and tracked binaries.

- Incoming submissions flag private-key headers and GitHub token formats. Approved project security commands run with the combined checks.
- Drag over chat or read-only panel text to copy it to the clipboard on release.

## [0.2.0] - 2026-12-19

- Review, revise, and approve plans in Simple view. Use Advanced or `/status` for detailed activity and usage.
- New projects deliver checked work to `waywr-work`. Review it there and use `/deliverable` to merge into the configured target branch.
- Assign named profiles to coordinator, worker, reviewer, and QA roles. Set a project worker limit and resolve sign-in requests from the inbox.
- Coordinator questions and deliveries ring the terminal bell. Answer with Shift+← or F9, attach a project text file with Ctrl-O, and see your responses in chat history.
- QA runs available checks, records outstanding prerequisites, and shares check output with the coordinator.
- Coordinators can return submissions for repair, resume a worker’s saved changes, and read long histories and check output in pages.
- Reopen moved projects with their drafts and worktrees. Idle service upgrades can clean up verified leftover worker processes.

## [0.1.0] - 2026-12-15

- Open a project in the terminal, approve a plan, and follow delegated work through review, checks and local delivery.
- Choose provider, model and thinking level from searchable catalogs. Sign in from the TUI, switch coordinators and refresh model lists without rebuilding.
- Steer a running coordinator, queue follow-ups and read pending requests with F9. Detach and return while work continues.
- Reopen projects across compatible Waywr builds. Busy services retain their work, and idle services switch when reopened.
- Build from source or install the Linux x86_64 bundle over HTTPS with checksum verification. Run `waywr update` to rebuild the original checkout or select a published release.
