# Spec Delta

## ADDED Requirements

### Requirement: Design-token conformance — audit remediation

Every coloured surface SHALL consume the semantic tokens: the Inertia progress bar rides the primary token (no hardcoded hex); Badge tones ride the success/warning token tints (neutral/muted stay zinc); the filter-match highlight + setup warning banners ride the warning tokens; micro-meta type stays on the recorded scale. The recorded BrandLogo ink exception stands. No `dark:` pairs on token colours, no raw palette classes, no one-off hex outside the token block.

#### Scenario: The progress bar rides the primary token

- **WHEN** an Inertia page transition shows its progress bar
- **THEN** its colour is the primary token's value in BOTH themes (no hardcoded hex in app.tsx) — the status indicator rides the system palette (H1)

#### Scenario: Badge tones consume the semantic tints

- **WHEN** a success or warning badge renders
- **THEN** its tint comes from the success/warning token family (explicit in both themes); the badge taxonomy (tones, treatment, testids) is unchanged, and neutral/muted stay the zinc base

#### Scenario: Highlights and warning banners ride the warning tokens

- **WHEN** the settings filter matches a row or the setup wizard shows a warning
- **THEN** the highlight/banner colours come from the warning tokens (no raw amber palette classes, no `dark:` pairs); every testid and e2e pin survives

#### Scenario: Micro-typography stays on the recorded scale

- **WHEN** micro-meta text renders
- **THEN** its size is on the recorded type scale (the `text-[10px]`/`text-[11px]` floor recorded in app.css); off-scale sizes normalize (the 9px avatar override → 10px)
