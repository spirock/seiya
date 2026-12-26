// Real rendered chat HTML with a synthetic browser transport; no runtime.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const html = fs.readFileSync(0, 'utf8');
const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=', 'base64');

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_EXECUTABLE });
  try {
    const page = await browser.newPage({ acceptDownloads: true });
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    let mode = 'offline', probes = 0, submits = 0, chatWrites = 0, artifacts = 0;
    const imageJobs = [];
    await page.route('**/*', route => {
      const path = new URL(route.request().url()).pathname;
      if (path.endsWith('/api/ollama/models')) return route.fulfill({ json:{models:['gemma4:12b','gemma4:26b']} });
      if (path === '/api/chat') chatWrites++;
      if (path === '/app/test/') return route.fulfill({ contentType: 'text/html', body: html });
      if (path === '/api/images/v1') {
        const frame = route.request().postDataJSON();
        if (frame.operation === 'open') return route.fulfill({ json: { session: 'a'.repeat(64) } });
        if (frame.operation === 'list') return route.fulfill({ json: { jobs: imageJobs } });
        if (frame.operation === 'artifact') {
          artifacts++;
          return route.fulfill({ contentType: 'image/png', headers: { 'content-length': String(png.length) }, body: png });
        }
        if (frame.operation === 'archived') return route.fulfill({ json: { jobs: [
          { job_id: 'cf531f48-07a1-4f20-a71b-e2384d857af5', phase: 'quarantined' }
        ] } });
        if (frame.operation === 'submit') {
          submits++;
          const job = { job_id: '98be2fa9-f3bc-4ab1-98d1-1b8431e12670', request_id: frame.request_id, phase: 'queued', artifact_available: false };
          imageJobs.push(job);
          return route.fulfill({ json: job });
        }
      }
      if (path !== '/health') return route.abort();
      probes++;
      if (mode === 'offline') return route.abort();
      if (mode === 'expired') return route.fulfill({ status: 401, json: {} });
      return route.fulfill({ json: {
        status: 'ok',
        images: { available: mode === 'ready', configured: mode === 'ready', volatile: false, weight_loading: 'mmap', archive_available: mode === 'ready' },
        runtime_status: {
          admission: mode === 'quarantined' ? 'blocked' : 'host_injected',
          managed_residency: mode === 'image' ? { role: 'image' } :
            mode === 'quarantined' ? { phase: 'quarantined' } : { phase: 'idle' }
        }
      }});
    });
    await page.goto('http://127.0.0.1:8015/app/test/');
    const brain = page.locator('#form summary[aria-label="Cerebro del chat"]');
    const actions = page.locator('#form summary[aria-label="Acciones del chat"]');
    if (await brain.count()) {
      await brain.click();
      const selected = page.getByRole('link',{name:'gemma4:12b',exact:true});
      await selected.waitFor();
      assert.match(await selected.getAttribute('href'), /\/ollama\/chat\?model=gemma4%3A12b$/);
      assert.equal(await selected.getAttribute('target'),'_blank');
      await actions.click();
    }
    assert.equal(await page.getByRole('button',{name:'Usar escritorio'}).count(),0);
    assert.equal(await page.getByRole('button',{name:'Volver al chat'}).count(),0);
    const status = page.locator('#runtimeStatus');
    await status.getByText('No se pudo comprobar el coordinador', { exact: false }).waitFor();
    await page.locator('#prompt').fill('Borrador sin enviar');
    mode = 'image';
    await status.getByText('ocupado por una imagen', { exact: false }).waitFor();
    mode = 'quarantined';
    await page.locator('#checkRuntime').click();
    await status.getByText('cierre pendiente de revisión', { exact: false }).waitFor();
    mode = 'expired';
    await page.locator('#checkRuntime').click();
    await status.getByText('No se pudo comprobar el coordinador', { exact: false }).waitFor();
    const afterExpiry = probes;
    await page.evaluate(() => dispatchEvent(new Event('online')));
    mode = 'ready';
    await page.locator('#checkRuntime').click();
    await status.getByText('Chat: disponible', { exact: false }).waitFor();
    assert.equal(probes, afterExpiry + 1);
    assert.equal(await page.locator('#prompt').inputValue(), 'Borrador sin enviar');
    assert.equal(submits, 0);
    await page.getByText('Modo de memoria: carga de pesos por mapeo.', { exact: false }).waitFor();
    const archive = page.getByRole('region', { name: 'Historial anterior de imágenes' });
    await archive.getByText('Finalización incierta', { exact: false }).waitFor();
    assert.equal(await archive.getByRole('button').count(), 0);
    await page.getByRole('button', { name: 'Crear imagen' }).click();
    await page.locator('#prompt').fill('Un cubo azul sobre fondo blanco');
    await page.locator('#send').click();
    await page.getByText('Solicitud de imagen registrada.', { exact: false }).waitFor();
    assert.equal(artifacts, 0);
    Object.assign(imageJobs[0], { phase: 'completed', artifact_available: true });
    const image = page.getByRole('img', { name: 'Imagen generada y validada por Seiya' });
    await image.waitFor();
    await page.waitForFunction(() => document.querySelector('img[alt="Imagen generada y validada por Seiya"]')?.naturalWidth > 0);
    const download = page.getByRole('link', { name: 'Descargar PNG' });
    assert.equal(await page.getByRole('button', { name: 'Ver imagen' }).count(), 0);
    assert.equal(await download.evaluate(el => getComputedStyle(el).position), 'absolute');
    const [downloaded] = await Promise.all([page.waitForEvent('download'), download.click()]);
    assert.equal(downloaded.suggestedFilename(), 'seiya-image.png');
    assert.equal(artifacts, 1);
    assert.equal(submits, 1);
    assert.equal(chatWrites, 0);
    assert.deepEqual(errors, []);
    console.log('Continuidad Playwright: corte, reconexión, imagen, cuarentena y autenticación sin reenvíos.');
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
