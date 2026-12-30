# Spec Delta

## ADDED Requirements

### Requirement: Config-dependency enforcement

Config items SHALL declare prerequisites in the registry (data-driven — current AND future). Any action dependent on config — creating a ticket, saving dependent config, spawning an agent — SHALL be blocked until its prerequisite is set, with clear sign-posting: an actionable message + a link to where the prerequisite is set. Browsing is NEVER blocked — the interface never forces a route. Dependent saves refuse (422), generalizing the hardcoded project_dir→prompts 422.

#### Scenario: A dependent save refuses while its prerequisite is unset

- **WHEN** a user saves a dependent config item whose declared prerequisite is unset
- **THEN** the save refuses with 422 carrying an actionable message ("you must set {prerequisite} before {dependent} can be saved") + a link to where the prerequisite is set — the item's value is kept for correction and the interface stays fully viewable (only the save blocks, never the view)

#### Scenario: The refusal links to the prerequisite's config

- **WHEN** a dependent-save refusal lands on any surface (a Settings row, the Prompts section, or a future surface)
- **THEN** the error carries a link navigating to the prerequisite's config location (the settings section deep link `/settings?section={slug}`) and the message names both items, guiding the user to where the prerequisite must be set

#### Scenario: The prompts write doors refuse actionably

- **WHEN** `PUT /api/prompts/{stage}` (content or model) or `POST /api/prompts/{stage}/restore-default` fires while `project_dir` is unset
- **THEN** the same actionable refusal returns (the generalized hardcoded 422) — the message names project_dir and links to the Project section — and the existing e2e pin (the refusal toast contains 'project_dir') survives

#### Scenario: Ticket creation is blocked until essential config is set

