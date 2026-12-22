# Project providers and models

State9 / conversation config6 / IPC1.10 now uses schema3 project preferences with
one shared model runtime. Normal startup replaces retired schema1/2 native
settings/bindings with a fresh shared-runtime session. Valid shared model choices
are retained; old native choices, calls and approvals are not translated. Source
and worktrees remain. The [renewal contract](project-layout.md) owns retirement.
The [old native contract](archive/provider-selection/2026-11-09-retired-native-provider-contract.md)
is evidence only. The [product direction](execution-adapter-decision.md) owns the
breadth requirement; no native compatibility route is maintained for this rewrite.

An explicitly connected IPC inspection client can still display retired settings;
they cannot execute. This is not the normal startup path. In Simple view, `/model` lets you choose the coordinator model and confirm the switch.
In F3, S saves a profile and A activates it for the coordinator. Existing request policies may require a
separate amendment in section6 Policy before that request can use a new model;
they do not veto a new discussion's model choice. Old preference revisions and bindings stay
as evidence; no prior approval grants a newly selected destination authority.

## Runtime and model selection

`/model` searches all providers. Choose a model and, when offered, its thinking
level. Confirm **Use model and share project context** to apply the choice after
the current coordinator turn. The header shows the active model and any pending
switch. Worker and reviewer assignments keep their own profiles. Use `/thinking`
to change just the active model’s thinking level. Esc goes back one step.
Advanced view opens the F3 profile draft. `/status` shows the connection, queue
and reported usage. [Live steering](live-input.md) uses
the active attempt's frozen selection; it never redirects an existing call to
a newly saved model or expands its grants.

The Rust TUI, project service, scheduler and runner remain Waywr-owned. A bundled
Node process uses locked `@earendil-works/pi-ai` and `pi-agent-core` libraries
for provider APIs/catalogs/authentication and the tool loop. Pi's terminal app/CLI
is neither installed nor invoked. Node >=22.19 and Linux util-linux `flock` are
runtime prerequisites; Rust/Python/npm are not needed by a built bundle.

Waywr starts with its bundled catalog and any compatible metadata cached by a
previous refresh. Press **Ctrl-R** while browsing a provider’s models, **R** in
Profiles, or run `waywr models refresh PROVIDER`. Waywr retrieves that built-in
provider’s public chat catalog from pi.dev and caches it under the user’s XDG
cache directory. The TUI stays responsive during the fetch. Startup works
offline, and a failed fetch keeps the previous catalog usable. Running attempts
keep their frozen metadata. For custom providers the refresh reloads local
configuration. Provider accounts can expose a different set of models. Provider
and model IDs are opaque strings to core routing. Manual IDs on a registered
provider use its protocol implementation; custom providers/models can be added
through configuration without rebuilding Rust. A new protocol can require a
runtime update. Catalog entries and tool capability do not establish model quality.

F3, section1 Profiles:

- F or `/` opens all models; V opens providers; C opens the current provider's
  models. Type/paste to filter, arrows or Tab/Shift-Tab select, page keys move a
  page, Home/End selects first/last, Enter chooses and Esc returns one level. The
  complete catalog is navigable; providers without catalog models remain visible.
- Up/Down or Tab/Shift-Tab chooses provider, model, options JSON, Node binary,
  transport JSON or optional soft context-byte target. Enter opens a picker or
  editor. E edits any exact ID/value, including models absent from the catalog.
  Enter accepts a text edit; Tab/Shift-Tab accepts and moves focus; Esc cancels
  the edit. Options are SDK options, not an invented universal effort scale.
- The Thinking field opens the selected model's SDK-advertised levels. These
  include only the levels that model reports; Rust does not enumerate them.
  The choice is saved as `options.reasoning`. Selecting another model keeps a
  compatible explicit level or selects that model's advertised default. Other
  model-specific options reset when changing models. F3 labels the draft and
  active model/level separately. The main view puts the saved coordinator choice
  first; any different active binding is separately labelled with its status.
  S saves preferences without silently changing the active binding.
- S saves a profile revision. L reloads saved preferences. Catalog refresh uses public metadata and requires no provider sign-in.
- A uses the selected saved profile for the coordinator and grants it the
  selected project context. The switch applies after the current turn. Section 4
  shows the active and selected models. Enter switches, I changes the timing,
  and C cancels a pending switch. Existing requests keep their approved policies.
- When a retired binding needs setup, the main action says Use saved model.
  Pressing Send with a draft opens the saved coordinator selection's activation
  review directly. Keep current or Esc returns to the composer; explicit activation
  also returns there with the message unsent. After the switch applies, Enter sends.
  A request excluding the target keeps its policy and state and cannot dispatch
  through that model. Changing the project conversation model does not grant or
  resume excluded requests. Reserved/uncertain calls still fence replacement.
