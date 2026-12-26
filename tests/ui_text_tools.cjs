// Browser + real in-process HTTP backend; the native folder picker is substituted.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const { bootstrap, pageUrl } = JSON.parse(fs.readFileSync(0, 'utf8'));

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_EXECUTABLE });
  try {
    const page = await browser.newPage();
    const errors = [];
    const operations = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('request', request => {
      if (request.method() === 'POST') operations.push(request.postDataJSON().operation);
    });
    await page.goto(bootstrap);
    const shell = process.platform === 'darwin';
    const preview = shell ? 'preview_shell' : 'preview';
    await page.evaluate(shell => sessionStorage.setItem('seiya.text-draft.v1', JSON.stringify({
      path:'notas.md', text:'Borrador desde el chat',shell,expires:Date.now()+60000,
    })), shell);
    await page.goto(pageUrl);
    await page.getByRole('heading', { name: 'Crear un archivo de texto' }).waitFor();
    assert.deepEqual(operations, []);
    assert.equal(await page.getByLabel('Nombre del archivo').inputValue(), 'notas.md');
    assert.equal(await page.getByLabel('Contenido').inputValue(), 'Borrador desde el chat');
    assert.equal(await page.evaluate(() => sessionStorage.getItem('seiya.text-draft.v1')),null);
    await page.getByRole('button', { name: 'Elegir carpeta' }).click();
    await page.getByLabel('Nombre del archivo').fill('notas.md');
    const text = '<em>Se muestra literalmente</em>\nLínea dos: $(printf NO).';
    await page.getByLabel('Contenido').fill(text);

    await page.getByRole('button', { name: 'Revisar antes de guardar' }).click();
    await page.getByRole('heading', { name: 'Confirma el archivo' }).waitFor();
    assert.equal(await page.locator('#preview').textContent(), text);
    assert.equal(await page.locator('#preview em').count(), 0);
    assert.deepEqual(operations, ['select', preview]);
    await page.getByRole('button', { name: 'Cancelar propuesta' }).click();
    await page.locator('#review').waitFor({ state: 'hidden' });
    assert.equal(await page.getByLabel('Contenido').inputValue(), text);

    await page.getByRole('button', { name: 'Revisar antes de guardar' }).click();
    const save = page.getByRole('button', { name: shell ? 'Crear archivo con el shell' : 'Guardar archivo nuevo' });
    await save.click();
    await page.getByText('Archivo guardado: notas.md', { exact: true }).waitFor();

    await page.getByLabel('Contenido').fill('No debe sobrescribir el original');
    await page.getByRole('button', { name: 'Comparar con el archivo existente' }).click();
    await page.getByRole('heading', { name: 'Cambios propuestos' }).waitFor();
    const diff = await page.locator('#diff').textContent();
    assert.match(diff,/− <em>Se muestra literalmente<\/em>/);
    assert.match(diff,/\+ No debe sobrescribir el original/);
    assert.equal(await page.locator('#diff em').count(),0);
    await page.getByRole('button', { name: 'Revisar antes de guardar' }).click();
    await save.click();
    await page.getByText('El archivo ya existe. No se sobrescribió.', { exact: true }).waitFor();
    const editing = await page.getByRole('button',{name:'Revisar edición del archivo'}).isVisible();
    if (editing) {
      await page.getByRole('button',{name:'Revisar edición del archivo'}).click();
      await page.getByRole('button',{name:'Confirmar edición'}).click();
      await page.getByText(/Archivo guardado: notas\.md · Copia anterior:/).waitFor();
      await page.getByRole('button',{name:'Revisar cómo deshacer la última edición'}).click();
      await page.getByRole('button',{name:'Confirmar restauración'}).click();
      await page.getByText(/Archivo restaurado: notas\.md · Copia anterior:/).waitFor();
    }
    await page.getByRole('button', { name: 'Quitar selección' }).click();
    await page.getByText('Sin carpeta seleccionada.', { exact: true }).waitFor();
    const replacements = editing ? ['edit','confirm','undo','confirm'] : [];
    assert.deepEqual(operations, ['select', preview, 'cancel', preview, 'confirm', 'compare', preview, 'confirm', ...replacements, 'reset']);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error.message.replaceAll(bootstrap, '[bootstrap]').replaceAll(pageUrl, '[page]'));
  process.exitCode = 1;
});
