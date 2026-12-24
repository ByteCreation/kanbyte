# Spec Delta

## Purpose

Gives kanbyte one configuration home: a settings surface (board UI + parity API) where runtime configuration that is today scattered across env files, client storage, or absent entirely can be read, set, cleared, and audited — through the SAME doors for humans and agents.

## ADDED Requirements

### Requirement: Configuration page

The app SHALL provide a settings page reachable from the board, listing every configurable item in groups, each showing its effective value, its source (`db` / `env` / `default`), its validation rules, and how it takes effect. Secret-backed items SHALL be listed with a masked/absent value and an "edit via environment" note — never with their value.

#### Scenario: Reading the settings page

- **WHEN** the user opens the settings page
- **THEN** each configurable item shows its effective value, its source, and its take-effect semantics, and secret items show no value

#### Scenario: An item has no override

- **WHEN** a setting has no db override and no env value
- **THEN** the page shows the built-in default with source `default`

### Requirement: Settings override store and resolution order

Configurable settings SHALL persist as db overrides on the portable SQLite volume, and every consumer SHALL resolve a setting as db override → env value → built-in default. Environment values SHALL remain the floor and the portability contract; no host-specific path SHALL be baked in.

#### Scenario: Override wins over env

- **WHEN** an env value exists and the user sets a db override for the same key
- **THEN** consumers read the db override, and clearing the override restores the env value

#### Scenario: Fresh environment

- **WHEN** the app runs on a host with no db overrides
- **THEN** every setting resolves to its env value or built-in default, exactly as before this change

### Requirement: Settings changes are audited

Every set or clear of a setting SHALL append a `config_changed` event to the append-only event log carrying `{key, old_value, new_value, old_source, new_source}` with the request's actor channel. The event log SHALL never be edited or deleted for settings history.

#### Scenario: A human changes a setting

- **WHEN** the user sets `live_spawn` to true from the settings page
- **THEN** a `config_changed` event is logged with actor `human-UI` and the old/new values and sources

### Requirement: Settings parity API

Settings SHALL be readable and writable through parity endpoints — `GET /api/settings`, `PUT /api/settings/{key}`, `DELETE /api/settings/{key}` — behind the scoped-token middleware with new scopes `settings:read` / `settings:write`; no bearer token SHALL resolve to the `human-UI` channel with every scope. There SHALL be no human-only settings path. Unknown keys SHALL yield 404; invalid values SHALL yield 422.

#### Scenario: An agent changes a setting

- **WHEN** an Overseer-Agent token with `settings:write` PUTs a valid value
- **THEN** the override is stored, a `config_changed` event is logged with that agent's channel, and a subsequent GET reflects the new effective value

#### Scenario: Insufficient scope

- **WHEN** a token without `settings:write` PUTs a setting
- **THEN** the request is refused with 403 and no state change occurs

### Requirement: Secrets are never configurable through settings

Secret-backed credentials (e.g. `OPENCODE_PASSWORD`) SHALL NOT be read into the settings store, served by any endpoint, or writable through PUT/DELETE. The settings page SHALL list them (if listed at all) with no value and an "edit via environment" note.

#### Scenario: Attempting to write a secret key

- **WHEN** any actor PUTs to a secret-backed key
- **THEN** the request is refused (404) and no value is stored or logged

### Requirement: Page configuration is runtime-only

Every configurable item SHALL take effect live (read per use, no restart). Deployment-level values (bind address, published ports, app URL, app key, database/volume paths) SHALL be excluded from the settings surface and remain env-owned per DEPLOYMENT.md.

#### Scenario: A restart-required value is requested

- **WHEN** an actor looks for a deployment-level value (e.g. the published port) on the settings surface
- **THEN** it is absent from the registry, and the documented env procedure is the only path

### Requirement: Agents group is reserved for gap G4

The settings registry SHALL be group-extensible; the Agents group (gap G4 avatar source / agent-assignment defaults) is a reserved namespace (`agent.*`) with NO implemented items in this change — the identity data model it needs lands with the G4 change.

#### Scenario: Registry extension point

- **WHEN** the G4 change adds the agent-identity model
- **THEN** it registers `agent.*` items and a group on the same registry with no structural change to the settings surface