- In Profiles, select a profile with ←/→ and press **N** to rename it. Enter accepts the name and S saves. Role assignments, fallbacks and active work keep using the same profile.
- `+` duplicates a profile. To remove one, select it with ←/→ in Profiles,
  press Delete, then S to save. To undo all draft changes before saving, press L.
  Removal also clears that profile from role allowed lists and fallback lists.
  Keep at least one profile. When you delete a default, the only other profile
  takes over its defaults. If several remain, choose the replacement. Profiles
  added in the same draft are available immediately. Review any task overrides or
  request policies that explicitly pin the profile before removing it.
- Sections2–6 retain role defaults/allowed profiles,
  fallback, coordinator switching, unreserved task overrides and policy amendments.
  A new provider/destination needs the normal saved scope/policy/context grant;
  routine attempts under that policy need no repeated approval.

Catalog inspection reports authentication as not checked. It does not read the
private credential store. Known catalog models must not be advertised as tested
or authenticated. Use `waywr models list --search QUERY` outside a project as well.

## Team profiles and max workers

Open `/roles` or **F3 → 2 Roles**. Use ↑/↓ to select **Coordinator**, **Worker**,
**Reviewer** or **QA / Tester**, then ←/→ to browse profiles in the draft. Space makes a profile
available to that role or removes it. Enter makes it the default and S saves.
Removing the default promotes the first remaining profile. Delete clears the entire selected role in the draft. Space adds the first profile back as its default. Each role needs at least one profile when you save.
One profile can serve several roles. A role can have several available profiles.

For example, assign a coding profile as the Worker default and add a second
profile for test-writing assignments. Give Reviewer a separate profile. The
coordinator can choose among the profiles approved for each assignment. The
plan review shows the defaults and any choices fixed for that request. F6 shows
the model selected for each reserved assignment. Use `/model` to switch the
active coordinator.

A Reviewer inspects submitted changes and reports findings. A QA / Tester selects
commands to exercise a behavior on a specific commit. Waywr runs those commands
in a separate checkout and shows the tested commit and outcomes in F6. A tester
can also identify a missing prerequisite or a check that needs a person. For
example, ask the coordinator to delegate verification of division by zero to QA.
You can give QA the same profile as Reviewer or choose another.

Saving a Worker, Reviewer or QA default affects the next eligible assignment.
An assignment already running finishes with its reserved profile. A request
can pin a role or require approval for a changed profile. The highlighted role
in **F3 → 2 Roles** shows the pin or points to **6 Policy** for an additional
grant. A coordinator change takes effect after its current call settles. Workers
can continue during the handover.

**Max workers** defaults to **2**. Each worker, reviewer or tester uses one slot.
The coordinator can keep planning while both slots are occupied. Choose **1–16**
or **No limit**, then press S. No limit lets every independent, ready assignment
start as capacity permits. Concurrent calls to paid providers can use credits quickly.

Lowering the project limit lets running assignments finish. New assignments wait
for a slot. Each request also retains the limit shown when you approved its plan,
so increasing the project limit applies within that request’s approved ceiling.

### How assignments coordinate

The coordinator chooses how much to delegate. A simple change can use one
worker. Larger requests can split at independent files, behaviors or explicit
handoffs. Workers see their assignment and a short summary of named
dependencies. When QA depends on a review, it receives the reviewed commits
and a preview of the open blocking findings. When a reviewer depends on QA,
it receives the tested commit, criteria, and observed results, including any
missing prerequisite. If QA records a failed or blocked verdict on a submission
named in that review, the reviewer can start and investigate. A failed tester
call without a verdict leaves that dependency waiting. Required QA still needs
a passing result on the final revision. A worker depending on an implementation receives the
submitted commit and its summary. Full records remain available to the
coordinator. The configured limit still governs simultaneous work.

When the next decision depends on an assignment, the coordinator can ask the
service to call it again when a result arrives. The service continues dispatching
eligible assignments. A blocked assignment, new directive or message addressed
to the coordinator can also wake it. The wait survives detaching and reopening.

QA submits a short criterion and command for each check. If a criterion exceeds
512 UTF-8 bytes, the tester can shorten it during the same assignment. For a
tracked shell script, use the command directly, such as `sh scripts/check.sh`.
The runner sets `PYTHONDONTWRITEBYTECODE=1`. Wrapping a command in `env`
requires an exact approved recipe.

Workers, reviewers and testers can send short questions, answers and findings
to named assignments in the same approved request. For example, a worker can
ask which CSV columns to emit, and a tester can ask a reviewer which empty
result to check. An active recipient sees new messages between model turns.
A later invocation of the same assignment receives recent messages and can
page back through its exchange. The coordinator can inspect all exchanges in
the current scope. If an answer is unavailable, an agent can report the
prerequisite and release its slot for other assignments.

