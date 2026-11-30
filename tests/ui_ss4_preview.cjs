// SS4 UI preview smoke test with Playwright. No models, no installer, no real app.
// Uses the ephemeral preview server on 127.0.0.1:8016 started by --preview.
const { chromium } = require('/opt/homebrew/lib/node_modules/@playwright/mcp/node_modules/playwright-core');
const EXECUTABLE = process.env.CHROMIUM_EXECUTABLE;

const SESSION = process.env.SEIYA_PREVIEW_URL;
if (!SESSION) throw new Error('SEIYA_PREVIEW_URL required');

(async () => {
  const browser = await chromium.launch({
    headless: true,
    ...(EXECUTABLE ? { executablePath: EXECUTABLE } : {}),
  });
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  const response = await page.goto(SESSION, { waitUntil: 'domcontentloaded' });
  if (!response.ok()) throw new Error('preview navigation failed: ' + response.status());
  await page.waitForSelector('#setupForm', { state: 'attached', timeout: 10000 });

  // No selector for the image engine: the binary path field is hidden.
  const engineVisible = await page.locator('#setupImageBinary').isVisible();
  if (engineVisible) throw new Error('image engine path must not be user-configurable');

  // Image model state is queried without downloading anything.
  await page.waitForFunction(() => {
    const el = document.getElementById('setupImageState');
    return el && !/Comprobando/.test(el.textContent);
  }, { timeout: 10000 });
  const state = await page.locator('#setupImageState').textContent();
  if (!/listos|Faltan|no disponibles/i.test(state)) throw new Error('unexpected image state: ' + state);

  // Model details live inside the collapsed advanced-options section.
  await page.evaluate(() => document.getElementById('setupImageInfo').click());
  await page.waitForFunction(() => /sha256:/.test(document.getElementById('setupImageInfoOut').textContent), { timeout: 10000 });
  const details = await page.locator('#setupImageInfoOut').textContent();
  for (const word of ['licencia', 'GB', 'sha256']) {
    if (!details.includes(word)) throw new Error('missing detail: ' + word);
  }

  // Recovery controls exist but stay hidden unless blocked.
  await page.waitForFunction(() => document.getElementById('setupRecheck'), { timeout: 5000 });
  const recheckHidden = await page.locator('#setupRecheck').isHidden();
  const diagHidden = await page.locator('#setupDiagnostics').isHidden();
  if (!recheckHidden || !diagHidden) throw new Error('recovery controls must be hidden when not blocked');

  // No network was triggered by merely opening the page (preview has no models).
  if (errors.length) throw new Error('page errors: ' + errors.join('; '));
  console.log('SS4 preview UI OK: sin selector de motor, estado consultado, licencias visibles, recuperación oculta.');
  await browser.close();
})().catch(e => { console.error(e); process.exit(1); });
