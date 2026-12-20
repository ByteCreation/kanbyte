import { defineConfig } from '@playwright/test';

// Build-plan A5: E2E harness only. E4/G4 add the `webServer` wiring (dev server +
// built assets) and replace the placeholder spec in e2e/ with real click-throughs.
// Browsers are installed on demand (`npx playwright install`) when E2E first runs:
// .npmrc keeps `ignore-scripts=true`, so @playwright/test never downloads them at install time.
export default defineConfig({
    testDir: './e2e',
    fullyParallel: true,
    retries: 0,
    reporter: [['list']],
    use: {
        baseURL: process.env.E2E_BASE_URL ?? 'http://127.0.0.1:8000',
        trace: 'on-first-retry',
    },
});