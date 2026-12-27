# Spec Delta

## MODIFIED Requirements

### Requirement: Destructive actions — one treatment, universal confirmation

Every destructive control SHALL share ONE destructive treatment (one red scale —
solid fill for the confirm act, a button-shaped danger treatment for labelled
triggers that keeps the red signal); all destructive buttons look the same. Every
destructive button SHALL open a warning dialog (what will be destroyed, no
in-app undo, Cancel) before acting; dismissing makes NO call and emits NO event.
The three historical confirmation forms (board red-X, Settings DestructiveConfirm,
AgentRemove inline) SHALL unify into the ONE ConfirmPopup pattern.

#### Scenario: Destructive buttons look the same

- **WHEN** any destructive control renders (red-X, Clear override, Restore
  default, Agent Remove)
- **THEN** it uses the one destructive treatment (the shared red scale — labelled
  triggers are button-shaped and keep the red signal), not one of the three
  historical variants

#### Scenario: Every destructive action confirms first

- **WHEN** the user activates any destructive button
- **THEN** a warning dialog states what will be destroyed + that kanbyte offers
  no in-app undo + offers Cancel; confirming fires the endpoint, and dismissing
  makes no call and emits no event