# Live assignment coordination, 2026-12-22

Both projects delivered to their local `waywr-work` branch after one plan approval each.
The CSV project demonstrated a working QA-to-coordinator handoff and also exposed
two sources of unnecessary coordination work.

## Setup

Waywr `e930716` ran against two temporary Git projects starting at the same
Python time-ledger commit. Each had its own service, request history and two-slot
limit. Both used the Codex `gpt-6.2-sol` coordinator, reviewer and tester,
with Opus `claude-opus-5-5` as the default implementation profile and Codex
also allowed for implementation. Both profiles used medium thinking.
The requests specified behavior, local delivery and checks. The coordinator
chose how to divide the work. The only operator inputs were each brief and its
plan approval.

## Deliveries

| Case | Actual division of work | Independently observed on the delivered commit |
| --- | --- | --- |
| Singular minute label, `ccdff13` | One Opus worker implemented the fix and tests. The coordinator reviewed and integrated it, ran the project check and completed delivery. No team messages. | All three project tests passed. A separate assertion verified the exact labels for 0, 1 and 2. |
| CSV importer, daily report and CLI, `49e1416` | One Opus worker initially owned the feature. Review and QA ran concurrently on its repaired submission. QA sent one message to the coordinator requesting a runnable CLI harness. The coordinator read the exchange and assigned another Opus worker to build it. Harness implementation overlapped a portability repair by the first worker. | All 31 project tests passed. Separate subprocess checks verified sorting, repeated rows, CSV quoting, and row-number errors with empty stdout for an invalid date, negative minutes and fractional minutes. |

The reviewer and tester received the same implementation commit and a compact
submission summary. The reviewer identified a portability issue. A fresh
review cleared the replacement commit. No direct reviewer-to-tester messages
were observed. Both implementation assignments finished without operator repair.

## QA evidence

The first QA plan wrapped the check script in `env`. The executor rejected that
command before launch. On the combined commit, QA selected the correct tracked
harness and revision, but its criterion was 581 UTF-8 bytes. The service limit
was 512 bytes. The QA tool schema did not state this limit, and the rejection
did not identify the field. Neither QA assignment produced a passing receipt.

The service subsequently ran `sh scripts/check.sh` and
`python3 scripts/verify_ledger_cli.py` on the delivered commit. Both exited
zero, including all four synthetic CLI smoke cases. The coordinator accurately
attributed this result to the combined checks. The documented Python 3.7
minimum was reviewed but only Python 3.14.4 was exercised.

## Context and usage

Counts come from the live SDK usage events. Each attempt contributes its final
cumulative counters once. Peak context is the largest reported context for
one response. Input, cache reads and cache writes are separate SDK counters.
The cost column is the SDK estimate in USD.

| Case and role | Model attempts | Input | Cache read | Cache write | Output | Peak context | Est. USD |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Simple, all roles including planning | 6 | 39,050 | 20,689 | 9,741 | 2,536 | 10,973 | 0.16 |
| CSV, initial plan | 1 | 4,091 | 0 | 0 | 684 | 4,775 | 0.02 |
| CSV, development coordinator | 23 | 655,868 | 2,304 | 0 | 14,938 | 43,148 | 1.46 |
| CSV, implementation | 4 | 76 | 515,255 | 75,946 | 30,748 | 30,298 | 1.10 |
| CSV, review | 5 | 108,880 | 0 | 0 | 3,316 | 31,903 | 0.25 |
| CSV, QA | 2 | 13,809 | 0 | 0 | 886 | 4,215 | 0.04 |
| CSV, total | 35 | 782,724 | 517,559 | 75,946 | 50,572 | 43,148 | 2.86 |

Four CSV coordinator decisions returned `wait`, consuming 104,103 input tokens.
Two reached the service after the last outstanding producer had finished. Both
were rejected and replanned automatically. A separate retry came from linking
a review of a repaired commit to a finding on its predecessor. The coordinator
recovered by requesting a fresh review and retiring the unlaunched assignment.

The two different workloads show actual assignment choices and context use.
Estimating token savings would require running the same workload under an
alternative dispatch policy. The first follow-ups suggested by these runs are
to expose actionable QA validation errors and avoid full coordinator calls
when the service already knows the only available action is to wait.
