// SS4: inspect the installed app's setup UI via Playwright. Read-only.
// Cookie is supplied out of band; never logged or persisted here.
const { chromium } = require('/opt/homebrew/lib/node_modules/@playwright/mcp/node_modules/playwright-core');
const EXECUTABLE = process.env.CHROMIUM_EXECUTABLE;
const BASE = process.env.SEIYA_BASE;
const PREFIX = process.env.SEIYA_PREFIX;
const COOKIE = process.env.SEIYA_COOKIE;
if (!BASE || !PREFIX || !COOKIE) throw new Error('SEIYA_BASE, SEIYA_PREFIX and SEIYA_COOKIE required');

(async () => {
  const browser = await chromium.launch({
    headless: true,
    ...(EXECUTABLE ? { executablePath: EXECUTABLE } : {}),
  });
  const context = await browser.newContext();
  await context.addCookies([{
    name: 'seiya_access',
    value: COOKIE,
    domain: '127.0.0.1',
    path: `/app/${PREFIX}/`,
    httpOnly: true,
    sameSite: 'Strict',
  }]);
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  const response = await page.goto(`${BASE}/app/${PREFIX}/`, { waitUntil: 'domcontentloaded' });
  if (!response.ok()) throw new Error('navigation failed: ' + response.status());
  await page.waitForSelector('#setupForm', { state: 'attached', timeout: 10000 });

  const report = {};
  report.title = await page.title();
  report.runtimeStatus = (await page.locator('#runtimeStatus').textContent().catch(() => '')) || '';
  report.ollamaManagerExists = await page.locator('#ollamaManager').count();
  report.ollamaManagerHidden = await page.locator('#ollamaManager').isHidden().catch(() => null);
  report.managerSummary = (await page.locator('#ollamaManager .setup-caption').textContent().catch(() => '')) || '';
  report.setupDetectExists = await page.locator('#setupDetect').count();
  report.imageState = (await page.locator('#setupImageState').textContent().catch(() => '')) || '';

  const probe = await page.evaluate(async () => {
    const out = { cookies: document.cookie ? document.cookie.length : 'none' };
    for (const p of ['api/status', 'api/image-assets/state', 'api/recovery/status']) {
      // Setup endpoints are mounted under this session's prefix.
      const url = new URL(p, location.href).href;
      try {
        const r = await fetch(url, { credentials: 'same-origin', cache: 'no-store' });
        out[p] = { status: r.status, body: (await r.text()).slice(0, 500) };
      } catch (e) { out[p] = { error: String(e) }; }
    }
    return out;
  });
  report.probe = probe;
  report.errors = errors;
  console.log(JSON.stringify(report, null, 2));
  await browser.close();
})().catch(e => { console.error(e); process.exit(1); });