- **WHEN** the user attempts to create a ticket while essential config (`project_dir`) is unset
- **THEN** the creation is blocked with the actionable message ("you must set the project directory before tickets can be created") + a link to the Project section — the board stays viewable (the user can still browse); the New Brief dialog gates PRE-EMPTIVELY while the prerequisite is unset (the owner's 2026-12-30 ruling on the deferred design call — the disabled-with-reason shape; see the next scenario) — the OBSERVABLE is the block + the sign-post + browsing stays free

#### Scenario: The New Brief dialog gates pre-emptively while its prerequisite is unset

- **WHEN** the user clicks "+ New Brief" while a ticket-creation prerequisite is unset (today: `project_dir`)
- **THEN** the dialog opens showing an explicit error message (naming the prerequisite + a real link to where it is set — the Project section), the form inputs are greyed out (disabled), and the Create Brief button is disabled — the trigger itself stays clickable (the click is how the error is revealed); the backend 422 still enforces (client-side gating is UX, not security — the error-on-attempt inline refusal stays as the backstop); once the prerequisite is set the dialog is fully usable

#### Scenario: Setting the prerequisite lifts the block

- **WHEN** a dependent save or a dependent action (e.g. ticket creation) is attempted after its prerequisite is set
- **THEN** it proceeds normally — a save fires one `PUT /api/settings/{key}` + one `config_changed` event; a ticket is created — with no refusal/block

#### Scenario: Future items inherit the enforcement

- **WHEN** a new config item declares prerequisites in the registry
- **THEN** the enforcement applies automatically to dependent saves AND dependent actions (the declarative model is universal — current AND future items, no per-item wiring)

#### Scenario: Browsing is never blocked

- **WHEN** a user views the board, opens a ticket, or navigates the interface while essential config is unset
- **THEN** viewing/browsing is NEVER blocked (the interface never forces a route — the user clicks around freely); only the config-DEPENDENT ACTIONS are blocked, with clear sign-posting of how to resolve

### Requirement: Essential-config guidance

When essential config (project_dir) is unset, the board SHALL show a dismissible quick-essential-setup dialog (closeable — browsing stays free) stating the config must be set before dependent actions, with a direct project_dir input, AND a persistent amber '!' header indicator next to Settings (click reopens the dialog, clearing the dismissal) while incomplete. The wizard's copy SHALL state the same, keeping min-set + skip.

#### Scenario: A partial-config instance is guided on the board

- **WHEN** kanbyte.env exists but project_dir is unset (the migrated/dev-instance shape — the first-start redirect never fires) and the board loads
- **THEN** a dismissible quick-essential-setup dialog appears: it states project_dir must be set before dependent actions can be used and offers a direct input to set it (one `PUT /api/settings/project_dir`)

#### Scenario: Setting project_dir in the dialog saves it

- **WHEN** the user enters a valid absolute path in the dialog and confirms
- **THEN** `PUT /api/settings/project_dir` fires, the value lands in kanbyte.env, and the dialog resolves (the guidance is satisfied)

#### Scenario: The amber indicator warns while essential config is incomplete

- **WHEN** `project_dir` is unset (essential config incomplete)
- **THEN** a persistent amber '!' warning indicator renders in the header next to Settings (the design-system warning token); clicking it REOPENS the guidance dialog — clearing the persisted dismissal so it renders — and the indicator disappears once `project_dir` is set (the gear → /settings stays: the full-settings route remains reachable; the indicator's accessible name matches the reopen action)

#### Scenario: The '!' reopen clears the dismissal once

- **WHEN** the user clicks the '!' indicator after manually closing the dialog (Later/Escape/backdrop)
- **THEN** the stored dismissal is cleared and the dialog renders; closing it AGAIN re-persists the dismissal (no re-nag on reload — the doctrine holds); a successful save closes the dialog without ever setting the flag

#### Scenario: The dialog title is legible in dark mode

- **WHEN** the board runs in dark mode and the guidance dialog renders
- **THEN** the dialog's title carries an explicit light/dark text color legible on the dark floating card (matching the sibling-overlay heading convention); light mode is unchanged — every guidance surface is dark-mode correct (the owner tests in dark mode)

#### Scenario: Closing the dialog never hard-gates

- **WHEN** the user closes the guidance dialog
- **THEN** the board stays fully viewable and usable (browsing free — never forces a route); the dismissal persists (mechanism the builder's call — it does not re-nag on every reload); the config-DEPENDENT actions (ticket creation, dependent saves, agent spawn) still block with sign-posting until `project_dir` is set

#### Scenario: The wizard copy states the dependency

- **WHEN** the /setup wizard renders (a fresh install)
- **THEN** its copy states that essential config (project_dir) must be set before dependent actions can be used and that the board stays viewable — while keeping the min-set collection + skip (behaviour unchanged)

### Requirement: Essential-config prominence in Settings

Settings SHALL lead with the essential config — every registry group carrying an essential setting (the essential set, data-driven current AND future) pins to the TOP of the section nav, registry order preserved among the rest. An essential setting that is UNSET SHALL carry amber (warning-token) text stating it is essential and has to be filled in; the note clears once set. Every surface dark-mode correct.

#### Scenario: The essential config section leads the settings nav

- **WHEN** the Settings page renders
- **THEN** the group carrying essential settings (Project today — project_dir) renders at the TOP of the section nav (essential-first pinning — structural, regardless of set state; data-driven off the essential set so a future essential setting's group leads too); the remaining registry order is preserved and the Prompts-before-Developer invariant is unchanged

#### Scenario: An unset essential setting states it is essential

- **WHEN** an essential setting (project_dir today) is UNSET
- **THEN** its settings row carries amber (warning-token) text stating it is essential and has to be filled in (dark-mode correct); when it is SET the note clears; universal — future essential settings inherit the note (data-driven off the essential set)

### Requirement: Project registry group

project_dir SHALL live in a dedicated "Project" registry group — a top-level Settings nav item; the essential-first pinning (data-driven off the essential set) places it at the TOP automatically. "Agent runtime" keeps the remaining runtime settings. The move ripples: the refusal section slug becomes "project" (e2e legs update); stale "Agent runtime" wording corrects; the group carries a pane description.

#### Scenario: project_dir lives in the Project group

- **WHEN** the settings registry is queried
- **THEN** project_dir's group is "Project" (not "Agent runtime"); the Settings nav shows a "Project" section; the essential-first pinning places it at the TOP

#### Scenario: The refusal links to the Project section

- **WHEN** a dependent action refuses because project_dir is unset
- **THEN** the structured refusal's section is "project" (slug off "Project"); the deep link navigates to the Project section

#### Scenario: Agent runtime keeps the remaining settings

- **WHEN** the settings registry is queried
- **THEN** "Agent runtime" still carries opencode_model, opencode_api_url, herdr_bin, heartbeat/stall timeouts, high_thinking, kanbyte_api_base, opencode_password — and its pane description is accurate for the remaining set

### Requirement: Directory-picker affordance

The project_dir input(s) SHALL carry a directory-picker affordance — a folder-icon button to the right of the input that opens the platform's NATIVE OS directory dialog (server-side; cross-platform Linux/macOS/Windows — no browser can return an absolute path) and populates the input with the chosen ABSOLUTE path (populate, NOT auto-save). Cancel + failure leave the input unchanged; the manual input stays available. Applies to EVERY project_dir input (guidance dialog + Project section).

#### Scenario: Picking a directory populates the input

- **WHEN** the user clicks the picker icon and selects a directory in the OS dialog
- **THEN** the input is populated with the chosen ABSOLUTE path (the user still presses Save — populate, NOT auto-save) and the path passes the existing input validation

#### Scenario: The picker is cross-platform

- **WHEN** the kanbyte server runs on Linux, macOS, or Windows
- **THEN** the picker opens that platform's native directory dialog (Linux: a GTK/KDE/lightweight utility; macOS: the built-in AppleScript choose-folder; Windows: the built-in PowerShell folder dialog); the chosen absolute path populates the input on every platform

#### Scenario: Cancelling leaves the input unchanged

- **WHEN** the user dismisses the OS dialog (cancel/close/escape)
- **THEN** the input is unchanged and the interaction ends gracefully (no error — the user cancelled deliberately)

#### Scenario: Picker failure is graceful

- **WHEN** the picker is unavailable (the dialog utility is missing/unreachable), the dialog fails to open, or it times out
- **THEN** a graceful error message surfaces + the input stays unchanged (no crash; the save path is unaffected; the manual input stays fully available — the picker is a convenience, never the only door)

#### Scenario: Every project_dir input carries the picker

- **WHEN** the guidance dialog or the Project section renders the project_dir input
- **THEN** both carry the picker icon (universal — every project_dir input, current AND future, inherits the affordance); the icon + button are dark-mode correct

### Requirement: Project pane info section

The Project pane SHALL carry a short-and-sweet info section describing: the project folder (the docroot project_dir points at — prompts, workspaces, and the production files live under it), kanbyte.env (the settings file tier where overrides persist), and where prompt files are saved (<project_dir>/kanbyte/prompts/<stage>.md). Guidance copy — no gate (the guidance-never-gate doctrine); the wording is the builder's call within the pinned facts; dark-mode correct.

#### Scenario: The info section renders the pinned facts

- **WHEN** the Project pane renders
- **THEN** the info section states (short and sweet): the project folder is the docroot project_dir points at; kanbyte.env is the settings file tier where overrides persist; prompt files are saved at <project_dir>/kanbyte/prompts/<stage>.md

#### Scenario: The info section is guidance, not a gate

- **WHEN** the info section renders
- **THEN** it does not block any action (guidance copy — the board stays fully usable; the picker + manual input remain the paths to set project_dir)