// Chromium and authenticated Seiya HTTP; Ollama is a local synthetic stream.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const { bootstrap, pageUrl, release } = JSON.parse(fs.readFileSync(0,'utf8'));

(async () => {
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM_EXECUTABLE});
  try {
    const page = await browser.newPage();
    const writes = [], errors = [];
    page.on('request', request => {
      if (request.method() === 'POST') writes.push(request.postDataJSON());
    });
    page.on('pageerror', error => errors.push(error.message));
    await page.goto(bootstrap);
    await page.goto(pageUrl);
    const prompt = page.getByLabel('Mensaje');
    const send = page.getByRole('button',{name:'Enviar'});
    await page.getByText('Ollama está listo.').waitFor();
    await page.locator('#chat').getByLabel('Modelo del chat').selectOption('gemma4:26b');
    assert.equal(await page.getByRole('button',{name:'Usar escritorio'}).count(),0);
    assert.equal(await send.isDisabled(),true);
    assert.equal(writes.length,0);
    await prompt.fill('hola');
    await send.click();
    await page.getByText('Hola',{exact:true}).waitFor();
    await page.getByText('Generando…').waitFor();
    assert.equal(await send.isVisible(),false);
    assert.equal(await page.getByRole('button',{name:'Detener respuesta'}).isEnabled(),true);
    assert.equal(await page.getByText('Respuesta completa.').count(),0);
    assert.equal(writes.length,1);
    assert.equal((await fetch(release,{method:'POST'})).status,204);
    await page.getByText('Hola mundo',{exact:true}).waitFor();
    await page.getByText('Respuesta completa.').waitFor();
    assert.equal(await prompt.inputValue(),'');
    assert.equal(await page.getByText('Never shown').count(),0);
    await page.locator('summary[aria-label="Acciones del chat"]').click();
    await page.getByRole('button',{name:'Nueva conversación'}).click();
    await page.locator('summary[aria-label="Acciones del chat"]').click();
    await prompt.fill('interrupt');
    await send.click();
    await page.getByText('Seiya · respuesta parcial, no guardada').waitFor();
    assert.equal(await prompt.inputValue(),'interrupt');
    assert.equal(writes.length,2);
    assert.deepEqual(errors,[]);
  } finally { await browser.close(); }
})().catch(error => {
  console.error(error.message.replaceAll(bootstrap,'[bootstrap]').replaceAll(pageUrl,'[page]'));
  process.exitCode = 1;
});
