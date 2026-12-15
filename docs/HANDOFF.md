# Waywr handoff

Waywr v0.1.0 is published as the latest normal Linux release. The installation
and release preparation PRs merged through CI. The tag workflow validated the
source, built the bundle and passed its security audit. Its final tag lookup
failed. The verified job artifacts and notes were published from that run, then
the public latest installer returned `waywr 0.1.0 (v0.1.0)` in an isolated prefix.

This branch corrects the publish lookup. The regression uses real annotated
and lightweight Git refs and checks that a mismatch prevents publication.
The next tag will exercise the corrected publisher on GitHub.

[Installation](distribution.md) · [Release guide](releases.md) ·
[Task-based QA](agents/task-profile-routing.md)
