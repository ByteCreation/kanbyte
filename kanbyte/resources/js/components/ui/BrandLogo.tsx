// The BrandLogo primitive (normalize-brand-name-and-add-logo §9 / design.md
// D9, owner directive 2026-12-29): the FULL wordmark — "Kan" weight 700 +
// "byte" weight 300, single ink, NO monogram, NO accent bar — as INLINE SVG
// with the Inter outlines baked in (font-independent, no webfont at runtime;
// same outlined approach as public/favicon.svg). Source: Inter (Rasmus
// Andersson, OFL 1.1), google/fonts variable TTF instanced wght 700/300 at
// the DEFAULT optical size (opsz 14 — the cut the approved sign-off render
// uses; the word's width/cap ratio pins it), with the sign-off mock's
// -0.025em letter-spacing baked into the pen positions.
//
// INK PLUMBING (D9 recorded decision): no ink token exists in app.css
// (--kb-primary is the accent, not the ink), so the approved logo hexes are
// baked here as Tailwind arbitrary values driving `currentColor`: light
// #191C1F / dark #E8E6E1 via the app's .dark toggle — inline SVG in the DOM
// follows the APP theme (the one thing the favicon's embedded
// prefers-color-scheme cannot do; reviewer note N3).
//
// ACCESSIBILITY (recorded choice): the svg is aria-hidden and the h1 carries
// an sr-only "Kanbyte" span (D9's second option) — the heading keeps its
// level-1 semantics AND its accessible name "Kanbyte" for screen readers,
// AND the h1's TEXT CONTENT stays "Kanbyte" so every text-content pin
// survives untouched (settings.spec.ts:46 heading name; board.spec.ts:188-195;
// design-system.spec.ts:171; history-sse.spec.ts:39's hasText locator). The
// svg-only aria-label variant was tried and broke history-sse.spec.ts:39
// (hasText reads text content) — no pin is edited under §9.3.
//
// Sizing: the h1 carries the text-lg rhythm; the mark renders at 18px
// (cap ≈ 14px — the old wordmark's cap height), width auto from the locked
// aspect (viewBox 3.6902 x 0.9355 em).
import { router } from '@inertiajs/react';

import { FOCUS_RING } from './Button';

