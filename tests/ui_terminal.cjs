// Real browser/WebSocket/PTY, temporary directory and a shell without personal startup files.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const { bootstrap, pageUrl, directory } = JSON.parse(fs.readFileSync(0,'utf8'));

function handshake(url, origin, cookie = '') {
  const target = new URL(url);
  target.protocol = 'http:';
  return new Promise((resolve,reject) => {
    const request = http.get(target,{headers:{
      Origin:origin, Cookie:cookie, Connection:'Upgrade', Upgrade:'websocket',
      'Sec-WebSocket-Key':'dGhlIHNhbXBsZSBub25jZQ==','Sec-WebSocket-Version':'13',
    }}, response => { response.resume(); resolve(response.statusCode); });
    request.on('upgrade', (_response, socket) => { socket.destroy(); resolve(101); });
    request.on('error',reject);
  });
}

(async () => {
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM_EXECUTABLE});
  try {
    const page = await browser.newPage();
    const consoleErrors = [];
    page.on('pageerror', error => consoleErrors.push(error.message));
    let output = '', socketUrl;
    page.on('websocket', socket => {
      socketUrl = socket.url();
      socket.on('framereceived', ({payload}) => { if (Buffer.isBuffer(payload)) output += payload.toString('utf8'); });
    });
    await page.goto(bootstrap);
    assert.equal(page.url(),pageUrl);
    assert.equal(await page.getByRole('region',{name:'Terminal del proyecto'}).isVisible(),false);
    await page.getByRole('button',{name:'Elegir workspace',exact:true}).click();
    await page.getByRole('button',{name:`Workspace: ${fs.realpathSync(directory)}`,exact:true}).waitFor();
    const actions = page.locator('summary[aria-label="Acciones del chat"]');
    await actions.click();
    const [opened] = await Promise.all([
      page.waitForRequest(request => request.method()==='POST' && request.url().endsWith('/api/tools/text')),
      page.getByRole('button',{name:'Terminal',exact:true}).click(),
    ]);
    assert.equal(opened.postDataJSON().operation,'terminal_project');
    assert.equal(typeof opened.postDataJSON().workspace,'string');
    const terminal = page.getByRole('region',{name:'Terminal del proyecto'});
    await terminal.getByText(fs.realpathSync(directory),{exact:true}).waitFor();
    const screen = terminal.locator('.xterm-helper-textarea');
    await screen.focus();
    await page.keyboard.type("printf '%s\\n' $((10 + 5)); pwd", {delay:4});
    await page.keyboard.press('Enter');
    await page.waitForFunction(() => document.querySelector('.xterm-rows')?.textContent.includes('15'));
    assert.ok(output.includes(fs.realpathSync(directory)));
    await page.keyboard.type("printf '%s\\n' START$((1+2)); /bin/sleep 30", {delay:4});
    await page.keyboard.press('Enter');
    await page.waitForFunction(() => document.querySelector('.xterm-rows')?.textContent.includes('START3'));
    await page.keyboard.press('Control+c');
    await page.keyboard.type('exit 7', {delay:4});
    await page.keyboard.press('Enter');
    await terminal.getByText('La terminal terminó con código 7.',{exact:true}).waitFor({timeout:5000}).catch(async error => {
      throw new Error(`${error.message}\nEstado: ${await terminal.getByRole('status').textContent()}\nSalida: ${JSON.stringify(output)}`);
    });
    const origin = new URL(pageUrl).origin;
    const cookie = (await page.context().cookies()).map(({name,value})=>`${name}=${value}`).join('; ');
    assert.equal(await handshake(socketUrl,origin),401);
    assert.equal(await handshake(socketUrl,'https://foreign.invalid',cookie),403);
    assert.equal(await handshake(socketUrl,origin,cookie),409);
    await terminal.getByRole('button',{name:'Cerrar terminal'}).click();
    assert.equal(await terminal.isVisible(),false);
    assert.deepEqual(consoleErrors,[]);
  } finally { await browser.close(); }
})().catch(error => {
  console.error(error.message.replaceAll(bootstrap,'[bootstrap]').replaceAll(pageUrl,'[page]'));
  process.exitCode = 1;
});
