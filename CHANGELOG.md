# Changelog

User-visible changes. Versioned entries become the release notes for matching tags.

## [Unreleased]

- Add `waywr update` for source and binary installs, including exact release tags and custom installation prefixes.
- Show the coordinator’s blocking question in chat and collect pending request actions under F9.
- Choose starting files and a branch from chat, then approve the plan or ask for changes.
- Share provider/model execution through the multi-provider runtime, with searchable models, thinking controls and in-app sign-in.
- Switch the coordinator to a saved model with one action in Profiles or Switch.
- Remove extra project profiles in F3 and save the change alongside other preference edits.
- Refresh a provider’s model catalog from the picker or CLI and reuse it offline.
- Update the bundled provider catalog, including GPT-6.3-Astra, GPT-6.2-Sol and GPT-6.2-Astra for Codex.
- Add live steering, editable follow-ups, mouse scrolling and separate interrupt, leave and pause controls.
- Reopen projects across application builds and renew obsolete sessions without per-project build pins.
- Avoid startup timeouts while reading large service snapshots.
- Install public bundles over HTTPS without GitHub login, with latest-stable selection and integrity checks.
- Patch SQLite/rustix dependencies and include MIT licensing, dependency notices and build-path privacy checks.
- Patch JSON/URL parsing and WebSocket vulnerabilities; remove vulnerable orjson from optional Python tooling.
- Build tagged Linux releases with reviewed changelog notes and separate preview releases from latest stable.
