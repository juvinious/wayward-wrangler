# Product roadmap

Waywr's goal is a useful daily loop: open a project, give a development request,
review the result, leave, update the application and continue the same work.
The priorities are broad model support, a fluid application lifecycle, then
coordination proven through a substantial real application.

## Shared model support

The shared provider runtime and searchable provider/model/thinking selection are
implemented. Provider IDs, catalogs and native options belong in that layer,
not in coordinator branches. New models on supported protocols should be added
through metadata/configuration. New protocols or authentication methods can need
integration code. Catalog coverage does not imply account access or equal model
quality. See [providers](provider-selection.md) and the
[architecture decision](execution-adapter-decision.md).

## Installation and daily use

Local source installation, compatible project reopening, idle service handover,
busy-owner attachment and obsolete-session renewal are implemented. The TUI has
separate interrupt, leave and pause actions, live steering, editable follow-ups,
model controls and mouse-wheel scrolling. See [controls](tui-controls.md) and the
[daily-use walkthrough](verify-usability.md).

The [public installer](distribution.md#install-a-public-binary-release) now supports
latest-stable/exact-version HTTPS downloads without GitHub login. The first published Linux bundle is v0.1.0. The installed launcher
updates a source or binary installation in place. Uninstall remains planned. Debian packaging follows a working install/update/uninstall route;
additional channels come later. More platforms require their own release builds.

## Coordination through a substantial application

QuickCalc completed the request-to-delivery journey with delegated arithmetic and
GUI work. Workboard extended that trial to a persistent full-stack web app
with role-based access, task filtering, and CSV export. Codex coordinated,
Opus contributed implementation, and the operator verified delivery on the
working branch and promotion to local `main`. The trial exposed recovery
and QA handoff issues along the way. The operator also verified and delivered
the subsequent editor handbook. [Workboard trial](reports/workboard-review-repair.md)
