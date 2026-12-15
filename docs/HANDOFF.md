# Waywr handoff

The installation branch passed CI and was squash-merged through PR #13.
This branch prepares the first Linux release, `v0.1.0`. The frontend
version, lockfile and dated changelog entry identify the release.

Follow the [release guide](releases.md) for the checked main commit, tag and
public installer verification. After publication the default installer can select this stable tag. The [QuickCalc trial](agents/release-acceptance.md#quickcalc-live-result)
is complete. UI and [task-based QA](agents/task-profile-routing.md) follow
on a separate branch.
