# Proposal for assigning profiles by work type

The project can start with one model profile for the whole team. A profile
stores a provider, model and thinking settings. Each delegated task names the
work to do and the result the coordinator needs. The same profile can serve
several work types, and a project can give one work type several eligible profiles.

Today Waywr has coordinator, implementation and review profile routes. The
coordinator can select an eligible profile per assignment, subject to request
pins and task overrides. It can also request service-run checks. QA currently
lacks a distinct assignment with a test result tied to the candidate under test.

## Proposed starting roles

| Work type | What the coordinator asks for | What comes back |
| --- | --- | --- |
| Coordinate | Plan the request, select assignments, reconcile results and decide whether the acceptance criteria are met | A plan, assignments, and an outcome with supporting evidence |
| Implement | Change a scoped part of the project, including its relevant tests | A candidate commit and a summary of what changed |
| Test (QA) | Exercise named behaviors on a specific candidate, including edge cases | The tested revision, observed results for each criterion, and reproduction steps for failures |
| Review | Independently inspect a submitted change against the requirements | Findings tied to the revision and a recommendation to accept or revise |

Give the coordinator project-defined specialties such as accessibility,
documentation, database migrations or performance. For example, writing a keyboard
navigation guide is implementation with a documentation specialty. Exercising the
navigation is QA with an accessibility specialty. A specialty can steer selection
without introducing a new execution protocol.

## What qualifies an assignment

- **Outcome and evidence.** Specify the behavior to deliver or verify, the
  affected component and what will demonstrate completion.
- **Required capabilities.** For example, a browser interaction needs an available
  browser tool and a reproducible page. Match requirements against the execution
  environment as well as the profile. A model label alone cannot establish access.
- **Preferences.** Favor a project-designated specialty or a faster or more
  thorough profile when several approved profiles qualify. Respect explicit pins,
  budget and fallback settings. Unknown costs or capabilities stay unknown.
- **Independence.** A task can require verification by a separate assignment.
  The checker receives the exact candidate and acceptance criteria in a fresh
  context. The same model can fill both assignments unless the project calls
  for a different profile.

## Interaction and execution

Start with “Use my default profile for all work.” A project can override any
row under Roles and optionally name alternatives. The coordinator chooses from
eligible approved profiles when delegating. Show the work type, purpose and
selected profile on the task. Keep the selection reason in Details. Routine
assignments within an approved plan proceed automatically. If a required
capability is missing, show one actionable choice for the affected assignment
and continue independent work where possible.

For QA, the tester selects or proposes checks appropriate to the criterion.
The existing check executor records the command, revision and result for supported
checks. A tester can also report what still needs a person or an unavailable tool.
Fixes and new persistent test code go through implementation. The coordinator
can accept a QA result, delegate a fix or request independent review. A project
does not need a separate model call for every role on every change.

## First acceptance example

In a calculator project, assign “implement division” to the default worker and
“verify division by zero” to the project's QA profile. The task list names both
assignments and their actual profiles. A failing check on the submitted revision
returns to the coordinator with evidence. After a fix, the passing check names
the new revision. The coordinator can accept the result through the ordinary
workflow. The operator approves the plan once and can follow the work from chat.

First deliver QA selection, dispatch and results through that path. Keep existing
profile resolution, exact-revision review, service-run checks and execution grants.
General specialty matching and additional assignment types can follow observed
project needs. A new role label in Settings alone does not deliver this slice.