export function BrandLogo() {
    return (
        <>
            <svg
                viewBox="0 0 3.6902 0.9355"
                aria-hidden="true"
                className="block h-[18px] w-auto text-[#191C1F] dark:text-[#E8E6E1]"
            >
                <path
                    fill="currentColor"
                    d="M0.1101 0.563V0.4273Q0.1324 0.3868 0.154 0.3525Q0.1757 0.3182 0.2014 0.2839Q0.2272 0.2497 0.2606 0.209L0.4386 0H0.6208L0.3137 0.3554L0.3014 0.351ZM0 0.7275V0H0.1492V0.1989L0.1464 0.3841L0.1492 0.457V0.7275ZM0.4524 0.7275 0.2366 0.3993 0.3306 0.2881 0.6284 0.7275Z M0.8434 0.7381Q0.7914 0.7381 0.7502 0.7198Q0.7091 0.7014 0.6855 0.6652Q0.6619 0.6289 0.6619 0.5749Q0.6619 0.5291 0.6786 0.4985Q0.6953 0.4679 0.7243 0.4492Q0.7534 0.4305 0.7903 0.4207Q0.8272 0.411 0.8677 0.4071Q0.915 0.4024 0.944 0.3982Q0.973 0.394 0.9866 0.385Q1.0002 0.376 1.0002 0.3584V0.356Q1.0002 0.3326 0.9903 0.3164Q0.9803 0.3003 0.9613 0.2917Q0.9422 0.2831 0.9144 0.2831Q0.8864 0.2831 0.8654 0.2916Q0.8445 0.3001 0.8311 0.3143Q0.8177 0.3285 0.8118 0.3463L0.6775 0.324Q0.6914 0.2763 0.7241 0.2431Q0.7569 0.2098 0.8055 0.1923Q0.8542 0.1748 0.9149 0.1748Q0.9588 0.1748 1.0003 0.1852Q1.0418 0.1956 1.0748 0.2178Q1.1078 0.24 1.1272 0.2751Q1.1466 0.3103 1.1466 0.36V0.7275H1.0077V0.6517H1.0029Q0.9897 0.6771 0.9677 0.6966Q0.9458 0.7161 0.9149 0.7271Q0.884 0.7381 0.8434 0.7381ZM0.8847 0.6354Q0.9193 0.6354 0.9455 0.6217Q0.9716 0.6079 0.9864 0.5845Q1.0013 0.5611 1.0013 0.5324V0.4733Q0.9946 0.4778 0.9815 0.4818Q0.9684 0.4857 0.9524 0.4888Q0.9363 0.4919 0.9206 0.4942Q0.905 0.4965 0.8928 0.4982Q0.8658 0.5019 0.8453 0.5106Q0.8249 0.5193 0.8135 0.534Q0.8022 0.5486 0.8022 0.5706Q0.8022 0.5918 0.8129 0.6062Q0.8236 0.6207 0.8421 0.628Q0.8607 0.6354 0.8847 0.6354Z M1.3929 0.4115V0.7275H1.2464V0.1816H1.3847L1.387 0.3179H1.3783Q1.3997 0.2496 1.4435 0.2122Q1.4873 0.1748 1.5564 0.1748Q1.6132 0.1748 1.6553 0.1995Q1.6975 0.2242 1.7208 0.2702Q1.7441 0.3163 1.7441 0.3803V0.7275H1.5977V0.4058Q1.5977 0.355 1.5715 0.3261Q1.5452 0.2971 1.4989 0.2971Q1.468 0.2971 1.444 0.3107Q1.42 0.3242 1.4065 0.3497Q1.3929 0.3751 1.3929 0.4115Z"
                />
                <path
                    fill="currentColor"
                    d="M2.1045 0.7393Q2.0554 0.7393 2.022 0.7214Q1.9887 0.7035 1.9683 0.6772Q1.948 0.6509 1.9369 0.6257H1.9294V0.7275H1.8653V0H1.9314V0.2865H1.9369Q1.9478 0.2616 1.9679 0.2357Q1.988 0.2098 2.0211 0.1921Q2.0542 0.1745 2.1042 0.1745Q2.1711 0.1745 2.2215 0.2096Q2.2719 0.2448 2.3002 0.3083Q2.3285 0.3717 2.3285 0.4561Q2.3285 0.5409 2.3004 0.6046Q2.2723 0.6683 2.222 0.7038Q2.1716 0.7393 2.1045 0.7393ZM2.0957 0.6794Q2.1491 0.6794 2.1861 0.6495Q2.223 0.6196 2.2422 0.5688Q2.2614 0.5181 2.2614 0.4554Q2.2614 0.3931 2.2424 0.343Q2.2234 0.293 2.1864 0.2637Q2.1495 0.2344 2.0957 0.2344Q2.043 0.2344 2.0061 0.2627Q1.9693 0.291 1.95 0.3407Q1.9307 0.3905 1.9307 0.4554Q1.9307 0.5203 1.9501 0.571Q1.9694 0.6216 2.0065 0.6505Q2.0435 0.6794 2.0957 0.6794Z M2.4261 0.9242 2.444 0.8669 2.4518 0.8691Q2.4809 0.8781 2.5048 0.8743Q2.5288 0.8704 2.5476 0.8505Q2.5665 0.8306 2.5802 0.7915L2.6018 0.7318L2.3925 0.1816H2.4648L2.5906 0.5247Q2.608 0.5716 2.621 0.6178Q2.6341 0.6641 2.6479 0.7083H2.6245Q2.6386 0.6641 2.6519 0.6177Q2.6651 0.5713 2.6822 0.5247L2.809 0.1816H2.8808L2.6383 0.8164Q2.6228 0.8568 2.6013 0.8832Q2.5799 0.9097 2.5519 0.9226Q2.5239 0.9355 2.4892 0.9355Q2.469 0.9355 2.4524 0.9321Q2.4358 0.9287 2.4261 0.9242Z M3.1581 0.1816V0.2393H2.898V0.1816ZM2.9793 0.0518H3.0454V0.5985Q3.0454 0.6392 3.0636 0.6581Q3.0817 0.6771 3.1188 0.6735Q3.1257 0.6732 3.1358 0.6715Q3.1458 0.6698 3.1543 0.6681L3.1681 0.7249Q3.1576 0.7285 3.1445 0.7306Q3.1314 0.7326 3.1185 0.7329Q3.0531 0.7373 3.0162 0.7019Q2.9793 0.6665 2.9793 0.603Z M3.4679 0.7393Q3.3914 0.7393 3.3353 0.7034Q3.2792 0.6675 3.2487 0.6041Q3.2182 0.5407 3.2182 0.458Q3.2182 0.3753 3.2483 0.3114Q3.2784 0.2474 3.3324 0.2109Q3.3865 0.1745 3.4574 0.1745Q3.5024 0.1745 3.544 0.1908Q3.5857 0.2072 3.6187 0.2406Q3.6518 0.2741 3.671 0.3252Q3.6902 0.3763 3.6902 0.446V0.4746H3.2618V0.4176H3.6545L3.6239 0.4391Q3.6239 0.3805 3.604 0.3341Q3.5841 0.2876 3.5469 0.2608Q3.5097 0.2341 3.4574 0.2341Q3.4058 0.2341 3.3669 0.2613Q3.328 0.2886 3.3065 0.3336Q3.2849 0.3786 3.2849 0.4323V0.4661Q3.2849 0.5304 3.3073 0.5785Q3.3297 0.6266 3.3709 0.6532Q3.4122 0.6797 3.4682 0.6797Q3.5066 0.6797 3.5356 0.6676Q3.5645 0.6554 3.5842 0.6351Q3.6039 0.6147 3.614 0.5908L3.6768 0.6107Q3.6643 0.6449 3.6361 0.6742Q3.6078 0.7035 3.5654 0.7214Q3.523 0.7393 3.4679 0.7393Z"
                />
            </svg>
            <span className="sr-only">Kanbyte</span>
        </>
    );
}