A reviewer still records findings on the submitted revision. QA still reports
what the service actually ran and observed. A message can flag a disagreement
for the coordinator, but cannot approve a change or count as a passing check.

### When an assignment needs sign-in

If a worker, reviewer or tester lacks credentials or receives a confirmed
authentication refusal before using tools, Waywr pauses new work on that
request. It keeps the assignment and checkout. Open **F9 → Sign in to
continue**. Assignments waiting on the same provider can resume together.
You can detach and return to the same question.

Successful sign-in retries the assignments with their selected profiles. If
you signed in outside Waywr, choose **Already signed in**. If sign-in fails or
the provider rejects the retry, Waywr uses the displayed fallback when one is
approved. You can also select **Use approved fallback** directly. Waywr prefers
the coordinator’s profile when the assignment’s role and policy allow it.
Cancelling sign-in leaves the choice open. Credentials stay in the provider
runtime’s private store or SDK environment.

## When the coordinator hits a provider limit

- **Rate limit.** Waywr keeps the request and outstanding assignments. It uses
  the next configured fallback approved for that role and request, or waits to
  retry. A provider retry interval takes precedence. Without one, Waywr schedules
  its own retry after a minute. You can detach during the wait.
- **Quota exhausted.** If an approved fallback is available, Waywr can use it.
  Without a fallback or reset interval, the request waits. Use `/model` to
  switch, or select the same model to retry after restoring quota.
- **Credentials rejected.** Open `/login`. For an active development request,
  use **F3 → 1 Profiles → A** to resume with the saved profile. For a stopped
  conversation, send a new message after signing in.
- **Context full.** Waywr makes a smaller call when it can page optional
  material such as diffs, project previews or recent knowledge. The call keeps
  the current request, approval, needed evidence pages and worker outcomes.
  If those inputs still exceed the model’s window, Waywr uses an approved
  fallback if available, or asks you to choose a larger model with `/model`.
- **Incomplete reply.** Waywr discards a decision cut off by the output limit.
  A lost connection with an unknown provider outcome requires explicit recovery.


## Configuration and authentication

The runtime supplies supported thinking levels and its default through catalog
metadata. Old catalog caches refresh offline when the new service opens; saved
profiles and grants are not rewritten. Existing profiles without an explicit
level display `default (LEVEL)` when metadata is available. For manually entered
models with no capability metadata, levels remain unverified and exact options
stay editable. The display describes a requested setting, not provider attestation
of internal computation. Known unsupported levels refuse before authentication or
HTTP; they are not silently clamped. The agent loop receives the selected level
explicitly, and runtime events/receipts retain the requested level.

Custom model entries may set `reasoning: true` and `thinking_level_map` using
SDK level keys and native values; `null` marks an unsupported level. The runtime
derives choices/defaults with the SDK helpers, rather than a provider-name table.

`WAYWR_MODELS_CONFIG` selects an absolute model configuration file. Otherwise a
new project uses the existing `$XDG_CONFIG_HOME/waywr/models.json`, or
`~/.config/waywr/models.json`. The chosen path is saved in the profile transport. Create it before initialization,
or set transport.config in F3 and save when adding a new file later.
See the [configuration example](../model-runtime/models.example.json). Providers
specify an ID, API protocol, endpoint, credential environment-variable name and
models. Built-in provider clients already come from the SDK; do not duplicate
those clients in the coordinator. Custom endpoints currently support the shared
OpenAI Completions/Responses, Anthropic Messages and Google Generative AI protocols.

Supported SDK credential variables from the calling terminal are forwarded to the
project service/runtime by name, never recorded in packets. Explicit
`waywr models login PROVIDER --method oauth` or `--method apiKey` uses the SDK's
provider-owned flow and a private Waywr `auth.json` under XDG config. It does not
import or modify Codex/Claude/Pi credentials. API-key input is hidden on a TTY;
writes use mode0600, atomic replacement and a cross-process lock to preserve
concurrent provider updates. Actual account login/token refresh is not verified
by the fixture checks. Providers needing additional ambient environment setup
retain their SDK requirements; catalog presence is not authentication proof.

Use `/login` inside Waywr, or G in F3 Profiles to start with that profile's
provider selected. Choose a provider, then one of the interactive methods reported
by the SDK. Provider/account credentials serve its models; selecting a new model
does not inherently require a separate login. Some providers use API keys or
ambient/cloud setup and do not offer browser login. Environment-only custom
endpoints retain their configured auth_env; no interactive flow is invented.

