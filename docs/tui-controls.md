# TUI keyboard contract

Controls follow the focused component. Keep the applicable keys visible in a
fixed footer, keep the focused row/field in view, and give an explicit empty state
instead of silently truncating results. New panels must follow this contract.
Labels describe local draft changes separately from durable saves, context grants
and execution approvals. Browsing never grants authority or executes work.

| Context | Controls |
| --- | --- |
| Settings form | Up/Down moves fields or rows. Tab/Shift-Tab moves forward/backward. Left/Right chooses a profile or changes a discrete project setting. Enter chooses/edits the focused field. |
| Settings editor | Arrows/Home/End move the text cursor. Enter accepts into the draft. Tab/Shift-Tab accepts and moves focus. Esc cancels only the edit. Invalid JSON stays in the editor with a visible error. |
| Model/provider picker | Type or paste to filter by provider, model ID or name. Up/Down or Tab/Shift-Tab moves the highlighted result. PageUp/PageDown moves a visible page. Home/End selects first/last. Enter explicitly chooses. Esc returns one level. |
| Read-only content popup | Up/Down scrolls a line; PageUp/PageDown scrolls eight lines; Home/End goes to the start/end. Alt+PageUp/PageDown moves one line. |
| Modal action row | Left/Right or Tab/Shift-Tab selects an action. Enter activates it. The initial choice stays non-destructive. |
| Existing task, queue, question and history lists | Up/Down selects a row. Actions remain in their own action row. Page keys scroll displayed content. |
| Select and copy text | Drag the left mouse button across visible chat or read-only detail text. Release to copy the highlight. |
| Worker follow-ups | `/defer` opens Worker notes for optional follow-ups or Deferred for saved items. Left/Right switches lists. Type to filter, Up/Down or Tab/Shift-Tab selects, PgUp/PgDn scrolls, and Ctrl-G chooses a category. Enter in Worker notes saves one item. Enter in Deferred opens a new request draft. Esc goes back. |
| Mouse wheel | Over conversation: scroll three lines per notch, keep the reading anchor through new output, and return to following latest at the bottom. Over a popup: scroll its content; provider/model pickers move their highlight without applying. Outside those regions: ignore. Focus, composer text and actions are unchanged. |
| Main composer | Up/Down moves within multiline input and recalls history at its first/last line. Ctrl-J or Shift+Enter inserts a newline; F2 is the fallback. Enter sends idle input or steers an active coordinator; Alt+Enter queues a follow-up. Ctrl-C/Esc clears nonempty input or interrupts with empty input. Tab/Shift-Tab changes focus. |
| Request inbox | F9 or `/actions` opens pending requests for the current topic. Up/Down, Tab/Shift-Tab or the wheel selects a row. Page keys move a page, Home/End selects the first/last request. Enter opens the selection. D shows its full text and reason. Esc backs out. |
| Answer a notification | Shift+← opens a single coordinator question in the chat area. For an open-ended workflow question, Custom reply starts focused. Type an answer or use Tab/Shift-Tab to select Go ahead or Decline. A proposed change offers Approve, Decline and Custom reply. Enter sends. Esc restores your chat draft. Multiple pending requests open the inbox. |
| Missing check dependency | The main screen names the dependency and blocked command. After setup, press F9, select **Run checks again**, and press Enter. D opens details. |
| Attach a file to a workflow reply | In the Shift+← or F9 reply editor, press Ctrl-O and enter a project-relative path, such as `./results.csv`. Enter copies the UTF-8 text into your draft for review. Enter again sends the reply. The file and reply together must fit in 16,000 bytes. |
| Resume a pending branch review | **Review on working branch** opens automatically for a single eligible candidate when chat is idle. Enter places the checked commit on the named branch. Esc defers. Shift+← or F9 reopens the choice. |
| Local delivery | When local edits block delivery, the main screen names the file. Press F9, select **Finish local delivery**, and press Enter to read the instructions. Waywr rechecks the checkout automatically. |
| Answer from the inbox | For a planning question, Up/Down selects an option or “Write an answer”. Enter submits and Esc returns to the inbox. For **Retry coordinator**, Enter requests one fresh decision. For a free-text workflow question, type in the separate reply composer and press Enter. Opening a request leaves the chat draft in place. |
| Plan review (Simple, default) | A ready plan opens when the composer is idle. ↑/↓ and page keys scroll. ←/→ or Tab/Shift-Tab selects Approve, Request changes, or Advanced. Enter applies the choice. Typing from the review also starts a change request. In Request changes, Enter sends the note and Ctrl-J inserts a line break. Esc returns one level. Reopen the review from F9 or `/plan`. |
| Team profiles | `/roles` or F3 → 2 Roles. ↑/↓ selects a role or Max workers. On a role, ←/→ browses profiles, Space toggles availability, Enter sets the default and Delete clears the role in the draft. On Max workers, ←/→ selects a limit. S saves. |
| Everyday status (Simple) | Above the composer, follow the current topic’s coordinator, worker or reviewer assignment, checks and delivery. Requests that need an answer appear here with their controls. Both modes show live coordinator and worker activity and elapsed time. Use `/status` for reported tokens, estimated remaining context and service details. Advanced also shows usage in the conversation. F6 lists all tasks. Use `/inspect` for workflow history. |
| View mode | `/mode` opens the project’s view picker. ↑/↓ chooses Simple or Advanced and Enter saves it. `/mode simple` and `/mode advanced` select directly. |
| Plan decision (Advanced) | F5 selects starting files and branch for a new project. Once a plan is ready, type `approve this plan` or describe a change. Tab focuses inline choices. Left/Right selects and Enter applies. Details opens the full scope editor and policy. |
| Conversation queue | F7 opens pending/applied steering and queued/held follow-ups. Up/Down selects; E withdraws/restores a pending input for editing. Applied/claimed inputs cannot be edited. Restore never sends. |
| Provider sign-in | /login or F3 G. Up/Down and Enter choose a provider/method or SDK choice. Private single-line editor for keys/codes. Ctrl-B reopens the browser URL; PageUp/PageDown scrolls details. Esc backs out/cancels; Ctrl-Q still leaves. Draft/history never receives credential input. |
| Leave | Ctrl-Q from any overlay/editor; Ctrl-D with empty input; `/detach`, `/exit`, `/quit`. Save local draft and leave immediately without confirmation or settlement wait, including disconnected state. |
| Interrupt / pause | Visible Interrupt action or `/interrupt` stops only the foreground coordinator directly. Show Stopping until settlement; typing and leaving remain available. `/pause` separately stops new dispatch; `/resume` continues it. |

