// Browser regression for the real rendered setup HTML, with mocked APIs.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const html = fs.readFileSync(0, 'utf8');
const base = 'http://127.0.0.1:8015';
const home = `${base}/app/${'a'.repeat(32)}/`;
const chat = `${base}/session/${'b'.repeat(64)}`;
const reason = 'Otro proceso está usando el motor local de Seiya.';

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_EXECUTABLE });
  try {
    for (const initial of ['starting', 'blocked', 'quarantined', 'reviewed']) {
      const page = await browser.newPage();
      const errors = [];
      page.on('pageerror', e => errors.push(e.message));
      let phase = ['quarantined', 'reviewed'].includes(initial) ? 'blocked' : initial;
      let pending = ['quarantined', 'reviewed'].includes(initial);
      let retries = 0, enters = 0, reviews = 0;
      await page.route('**/*', async route => {
        const url = route.request().url();
        const json = body => route.fulfill({ json: body });
        if (url === home) return route.fulfill({ contentType: 'text/html', body: html });
        if (url === chat) return route.fulfill({ contentType: 'text/html', body: '<h1>Chat simulado</h1>' });
        if (url === home + 'api/status') return json({
          phase, restored_host: true, model_manager_supported: true,
          runtime_available: true, platform: 'macos'
        });
        if (url === home + 'api/detect') return json({
          baseline: [], draft: { roles: { brain: 'gemma4:e2b-mlx', image: '', workers: [] } }
        });
        if (url === home + 'api/recovery/status') return json({ blocked: pending });
        if (url === home + 'api/recovery/recheck' && route.request().method() === 'POST') {
          reviews++;
          if (initial === 'reviewed') {
            pending = false;
            return json({ state: 'archived' });
          }
          return json({ state: 'restart_mac' });
        }
        if (url === home + 'api/diagnosis') return json({
          blocked: true, retryable: !pending, reason, error: pending ? 'cleanup_unconfirmed' : 'shared_lease_busy'
        });
        if (url === home + 'api/startup/retry' && route.request().method() === 'POST') {
          retries++;
          phase = 'running';
          return json({ phase: 'starting' });
        }
        if (url === home + 'api/enter' && route.request().method() === 'POST') {
          enters++;
          return json({ url: chat });
        }
        if (url === home + 'api/image-assets/state') return json({ ready: true });
        await route.abort();
      });
      await page.goto(home);
      assert.equal(await page.locator('#send').isDisabled(), true);
      if (initial === 'starting') {
        await page.locator('#welcome').getByText('Preparando el chat…').waitFor();
        phase = 'running';
      } else {
        await page.locator('#welcome').getByText(reason, { exact: false }).waitFor();
        assert.match(await page.locator('#welcome [role=status]').textContent(), /Tu perfil está guardado/);
        assert.equal(await page.getByText('shared_lease_busy', { exact: true }).count(), 0);
        if (initial === 'quarantined' || initial === 'reviewed') {
          await page.locator('#welcome').getByRole('button', { name: 'Comprobar de nuevo' }).click();
          await page.locator('#welcome').getByText(initial === 'reviewed' ?
            'Cierre revisado' : 'Reinicia el Mac.', { exact: false }).waitFor();
          assert.equal(reviews, 1);
          assert.equal(retries, 0);
          assert.equal(enters, 0);
          if (initial === 'quarantined') assert.equal(await page.locator('#setupRetryStart').isHidden(), true);
        }
        if (initial !== 'quarantined') {
          await page.locator('#welcome').getByRole('button', { name: 'Reintentar arranque' }).click();
        }
      }
      if (initial !== 'quarantined') {
        await page.getByRole('heading', { name: 'Chat simulado' }).waitFor();
        assert.equal(retries, initial === 'starting' ? 0 : 1);
        assert.equal(enters, 1);
      }
      assert.deepEqual(errors, []);
      await page.close();
    }
    console.log('SS4 Playwright: apertura automática, aviso visible, reintento y guarda (APIs simuladas).');
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