OAuth URL/device-code notifications open the local browser through xdg-open;
Ctrl-B retries opening, and the URL remains available for manual/headless use.
SDK callback or code-entry handling completes the flow. Secret/API-key and manual
code entry are masked in a separate ephemeral editor. Esc cancels and returns to
the prior view; Ctrl-Q leaves promptly. Draft, service work and model/scope choices
remain unchanged. Signing in never retries a message or releases held input.

The sign-in child speaks private stdin/stdout events directly to the UI, outside
project IPC/outboxes/history. Keys, codes and OAuth notifications are not persisted
as project data. The SDK writes tokens to the private credential store; raw SDK
exchange/refresh errors are suppressed because they may include response bodies. The
SDK's own complete static OAuth registration helper is included in the single-file
runtime so its dynamic flow imports do not depend on installed node_modules.
No provider/model allowlist was added. Actual account consent/token exchange and
refresh remain operator verification; local API-key fixtures and OAuth prompt/
cancellation checks do not establish successful account access.

For the built-in Anthropic provider, run `waywr models login anthropic --method oauth`
for its subscription login flow or `waywr models login anthropic --method apiKey`
for an API key. A missing-credentials reply does not retry
automatically: sign in, then deliberately send again. Older queued inputs remain
held. To use another provider, choose it with `/model` in Simple view and confirm the destination.

Never place actual keys/tokens in model options or tracked configuration. Runtime
options cannot override credentials, headers, endpoint, signal or process identity.
Credentials remain outside project preferences, packets and readable projections.

## Execution, results and usage

Each operation goes through the same process interface: one frozen JSON request,
normalized JSONL text/tool/usage events and one terminal result. The library owns
the model/tool loop. Waywr supplies task read/write/edit/shell tools and a typed
`submit_result` tool using the existing result schema. Coordinator/review operations
submit typed decisions/evidence without arbitrary filesystem tools; workers receive
the assigned checkout. Role restrictions do not depend on provider/model names.

The runner creates each non-worker child's private working directory before
dispatch; this includes conversation/workflow coordinators and local checks.
Workers continue to use their assigned checkout. A directory preparation failure
produces a settled local configuration failure with positive nonlaunch evidence,
without a child dispatch or an uncertain-result marker. Retained uncertain
attempts are not automatically rewritten or retried.

This is a trusted same-UID runtime, not an OS sandbox. The former CLI sandbox
flags are not applied or claimed. Worktree ownership, no remote publication,
project scope and result validation remain application contracts; model instructions
and cwd do not create a filesystem/network security boundary. A stronger portable
execution sandbox is not delivered by this slice.

New attempts resolve the current Node executable and bundled runtime. The saved
`bundled` locator does not pin a project to the release that initialized it. Each
attempt freezes resolved executable/runtime hashes and model configuration bytes.
Private operation snapshots prevent a later config edit from changing a launched call.
Retained shared-runtime attempts declare shared-models-v1; normal opening/maintenance
refuses an application that cannot read that execution contract.
Prepared attempts refuse changed artifacts; new attempts can use ordinary updates.
Selected custom provider route metadata is part of the saved grant. Changing its
endpoint/protocol/auth locator requires saving/reviewing the changed profile; it
cannot silently redirect existing approved work. Merely adding model metadata does
not change that route. Filesystem/tool effects are adopted only through the existing
host settlement, scope, exact commit/review and receipt checks.

Activity and usage are carried into existing worker views and retained evidence.
In Simple view, open `/status` for the current coordinator conversation call or
the most recent call with telemetry for this topic. Advanced also shows these
details in the main conversation. The readout names that
call's selected provider/model and thinking level, separate from saved preferences.
Active calls refresh through a small read-only telemetry request once per second;
missing refreshes and disconnected views are labelled. A disconnected view does
not keep timing cached work as active. Event/snapshot recovery continues across
transient busy replies and failed retry batches without resubmitting any call. Completed-call totals remain
visible after reopening. Starting a new call does not borrow the previous totals.
This summary covers conversation calls; autonomous workflow coordinator operations
are not yet included in it. Existing worker activity remains separate.
Token totals are cumulative per attempt; repeated UI refreshes do not add them.
Input/output and cache read/write counts stay separate. Context remaining uses
the last response's usage and catalog capacity, labelled as an estimate rather
than a prediction of the next prompt or subscription quota. Missing usage,
cost or capacity remains unknown. SDK cost may be estimated from catalog prices;
no subscription quota or billed-account balance is inferred. The provider's canonical
model identity is not independently attested; records distinguish the selected SDK
route from a provider-reported identity. Hidden reasoning is not projected.
Only bounded numeric usage and selected identity/activity fields enter this
projection. Raw prompts, tool output and extra runtime fields remain outside it.

Lost/ambiguous post-send completion remains uncertain even after local process exit.
Cancellation fences adoption and settles owned local processes; it does not prove
remote generation completed. Do not automatically resend an uncertain operation.
