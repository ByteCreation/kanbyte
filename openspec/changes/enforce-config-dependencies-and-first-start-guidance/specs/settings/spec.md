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
- **THEN** the same actionable refusal returns (the generalized hardcoded 422) — the message names project_dir and links to the Agent runtime section — and the existing e2e pin (the refusal toast contains 'project_dir') survives

#### Scenario: Ticket creation is blocked until essential config is set

- **WHEN** the user attempts to create a ticket while essential config (`project_dir`) is unset
- **THEN** the creation is blocked with the actionable message ("you must set the project directory before tickets can be created") + a link to the Agent runtime section — the board stays viewable (the user can still browse); the New Brief action is refused / sign-posted until `project_dir` is set (disabled-with-reason vs error-on-attempt is the design's call; the OBSERVABLE is the block + the sign-post + browsing stays free)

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

When essential config (project_dir) is unset, the board SHALL show a dismissible quick-essential-setup dialog (closeable — browsing stays free) stating the config must be set before dependent actions, with a direct project_dir input, AND a persistent amber '!' header indicator next to Settings (click → the config to fill) while incomplete. The wizard's copy SHALL state the same, keeping min-set + skip.

#### Scenario: A partial-config instance is guided on the board

- **WHEN** kanbyte.env exists but project_dir is unset (the migrated/dev-instance shape — the first-start redirect never fires) and the board loads
- **THEN** a dismissible quick-essential-setup dialog appears: it states project_dir must be set before dependent actions can be used and offers a direct input to set it (one `PUT /api/settings/project_dir`)

#### Scenario: Setting project_dir in the dialog saves it

- **WHEN** the user enters a valid absolute path in the dialog and confirms
- **THEN** `PUT /api/settings/project_dir` fires, the value lands in kanbyte.env, and the dialog resolves (the guidance is satisfied)

#### Scenario: The amber indicator warns while essential config is incomplete

- **WHEN** `project_dir` is unset (essential config incomplete)
- **THEN** a persistent amber '!' warning indicator renders in the header next to Settings (the design-system warning token); clicking it takes the user to the config that needs filling (the Agent runtime section); the indicator disappears once `project_dir` is set

#### Scenario: Closing the dialog never hard-gates

- **WHEN** the user closes the guidance dialog
- **THEN** the board stays fully viewable and usable (browsing free — never forces a route); the dismissal persists (mechanism the builder's call — it does not re-nag on every reload); the config-DEPENDENT actions (ticket creation, dependent saves, agent spawn) still block with sign-posting until `project_dir` is set

#### Scenario: The wizard copy states the dependency

- **WHEN** the /setup wizard renders (a fresh install)
- **THEN** its copy states that essential config (project_dir) must be set before dependent actions can be used and that the board stays viewable — while keeping the min-set collection + skip (behaviour unchanged)
