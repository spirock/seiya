// SS4: inspect the real desktop adapter on the persistent test session (8016).
// Uses seiya_test_access cookie from disk; never logs it.
const { chromium } = require('/opt/homebrew/lib/node_modules/@playwright/mcp/node_modules/playwright-core');
const fs = require('fs');
const os = require('os');
const path = require('path');
const EXECUTABLE = process.env.CHROMIUM_EXECUTABLE;
const KEY = fs.readFileSync(path.join(os.homedir(), 'Library/Application Support/Seiya/test-chat-8016.key'), 'utf8').trim();
const BASE = 'http://localhost:8016';

(async () => {
  const browser = await chromium.launch({
    headless: true,
    ...(EXECUTABLE ? { executablePath: EXECUTABLE } : {}),
  });
  const context = await browser.newContext();
  await context.addCookies([{
    name: 'seiya_test_access',
    value: KEY,
    domain: '127.0.0.1',
    path: '/app/',
    httpOnly: true,
    sameSite: 'Strict',
  }]);
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  const response = await page.goto(`${BASE}/app/`, { waitUntil: 'domcontentloaded' });
  if (!response.ok()) throw new Error('navigation failed: ' + response.status());
  await page.waitForSelector('#setupForm', { state: 'attached', timeout: 10000 });

  const report = {};
  report.title = await page.title();
  report.runtimeStatus = (await page.locator('#runtimeStatus').textContent().catch(() => '')) || '';
  report.ollamaManagerExists = await page.locator('#ollamaManager').count();
  report.ollamaManagerHidden = await page.locator('#ollamaManager').isHidden().catch(() => null);
  report.managerCaption = (await page.locator('#ollamaManager .setup-caption').textContent().catch(() => '')) || '';
  report.engineState = (await page.locator('#setupEngineState').textContent().catch(() => '')) || '';
  report.imageState = (await page.locator('#setupImageState').textContent().catch(() => '')) || '';

  // Detect refreshes platform/adapter state via /api/status.
  if (await page.locator('#setupDetect').isVisible()) {
    await page.evaluate(() => document.getElementById('setupDetect').click());
    await page.waitForTimeout(2000);
  }
  report.ollamaManagerHiddenAfterDetect = await page.locator('#ollamaManager').isHidden().catch(() => null);
  report.platformText = (await page.locator('#setupPlatform').textContent().catch(() => '')) || '';
  report.message = (await page.locator('#setupMessage').textContent().catch(() => '')) || '';

  const probe = await page.evaluate(async () => {
    const out = {};
    for (const p of ['api/status', 'api/image-assets/state', 'api/recovery/status', 'api/models']) {
      try {
        const r = await fetch(new URL(p, location.href).href, { credentials: 'same-origin', cache: 'no-store' });
        out[p] = { status: r.status, body: (await r.text()).slice(0, 600) };
      } catch (e) { out[p] = { error: String(e) }; }
    }
    return out;
  });
  report.probe = probe;
  report.errors = errors;
  console.log(JSON.stringify(report, null, 2));
  await browser.close();
})().catch(e => { console.error(e); process.exit(1); });
