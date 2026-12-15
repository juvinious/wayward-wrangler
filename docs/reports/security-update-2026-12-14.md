# Dependency security update — 2026-12-14

Scope: reproduce current security findings and update affected dependencies on
`plan/usability-and-installation`, task base 77b6024. Acceptance is clean strict
Rust/npm/Python audits plus focused compatibility and packaged-startup checks.
No compiler update, provider SDK upgrade, operator installation or workflow trial.

## Findings and remediation

| Dependency | Before → after | Reason |
| --- | --- | --- |
| serde_json | workspace 1.0.154 / retained frontend 1.0.152 →1.0.157 | RUSTSEC-2026-0649, -0650, -0659: JSON validation, recursion and error-message safety |
| url | 2.5.8 →2.5.9 | RUSTSEC-2026-0592: nested blob URL stack overflow |
| serde/core/derive | 1.0.229 →1.0.230 | Old releases are yanked and denied by the existing strict audit |
| pin-project-lite | 0.2.17 →0.2.19 | Old release is yanked; intermediate 0.2.18 is also yanked |
| ws | 8.22.2 →8.23.2 | GHSA-37g9-w4hg-h9qr: unbounded automatic pong responses |
| orjson | 3.13.0 removed; meteorjson 3.13.0 added | PYSEC-2026-4403 through -4406; no patched upstream orjson release |

Rust advisories: [JSON validation](https://rustsec.org/advisories/RUSTSEC-2026-0649.html),
[JSON recursion](https://rustsec.org/advisories/RUSTSEC-2026-0650.html),
[boolean-key errors](https://rustsec.org/advisories/RUSTSEC-2026-0659.html),
[URL origins](https://rustsec.org/advisories/RUSTSEC-2026-0592.html).
The [WebSocket advisory](https://github.com/advisories/GHSA-37g9-w4hg-h9qr)
and [orjson disclosure](https://blog.trailofbits.com/2026/12/10/unpatched-critical-vulnerabilities-in-orjson/)
provide the other remediation bounds.

The Python change uses upstream releases that import meteorjson: LangSmith 0.16.12,
LangGraph SDK 0.4.16 and checkpoint-sqlite 3.2.0. The last requires checkpoint 4.3.1.
Other Python pins, including LangGraph and langchain-core, are preserved. Resolution
matches all 41 lock entries exactly; no orjson distribution or import shim is installed.
The fork is temporary, with upstream security maintenance promised through
May 31, 2027; reassess this optional Python toolchain before that deadline.
It is not a Rust application runtime requirement.

Both Rust manifests now require the patched JSON/Serde floors. Cargo selects the
required form_urlencoded 1.2.3; the retained frontend lock's derive dependency also
requires syn 3.0.9. That retained graph was validated with a minimal standalone
manifest. Cargo normalized tempfile's existing getrandom dependency edge in the
workspace lock without changing either package version. Locks were updated in
place; Rust stays at 1.99.0. Provider SDK pins and all security gates are unchanged.
Required Rust notices were regenerated; runtime npm notices are generated in the bundle.

## Observed checks

Using cargo-audit 0.22.2 and fresh RustSec database
`e38d1f9528843c0beafa140dfd9f646e74728dec`:

- Before: workspace has four vulnerabilities/four yanked warnings; retained
  frontend has three vulnerabilities/four yanked warnings. After: both strict
  `--deny warnings` audits pass with zero vulnerabilities or warnings.
- npm audit: one high production finding before, zero findings after, including
  development dependencies. The locked
  bridge builds and all 13 real-SDK/HTTP/dummy-login fixtures pass without account calls.
- OSV: one Python package/four advisory IDs before, zero affected packages after
  among 41 pins. In an isolated environment, pip check passes, vulnerable orjson
  is absent, distinct JSON keys roundtrip and the existing real SQLite checkpoint
  persistence/continuation fixture passes without launching workers.
- Locked Rust workspace/all-target compilation, three codec checks and four IPC
  checks pass. The frozen timestamp packet's exact bytes were characterized before
  dependency changes and remain identical afterward. The 189-package notice check passes.
- Remapped paired bundle passes privacy gates for all three binaries and complete
  resources. Real isolated installer/service/TUI startup and detach pass with slow
  IPC, 18 manifest hashes and zero traced accesses to the source checkout. Download
  transport is a fixture; no systemd bootstrap, provider call or development job.

Archive: `waywr-v0.4.0-security.20261214-linux-x86_64-gnu.tar.gz`.
SHA256: `bb2f95cc4b2fd2f7b6dffa11c3729cbc0f8bbda5ffece45bf056933d5d143a64`.
Manifest SHA256: `c97aa01f9605cb29e749ef54f427dff6214f415f6256eb15b3089d04660b7cac`.
Built from the task working tree at parent 77b6024; not installed or published.

## Main delivery and remaining limits

Scheduled security run 49457741164 still audits main 085cc6c and fails on the new
Rust findings plus the previously fixed SQLite/rustix versions. Its timestamp is
December 15 UTC / December 14 local time. The feature PR does not update main.

An unapplied security-only patch is prepared at the ignored local path
`target/security-review/2026-12-14/main-security.patch`. It applies cleanly to a
file fixture at that exact main head and yields the audited manifests, both locks,
Python pins and notices. Main predates the shared npm runtime, so that patch has
no runtime SDK files. It supersedes the earlier November patch artifacts.
Full main compilation, hosted reruns and any dependency PR rebasing remain unverified.
The user owns applying/pushing/reviewing those changes; no remote write or merge.

The significant native workflow remains unperformed and deferred by the user;
these compatibility fixtures do not satisfy it. No operator app/service/configuration
was changed and no new feature work was included.
