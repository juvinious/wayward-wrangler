# Waywr handoff

`feat/project-privacy-checks` starts at `f6f4a21` (PR #29). This checkpoint
adds local project identifiers, per-rule exceptions and checked release
tarballs. The coordination work on `feat/agent-coordination` is separate.
Follow the [Git and review boundary](../AGENTS.md#git-and-review-boundary).

An isolated project exercised the combined check runner with a real package
containing a generated private identifier. The build succeeded, the privacy
check failed, and the clean rebuild produced a passing SHA-256 receipt. A
second Git fixture covered intermediate commits and exact-blob exceptions.
See [project privacy checks](ordinary-project-workflow.md#checking-private-identifiers-and-release-tarballs)
for configuration, supported formats and limits.

Next is local review. Hosted artifact verification and an authenticated
comparison of coordination token usage remain open. Release is on hold.
The prior handoff recorded four unrelated backend failures on its baseline
(native worker result, capacity continuation, neutral planning and default
profile validation).
