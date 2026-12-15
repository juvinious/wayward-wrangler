# Rust audit follow-up — 2026-11-17

Historical evidence. Current dependency findings and replacement patch artifacts
are in the [December update](../../reports/security-update-2026-12-14.md).

Outcome: identify the reported Rust audit failure and prepare only the required
dependency fixes. Acceptance: reproduce strict audit failures on the affected
lockfiles, apply minimal patches to isolated file fixtures and observe clean
audits. Compiler changes, broader dependency updates and remote writes are excluded.

## Findings

The working branch at dc9b342 already contains the fixes from `5937110`.
Both its workspace lockfile (292 dependencies) and retained frontend lockfile
(198 dependencies) pass `cargo-audit 0.22.2 audit --deny warnings` against freshly
fetched RustSec database `233155b4025b854c68a4b199c0e32d7fd53291a2`.
The compiler remains Rust 1.99.0; the failures concern dependencies.

Read-only hosted inspection identifies these still-failing targets:

| Target | Head / security run | Finding |
| --- | --- | --- |
| main | 085cc6c / 43915154541 | libsqlite3-sys 0.38.2 and rustix 1.1.5 |
| Dependabot PR14 | 4f24490 / 43957167383 | rustix 1.1.5; root audit exits before the frontend audit |

The required bounds are libsqlite3-sys >=0.39.0 for
[RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) and
rustix >=1.1.6 for
[RUSTSEC-2026-0486](https://rustsec.org/advisories/RUSTSEC-2026-0486.html).
The existing fix selects rusqlite 0.41.1/libsqlite3-sys 0.39.1 and rustix 1.1.6.
No newly affected dependency was found in the current branch.

## Review artifacts and evidence

Two unapplied patches are retained locally under the ignored directory
`target/security-review/2026-11-17/`:

- `main-rust-security.patch`: only backend/Cargo.toml, both Cargo.lock files and
  THIRD_PARTY_NOTICES.md. It extracts the existing security fixes without the
  usability work, workflow changes or prior session documentation.
- `pr14-rustix-security.patch`: only rustix's version/checksum in both PR14
  lockfiles and its notice version. All other dependency selections are retained.

Each patch applies cleanly to file fixtures copied from its exact target head.
Before applying, main has one vulnerability and one denied unsoundness warning in
the workspace lock, plus the warning in the frontend lock. PR14 has the rustix
warning in both locks. After applying, all four strict audit invocations report
zero vulnerabilities and zero warnings. No advisory ignore or audit gate changed.

The current branch also passes locked workspace/all-target compilation and its
189-package notice inventory check. No source, dependency pin, lockfile or
compiler was changed in the working branch for this follow-up. No application,
service, provider login or model call was exercised.

The patches are review artifacts, not applied commits on main/PR14. Their full
builds and hosted reruns remain unverified; PR14's other dependency changes may
need separate compatibility/notice work. The user chooses how to land the
security changes. The prior instruction to keep the usability PR unmerged before
the significant native workflow remains in force.