// The brand-mark NAV (normalize-brand-name-and-add-logo §10 / design.md D10,
// owner feedback 2026-12-30): the wordmark becomes the homepage's nav — click
// → homepage `/`; ALREADY on the homepage → a DATA REFETCH (router.reload() —
// the RECORDED choice: the Inertia idiom the codebase already uses for the
// post-create refresh, NOT a full browser reload). The generic rule (if on `/`,
// refresh; else navigate home) lives HERE so BOTH brand surfaces (Board +
// Settings) share ONE behavior.
//
// MECHANISM (builder's call, D10): an `<a href="/">` INSIDE the existing h1 —
// the heading level + the sr-only "Kanbyte" accessible name survive (the
// link's accessible name is its text content, naturally "Kanbyte"; the h1's
// text content is untouched — every text-content pin holds); the href stays
// the no-JS / middle-click / open-in-new-tab fallback; onClick preventDefault
// keeps the SPA behavior (the refresh is a data refetch, not a document
// reload). The four e2e pins pass UNEDITED (§9.3 — the svg-only aria-label
// variant's history-sse.spec.ts:39 breakage is the cautionary precedent).
// Dark-mode correct (the wordmark's ink follows the app theme); the focus
// ring is the system token (the mark gains a tab stop — keyboard-operable).
export function BrandMarkNav() {
    return (
        <a
            href="/"
            onClick={(event) => {
                event.preventDefault();
                if (window.location.pathname === '/') {
                    router.reload();
                } else {
                    router.visit('/');
                }
            }}
            className={`inline-block rounded ${FOCUS_RING}`}
        >
            <BrandLogo />
        </a>
    );
}