Both views ring the terminal bell when a new coordinator question arrives or
work is delivered while the TUI is open. Your terminal’s bell settings determine
whether you hear a sound or see an indicator in a background tab. Opening a
project with an existing question or delivery is quiet.

Mouse capture is enabled only while the TUI runs and is restored on leave or
startup failure. On local desktops, Waywr can copy with `wl-copy` (Wayland)
or `xclip` (X11). Otherwise it sends the selection to the terminal using OSC 52.
Clipboard access then depends on terminal and multiplexer settings. Terminals
that support Shift-drag also offer their own selection.

Esc closes a popup only after its nested picker/editor has been left. Page and
Escape handling must not bypass the focused editor. Holding navigation keys
repeats movement; holding Enter must not advance approvals or repeatedly apply
settings. Modal footer hints must match actual behavior, including all sections.

Clearing resets history recall and the saved unsent draft without removing history
entries or cancelling work. Escape in a popup/editor still returns one level and
preserves the composer underneath. When a retired binding needs setup, Send opens
the saved model activation review directly. Its Keep current and Escape actions
return to the composer with the message intact; confirming activation also returns
there, leaving the message unsent until the user presses Enter again.

## Settings and model selection

In Simple view, `/model` opens the coordinator picker. Choose a model, choose
a thinking level if offered, then press Enter on **Use model and share project
context**. `/thinking` starts with the active model’s levels. Esc backs up one
step. The header shows the active model and level, plus any pending switch.

F3 opens settings. Sections1–7 select Profiles, Roles, Fallback, Switch, Tasks,
Policy and Project. S saves the current preferences/project draft, L reloads,
R refreshes the selected profile’s provider catalog in the background. In the picker, Ctrl-R refreshes the provider being browsed and preserves the search. Section changes reset content scrolling.

