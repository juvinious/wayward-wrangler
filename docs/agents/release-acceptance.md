# Significant real-workflow acceptance

The [Workboard brief](../../examples/release-acceptance-brief.md) is the next
ordinary coordination trial after the calculator delivery. It includes a
delegated QA assignment and human browser review.

## QuickCalc live result

On December 15, 2026, the operator confirmed that Waywr took the calculator
request from instructions through a working application. Waywr integrated the
arithmetic and GUI assignments. Its verification needed Qt 6 development files
and Xvfb on the host. The operator identified system dependencies as the only
execution blocker and reported friction finding model selection, approvals and
the pending question.

This satisfies the operator’s small-project coordination trial. The proposed
Workboard run adds full-stack delivery and browser acceptance. The later F9
pending-actions flow has isolated TUI coverage and awaits feedback in ordinary use.

## Slice

- **Outcome:** Waywr delivers a working, nontrivial full-stack application through
  its ordinary user entry point and local completion flow.
- **Present gap:** the remaining proposed coverage is delivery of a substantial
  web application, including browser inspection of the checked candidate.
- **Acceptance:** an actual coordinator proposes, the human approves the presented
  scope/policy, real workers implement, exact reviews/checks run, and Waywr delivers
  to the working branch. The human verifies the delivered app there.
- **Exclusions:** model-response fixtures, agents outside Waywr doing its assigned
  application work, operator project changes, cloud deployment, remote Git writes,
  global installations and an all-provider benchmark/fault-injection campaign.

## Prepare before calls

1. Build a fresh remapped paired candidate from the recorded Waywr source commit;
   do not reuse the old ignored local-bin candidate without checking its identity.
2. Create a separate local test Git repository with a committed specification and
   no application solution. Preserve its source and execution evidence. Record
   candidate manifest hash and project baseline in private local run metadata.
3. Obtain the user's role/model choices and explicit permission to use existing
   provider authentication for this run. Do not read/copy credential bodies or
   another project's context. Any usage limit is the user's, not a new product cap.
4. In normal setup select committed HEAD, `waywr-work` as the working branch and `main` as
   the target for a later confirmed merge. Approve finite check/build recipes `["sh","scripts/check.sh"]` and
   `["sh","scripts/build.sh"]` with the scope; these need not exist at initialization.
   The coordinator/workers must create them. Source validation permits explicit
   bounded recipes without pretending a blank project already has a package manifest.
5. Show the actual proposal/model/context/policy card for human approval. Draft
   preparation does not permit an agent to fabricate this application's human assent.

## Run one ordinary journey

Use the real TUI/service/runner/shared SDK path, not direct calls to a model or a
hand-built operation fixture. Let the coordinator decide the task graph and actual
review/rework sequence; require at least two meaningful worker assignments rather
than a predetermined number of calls. Provider/model IDs remain user choices.
Use two selected models/providers where configured and approved, but do not imply
that one successful selection establishes broad model quality.

During work, detach once and reattach to the same owned service. Preserve a draft
and confirm work continues without duplicate dispatch. Send one clarification
already within scope (for example URL-persisted filters and matching CSV export).
Do not inject crashes or force a manufactured bad review just to add coverage.

After checked local delivery, verify the commit on `waywr-work` and run the
browser walkthrough from that branch. Record real findings and request a
follow-up for any repairs. The operator decides whether to promote the result
with `/deliverable`. Local trial completion does not require a merge into `main`.
Inspect the QA assignment in F6 for the tested commit, criterion and outcome.
If an assignment encounters a real sign-in refusal, exercise F9 and record
whether the same assignment resumes. Otherwise leave live sign-in recovery open.

## Pass and failure recording

Pass requires useful running software, exact reviewed/check receipts and local
delivery, plus responsive drafting/inspection/leave/return throughout. Expected
human approvals and real clarification questions are ordinary interaction. Normal
code review/rework is allowed; direct source implementation by this outside agent,
manual state surgery, fake receipts or forced status changes invalidate the run.

A crash, unrecoverable block, lost input/ownership, duplicate execution, endless
no-progress loop or inability to deliver is a recorded Waywr failure, not a passing
fixture. Keep the first reproduction and exact candidate identity. Convert a
reproducible product defect to a focused regression before fixing it. Continue from
preserved work when valid, but record interventions; do not describe a repaired or
partly simulated run as an uninterrupted pass. Finish a successful normal journey
before proposing a release. No silent reset of source/evidence to improve results.

Record only the necessary run report: Waywr/app commits, selected role models,
request/task/receipt/check/candidate references, human decisions, measured usage
where reported, observed intervention, app acceptance results and explicit limits.
Raw runtime paths/transcripts/credentials stay private and outside Git. No result
is claimed until this actual journey has completed.
