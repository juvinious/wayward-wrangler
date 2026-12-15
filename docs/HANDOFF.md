# Waywr handoff

Build, install and upgrades are ready for local review. The installed
`waywr update` rebuilds its source checkout or downloads from its saved release
repository into the same prefix. The [distribution guide](distribution.md)
covers first install and older installations.

Isolated source and packaged installs passed through the stable launcher,
including failed upgrades that preserved the selected release. The packaged
service and TUI opened outside the checkout. Release HTTPS was simulated locally.
A hosted tag build and published download remain unverified.

The user owns push and merge to main. Resume UI and delegation work on a new
branch after merge. [QuickCalc passed](agents/release-acceptance.md#quickcalc-live-result).
[Task-based QA](agents/task-profile-routing.md) and the larger Workboard exercise
are follow-ups. See the [security checkpoint](reports/security-update-2026-12-14.md).