In Profiles, F or `/` opens all catalog models, V opens providers and C opens
models for the current provider. Enter on provider/model fields opens the same
pickers. E edits an exact ID or value directly, including IDs absent from the
catalog. In the Profiles form, ←/→ selects a profile, N renames it, `+` duplicates it and
Delete removes it from the draft. S saves the draft. L reloads all saved preferences.
Provider results include registered providers with zero catalog models; a zero-result model list explains manual entry.

The Thinking field opens levels supplied by the selected model's runtime
metadata, using the same picker controls. F3 pins draft and active model/level
labels. In Advanced view the main header shows the saved coordinator choice first and any different
active binding with its readiness state. Choosing or saving a different
level does not switch the active coordinator or expand its context grant.

The full filtered catalog is navigable; only the visible viewport is rendered.
Counters distinguish total matches from the highlighted position. Selecting a
model from F3 changes the draft only. S saves the profile. Press A in Profiles to use the saved model for the
coordinator and share the selected project context. In section 4 Switch, Enter
applies the selected saved model. The switch waits for the current turn by
default. I changes the timing and C cancels a pending switch. Section 6
retains policy amendments. Node/runtime
and JSON option fields remain available without provider-specific key bindings.

F1 and popup footers provide contextual help. See
[provider setup](provider-selection.md) for model selection and login.

## Everyday interaction

Drafting, browsing, inspection, changing topics and leaving remain available while
an operation is waiting or stopping. A disconnected view labels retained state and
stops its active-work timer. The event subscriber keeps attempting verified
resynchronization after busy replies, gaps or transport loss.

### Actions and precedence

| Action/context | Behavior |
| --- | --- |
| Enter while idle | Send the draft. Required setup offers the relevant action in place and keeps the draft. |
| Enter while the current agent works | Deliver steering at the next supported agent-loop boundary; show pending versus applied. It does not silently expand approved work. |
| Alt+Enter while busy | Queue a follow-up for after the current task. Queue controls can edit, withdraw or restore it without sending. |
| Escape in a popup/editor | Return one level. Do not clear the underlying composer or interrupt unrelated work. |
| Escape in the composer with text | Clear the draft. |
| Escape with empty composer and active agent | Request interruption immediately, preserve input/work, show Stopping until actual settlement, and keep the UI usable. |
| Ctrl-C | Clear nonempty composer input; with empty input and an active agent, interrupt. Empty idle input does not implicitly terminate work or exit. |
| Visible Interrupt action; `/interrupt` | Stop the foreground coordinator without a confirmation panel. A selected-worker stop must name that worker; it must not reuse whole-workflow cancellation implicitly. |
| Ctrl-Q, Ctrl-D with empty input, `/detach`, `/exit`, `/quit` | Save local draft and leave the UI promptly without confirmation or waiting for model/tool settlement. Active service-owned work continues; this is detach, not pause. |
| `/pause` | Stop new dispatch for the selected session/work; report current-call settlement separately. Keep typing, inspection and leave available. `/resume` explicitly continues a pause. |
| Shift+Enter or Ctrl-J | Insert a newline where terminal reporting permits. Retain F2 as a fallback. Up/Down moves within multiline input; history is recalled at the editor boundary. |
| `/model`, `/thinking`, `/status`, `/help` | Direct discoverable actions; F3 and existing navigation remain available. Show active, saved and pending choices truthfully. |
| Waiting/error | Show the affected task/call, concrete reason and available action. Preserve the draft; allow another topic or leaving. An unrelated request must not lock the whole application. |

Alt+Enter keeps Tab available for focus navigation. `/exit` and Ctrl-Q leave
promptly; `/pause` is a separate action.

Interruption is a request to stop one operation. Uncertain settlement still fences
replay, replacement or conflicting writes for that operation; it cannot prevent
closing the UI. Whole-workflow cancellation and destructive resource removal are
separate explicit actions. Neither detach nor a new message discards prior work.

After local delivery, `/deliverable` opens branch actions. Use arrows or Tab to choose an action and destination, Enter to continue, and Esc to go back. Merge includes editable title and body steps before confirmation.

In **Pull request…**, **N/T/B** edit the topic branch, title and body. **I**
toggles earlier unpublished commits. **Enter** previews. On the preview,
**D** opens the diff (←/→ changes section), **L** prepares a local branch, and
**Enter** publishes. On a failed PR, **Enter** opens an editable CI repair
request. **R** refreshes the checks. [Draft pull requests](ordinary-project-workflow.md#prepare-a-draft-pull-request)
