# Waywr handoff

After v0.2.0, the first project privacy check covers actual checkout and home
directory prefixes in incoming Git blobs. A worker submission containing one
is withheld from review. A clean replacement can start at the safe base.
Branch advancement also checks intermediate commits and tracked binaries.
See [project workflow](ordinary-project-workflow.md#when-a-submission-contains-a-local-path).

Isolated regressions reproduced the original submission and delivery failures.
Existing working-branch preview, repair and delegated QA tests cover the normal
flow. Four additional backend tests also fail on the unmodified baseline
(native worker result, capacity continuation, neutral planning and default profile
validation). No authenticated model run or operator installation was performed.

Next privacy work: validate generated distribution artifacts and define
project-specific identifiers and exceptions. Broader model-input filtering,
secret detection and automated application-security coverage remain open.
