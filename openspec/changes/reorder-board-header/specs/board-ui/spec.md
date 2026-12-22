# Spec Delta

## Purpose

Pins the board's top menu bar order: brand, Live, New Brief, tag filter on the left; theme toggle and settings (furthest right) right-aligned — a pure repositioning with no behavior or API change.

## ADDED Requirements

### Requirement: Board header control order

The board header SHALL lay out its controls left to right: the KanByte brand title, the Live connection indicator, the New Brief creation affordance, and the tag filter (the All control plus the tag tabs as they appear). The theme toggle and the settings affordance SHALL be right-aligned, with the settings affordance at the furthest-right position. Repositioning SHALL NOT change any control's behavior, endpoint wiring, or assistive-technology labels.

#### Scenario: Header renders in the pinned order

- **WHEN** the board header renders
- **THEN** the controls appear in order — brand, Live, New Brief, tag filter, then right-aligned theme toggle and settings (furthest right)

#### Scenario: Narrow viewport wraps without reordering

- **WHEN** the viewport is too narrow for one row
- **THEN** the controls wrap while preserving the pinned order

#### Scenario: Controls behave exactly as before

- **WHEN** a header control is activated after the reorder
- **THEN** it performs its pre-existing action through its pre-existing endpoint, with its labels and test ids unchanged