# Design

## D1 — the pinned order

Left group, in order: (1) KanByte brand title (`h1`), (2) Live connection indicator (the SSE state span — dot + "Live"/"Reconnecting…"), (3) New Brief creation affordance (`NewBriefDialog` trigger), (4) tag filter (`TagFilter`: the All control + tag pills as they appear — "tabs" is the owner's word for the tag pills; rendering unchanged). Right cluster (`ml-auto`), in order: (5) theme toggle, (6) settings affordance (gear) — **furthest right**.

Implementation: move the Live span + `NewBriefDialog` out of the current right cluster into the left group after the brand; move the theme toggle + gear buttons into an `ml-auto` right cluster (theme first, gear last). The header keeps `flex flex-wrap items-center gap-4` — narrow viewports wrap, order preserved.

## D2 — pure repositioning

No control changes behavior: the theme toggle still writes `PUT /api/settings/theme` optimistically (lib/theme); the gear still visits `/settings`; New Brief still POSTs `/api/tickets`; TagFilter still applies the server-side tag query param; Live still reflects SSE state. All labels, `aria-label`/`aria-pressed`/`title`, and `data-testid`s (`open-settings`) are preserved verbatim — assistive technology and e2e selectors are unaffected. No component is split or merged; only JSX order and the cluster wrapper move.

## D3 — no spec supersession, no API delta

No existing requirement pinned the header order (the foundation board-ui spec covers tag filtering + card anatomy; add-settings-page's board-ui delta requires the settings affordance to exist, be keyboard-operable, and labelled — all still true, just right-aligned). The ADDED requirement states the order positively. No endpoints/scopes/events change: the parity matrix, E-gate coverage test, AGENT_API.md, and GLOSSARY are untouched. The click-through checklist gains a header-order note (the controls' rows keep their endpoint mappings).

## D4 — regression guard

One e2e assertion (board.spec.ts): the header's controls render in the pinned order (brand → Live → New Brief → tag filter → theme → gear), checked via DOM order (e.g. bounding-box x-position or element sequence within the header). Existing e2e tests are selector-based (button names, `data-testid`s) and position-independent — they stay green untouched.