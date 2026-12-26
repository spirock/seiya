// Real browser and Seiya HTTP, synthetic Ollama. No model or installed app.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const { bootstrap, pageUrl, release, directory } = JSON.parse(fs.readFileSync(0,'utf8'));
const filename = `${fs.realpathSync(directory)}/Gemma.txt`;

(async () => {
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM_EXECUTABLE});
  try {
    const page = await browser.newPage();
    const posts = [];
    page.on('request', request => {
      if (request.method() === 'POST' && request.postDataJSON().operation!=='workspace_check') posts.push({path:new URL(request.url()).pathname, body:request.postDataJSON()});
    });
    await page.addInitScript(() => localStorage.setItem('seiya.gemma-trial.chats.v1','legacy-invalid'));
    await page.goto(bootstrap);
    await page.waitForFunction(()=>document.querySelector('#storageStatus')?.textContent.includes('guardado en SQLite'));
    await page.evaluate(async () => {
      const {revision}=await (await fetch('api/history/main')).json();
      const id = '659a9223-eabc-4d19-90bf-5afbf31f151d';
      const snapshot=JSON.stringify({
        version:1, activeId:id, chats:[{id,title:'Conversación anterior',draft:'Mi borrador',sources:{},messages:[
          {role:'user',content:'Crea `notas.md` con este resumen'},{role:'assistant',content:'Respuesta anterior'},
        ]}],
      });
      const result=await fetch('api/history/main',{method:'PUT',headers:{'Content-Type':'application/json'},body:JSON.stringify({revision,snapshot})});
      if(!result.ok)throw Error('fixture history');
    });
    await page.reload();
    assert.equal(page.url(),pageUrl);
    const model = page.locator('#form').getByLabel('Cerebro del chat');
    const prompt = page.getByLabel('Mensaje');
    const send = page.getByRole('button',{name:'Enviar'});
    await model.locator('option[value="gemma4:12b"]').waitFor({state:'attached'});
    assert.equal(await prompt.inputValue(),'Mi borrador');
    await page.locator('#history .message.assistant').filter({hasText:'Respuesta anterior'}).waitFor();
    await page.context().grantPermissions(['clipboard-read','clipboard-write'],{origin:new URL(pageUrl).origin});
    const previousAnswer = page.locator('#history .message.assistant').filter({hasText:'Respuesta anterior'});
    for (const position of ['arriba','abajo']) {
      await previousAnswer.getByRole('button',{name:`Copiar respuesta (${position})`}).click();
      assert.equal(await page.evaluate(() => navigator.clipboard.readText()),'Respuesta anterior');
    }
    assert.equal(posts.length,0);
    assert.equal(await send.isDisabled(),true);
    await page.route('**/tools/text', route => route.fulfill({ contentType:'text/html', body:'<p>Text editor fixture</p>' }));
    await Promise.all([page.waitForURL('**/tools/text'),page.getByRole('button',{name:'Revisar borrador de notas.md'}).click()]);
    assert.deepEqual(await page.evaluate(() => {
      const {path,text} = JSON.parse(sessionStorage.getItem('seiya.text-draft.v1'));
      sessionStorage.removeItem('seiya.text-draft.v1');
      return {path,text};
    }),{path:'notas.md',text:'Respuesta anterior'});
    await page.goBack();
    await page.unroute('**/tools/text');
    await model.locator('option[value="gemma4:12b"]').waitFor({state:'attached'});
    assert.equal(posts.length,0);
    await page.getByRole('button',{name:'Nueva conversación'}).filter({visible:true}).click();
    await model.selectOption('gemma4:12b');
    await prompt.fill(`Crea \`${filename}\` con el texto «hola mundo».`);
    await send.click();
    const proposal = page.getByRole('region',{name:'Propuesta de archivo: Gemma.txt'});
    await proposal.getByText('¿Quieres crear este archivo?',{exact:true}).waitFor();
    assert.equal(await prompt.inputValue(),'');
    await page.reload();
    await proposal.getByText(filename,{exact:true}).waitFor();
    assert.equal(await proposal.getByText('hola mundo',{exact:true}).count(),1);
    const choose = proposal.getByRole('button',{name:'Elegir workspace'});
    const confirm = proposal.getByRole('button',{name:'Crear archivo',exact:true});
    assert.equal(await confirm.isVisible(),false);
    await choose.click();
    await proposal.getByText('¿Confirmas que Seiya cree este archivo?',{exact:true}).waitFor({timeout:5000}).catch(async error => {
      throw new Error(`${error.message}\nEstado: ${await proposal.getByRole('status').textContent()}\nOperaciones: ${posts.map(post=>post.body.operation || 'chat').join(', ')}`);
    });
    assert.equal(fs.existsSync(filename),false);
    const workspaceLabel = `Workspace: ${fs.realpathSync(directory)}`;
    await page.getByRole('button',{name:workspaceLabel,exact:true}).waitFor();
    await confirm.click();
    const created = proposal.getByText(`Archivo creado: ${filename}`,{exact:true});
    await created.waitFor();
    assert.equal(fs.readFileSync(filename,'utf8'),'hola mundo');
    assert.equal(page.url(),pageUrl);
    await page.reload();
    await created.waitFor();
    await page.getByRole('button',{name:workspaceLabel,exact:true}).waitFor();
    assert.equal(await confirm.isVisible(),false);
    const panel = page.getByRole('region',{name:'Sesión de trabajo'});
    fs.mkdirSync(`${directory}/src`);
    fs.writeFileSync(`${directory}/src/main.rs`, 'fn main() {}\n');
    await panel.getByText('Orquestador: gemma4:12b',{exact:true}).waitFor();
    await panel.getByText('Modelos de apoyo',{exact:true}).click();
    await panel.getByRole('checkbox',{name:'gemma4:26b',exact:true}).check();
    await panel.getByRole('textbox',{name:'Objetivo de trabajo'}).fill('Prepara un esquema y revisa src/main.rs.');
    await panel.getByRole('button',{name:'Iniciar plan'}).click();
    const question = page.getByRole('form',{name:'Pregunta del plan'});
    await question.getByText(`¿Permites que gemma4:26b lea ${fs.realpathSync(directory)}/src/main.rs una vez?`,{exact:false}).waitFor();
    await panel.getByText('Preparar esquema · Completada',{exact:true}).waitFor();
    assert.deepEqual(posts.filter(post=>post.body.workflow).map(post=>post.body.workflow),['plan','work','review','work','review']);
    assert.equal(posts.some(post=>post.body.operation==='workspace_read'),false);
    await question.getByRole('button',{name:'Permitir lectura una vez'}).click();
    await panel.getByText('Plan completado.',{exact:true}).waitFor();
    await panel.getByText('Revisar notas · Completada',{exact:true}).waitFor();
    const work = posts.filter(post=>post.body.workflow==='work');
    assert.ok(work.every(post=>post.body.model==='gemma4:26b'));
    assert.equal(JSON.parse(work[1].body.messages[0].content).archivo_autorizado,undefined);
    assert.equal(JSON.parse(work[2].body.messages[0].content).archivo_autorizado.contenido,'fn main() {}\n');
    assert.equal(posts.filter(post=>post.body.operation==='workspace_read').length,1);
    assert.equal(await question.isVisible(),false);
    const cancelledFilename = `${fs.realpathSync(directory)}/Cancelar.txt`;
    await model.locator('option[value="gemma4:12b"]').waitFor({state:'attached'});
    await prompt.fill('Crea `Cancelar.txt` con el texto «hola mundo».');
    await send.click();
    const cancelled = page.getByRole('region',{name:'Propuesta de archivo: Cancelar.txt'});
    await cancelled.getByText('¿Confirmas que Seiya cree este archivo?',{exact:true}).waitFor();
    await cancelled.getByRole('button',{name:'Cancelar',exact:true}).click();
    await cancelled.getByText('Propuesta cancelada. No se creó el archivo.',{exact:true}).waitFor();
    assert.equal(fs.existsSync(cancelledFilename),false);
    await prompt.fill('puedes crear el init.sql para la bd en una carpeta dentro del workspace');
    await send.click();
    const sql = page.getByRole('region',{name:'Propuesta de archivo: database/init.sql'});
    await sql.getByText('¿Confirmas que Seiya cree este archivo?',{exact:true}).waitFor();
    assert.equal(fs.existsSync(`${directory}/database`),false);
    await sql.getByRole('button',{name:'Crear archivo',exact:true}).click();
    await sql.getByText(`Archivo creado: ${fs.realpathSync(directory)}/database/init.sql`,{exact:true}).waitFor();
    assert.equal(fs.readFileSync(`${directory}/database/init.sql`,'utf8'),'CREATE TABLE orders (id INTEGER PRIMARY KEY);\n');
    let codingRequest;
    await page.route('**/api/tools/text', route => {
      if(route.request().postDataJSON().operation==='workspace_check')return route.continue();
      codingRequest = route.request().postDataJSON();
      assert.equal(codingRequest.operation,'workspace_coding');
      return route.fulfill({json:{text:'Guardé un archivo que no existe.',tools:['read','edit'],files:['database/init.sql']}});
    });
    const coding = page.getByRole('button',{name:'OpenCode: leer y editar en el workspace',exact:true});
    await coding.click();
    assert.equal(await coding.getAttribute('aria-pressed'),'true');
    await prompt.fill('Edita database/init.sql y añade una columna de estado.');
    await send.click();
    const permission = page.getByRole('region',{name:'Permiso de escritura'});
    await permission.waitFor();
    assert.equal(codingRequest,undefined);
    await permission.getByRole('button',{name:'Permitir una vez',exact:true}).click();
    await page.getByText('Herramientas de OpenCode: read → edit.',{exact:false}).waitFor();
    assert.equal(codingRequest.model,'gemma4:12b');
    assert.equal(codingRequest.prompt,'Edita database/init.sql y añade una columna de estado.');
    assert.equal(typeof codingRequest.project,'string');
    assert.deepEqual(codingRequest.write,{target:'database/init.sql'});
    assert.equal(await page.getByText('Guardé un archivo que no existe.',{exact:true}).count(),0);
    await page.locator('.seiya-written-code summary').filter({hasText:'database/init.sql · Leer código actual'}).waitFor();
    await page.unroute('**/api/tools/text');
    const written = [];
    await page.route('**/api/tools/text', route => {
      if(route.request().postDataJSON().operation==='workspace_check')return route.continue();
      const {write} = route.request().postDataJSON();
      written.push(write.target);
      return route.fulfill({json:{text:'Archivo guardado.',tools:['write'],files:[write.target],
        previews:[{path:write.target,text:'<p>Guardado</p>',changes:[
          {kind:'removed',text:'Anterior\n'},{kind:'added',text:'<p>Guardado</p>'}
        ]}]}});
    });
    await prompt.fill('Crea index.html y style.css.');
    await send.click();
    await permission.getByRole('button',{name:'No permitir',exact:true}).click();
    await page.getByText('Permiso denegado. No se modificó ningún archivo.',{exact:false}).waitFor();
    assert.deepEqual(written,[]);
    await prompt.fill('Crea index.html y style.css.');
    await send.click();
    await permission.getByRole('button',{name:'Permitir siempre en este workspace',exact:true}).click();
    await panel.getByText('Guardar style.css · Completada',{exact:true}).waitFor();
    assert.deepEqual(written,['index.html','style.css']);
    await page.getByText('OpenCode · write × 2',{exact:true}).waitFor();
    const writtenPreview=page.locator('.seiya-written-code').filter({hasText:'index.html · Ver código guardado'}).first();
    await writtenPreview.locator('summary').click();
    await writtenPreview.locator('.seiya-line-removed').waitFor();
    assert.equal(await writtenPreview.locator('.seiya-line-removed').textContent(),'Anterior\n');
    assert.equal(await writtenPreview.locator('.seiya-line-added').textContent(),'<p>Guardado</p>');
    const icon=writtenPreview.getByRole('button',{name:'Copiar código de index.html'});
    assert.equal(await icon.locator('svg').count(),1);
    assert.equal(await icon.textContent(),'');
    await icon.click();
    assert.equal(await page.evaluate(()=>navigator.clipboard.readText()),'<p>Guardado</p>');
    await page.unroute('**/api/tools/text');
    await page.getByRole('button',{name:'Conversación anterior',exact:true}).click();
    await page.getByRole('button',{name:'Elegir workspace',exact:true}).waitFor();
    assert.deepEqual(posts.map(post=>post.body.operation).filter(Boolean),['workspace_select','preview_shell','confirm','workspace_read','preview_shell','confirm','workspace_coding','workspace_coding','workspace_coding']);
    assert.equal(posts[0].body.assistant_tools,true);
    assert.equal(posts[0].body.file_tool,true);
    posts.length=0;
    await page.route('**/api/tools/search', route => {
      assert.deepEqual(route.request().postDataJSON(), {query:'documentación oficial de Python',confirmed:true});
      return route.fulfill({ json:{provider:'DuckDuckGo',sources:[
        {url:'https://docs.python.org/',title:'Python',snippet:'<em>Extracto literal</em>'},
        {url:'javascript:alert(1)',title:'Enlace rechazado',snippet:'No se debe abrir'},
      ]} });
    });
    await page.locator('summary[aria-label="Acciones del chat"]').click();
    await page.getByRole('button',{name:'Buscar en Internet'}).click();
    const search = page.getByRole('region',{name:'Buscar en Internet'});
    await search.getByLabel('Consulta que se enviará a DuckDuckGo').fill('documentación oficial de Python');
    assert.equal(posts.length,0);
    await search.getByRole('button',{name:'Buscar en DuckDuckGo'}).click();
    await search.getByRole('link',{name:'Python',exact:true}).waitFor();
    assert.equal(await search.getByText('<em>Extracto literal</em>',{exact:true}).count(),1);
    assert.equal(await search.locator('em').count(),0);
    assert.equal(await search.getByRole('link').count(),1);
    await search.getByRole('button',{name:'Cerrar búsqueda'}).click();
    posts.length=0;
    for (const [tag, message] of [['gemma4:12b','primer turno'],['gemma4:26b','segundo turno'],['gemma4:26b','¿Cómo hago una imagen de un faro?']]) {
      await model.selectOption(tag);
      await prompt.fill(message);
      await send.click();
      await page.getByText(`${tag} está respondiendo…`,{exact:true}).waitFor();
      assert.equal(await model.isDisabled(),true);
      assert.equal(posts.at(-1).body.model,tag);
      assert.equal(posts.at(-1).body.messages.at(-1).content,message);
      assert.equal((await fetch(release,{method:'POST'})).status,204);
      await page.getByText('Respuesta completa.',{exact:true}).waitFor();
      assert.equal(page.url(),pageUrl);
    }
    assert.equal(posts[1].body.messages.length,5);
    assert.equal(posts.length,3);
    await prompt.fill('Quiero una imagen de un faro rojo con niebla.');
    await send.click();
    await page.getByText('Solicitud de imagen registrada.',{exact:false}).waitFor({timeout:3000}).catch(async error => {
      throw new Error(`${error.message}\nEstado: ${await page.locator('#status').textContent()}\nOperaciones: ${posts.map(post=>post.body.operation || 'chat').join(', ')}`);
    });
    await page.getByText('Generando imagen…',{exact:true}).waitFor();
    assert.equal(posts.filter(post=>post.path.endsWith('/api/ollama/chat')).length,3);
    assert.equal(posts.filter(post=>post.body.operation==='submit').length,1);
    assert.equal(await page.getByRole('button',{name:'Crear imagen',exact:true}).count(),0);
    assert.equal((await fetch(release,{method:'POST'})).status,204);
    const preview = page.getByRole('img',{name:'Imagen generada y validada por Seiya'});
    await preview.waitFor();
    await page.waitForFunction(() => document.querySelector('img[alt="Imagen generada y validada por Seiya"]')?.naturalWidth===512);
    const download = page.getByRole('link',{name:'Descargar PNG'});
    assert.equal(await download.evaluate(el=>getComputedStyle(el).position),'absolute');
    const [downloaded] = await Promise.all([page.waitForEvent('download'),download.click()]);
    assert.equal(downloaded.suggestedFilename(),'seiya-image.png');
    await page.reload();
    await page.waitForFunction(() => document.querySelector('[aria-label="Cerebro del chat"]').value==='gemma4:26b');
    assert.equal(await page.locator('#history .message.assistant').filter({hasText:'Hola mundo'}).count(),3);
    const inventory = '**/api/ollama/models';
    await page.route(inventory, route => route.fulfill({status:503}));
    await page.reload();
    await page.locator('#form').getByText('Abre Ollama y luego pulsa + → Actualizar modelos.').waitFor();
    assert.equal(await send.isDisabled(),true);
    assert.equal(await page.locator('#history .message.assistant').filter({hasText:'Hola mundo'}).count(),3);
    await page.unroute(inventory);
    await page.locator('summary[aria-label="Acciones del chat"]').click();
    await page.getByRole('button',{name:'Actualizar modelos'}).click();
    await page.waitForFunction(() => document.querySelector('[aria-label="Cerebro del chat"]').value==='gemma4:26b');
    await page.locator('summary[aria-label="Acciones del chat"]').click();
    await prompt.fill('interrupt');
    await send.click();
    await page.getByText('No se confirmó la respuesta.',{exact:false}).waitFor();
    assert.equal(await prompt.inputValue(),'interrupt');
    assert.equal(await page.getByText('Hola',{exact:true}).count(),0);
    assert.equal(posts.filter(post=>post.path.endsWith('/api/ollama/chat')).length,4);
    assert.equal(posts.filter(post=>post.body.operation==='submit').length,1);
    await page.evaluate(async () => {
      delete activeChat().preferredModel;
      saveChats();
      await seiyaHistory.flush();
    });
    await page.addInitScript(() => { globalThis.seiyaDevelopmentWorkspace = true; });
    await page.route(pageUrl, async route => {
      const response = await route.fetch();
      const html = (await response.text()).replace('const seiyaBundledTools=false;', 'const seiyaBundledTools=true;');
      await route.fulfill({response,body:html});
    });
    await page.route(inventory, route => route.fulfill({json:{models:['gemma4:12b','gemma4:26b']}}));
    await page.route('**/api/ollama/chat', route => {
      assert.equal(route.request().postDataJSON().model,'gemma4:12b');
      return route.fulfill({contentType:'application/x-ndjson',body:'{"text":"El chat recibe mensajes."}\n{"done":true}\n'});
    });
    await page.reload();
    await page.getByText('Seiya · Desarrollo',{exact:true}).waitFor();
    await page.waitForFunction(() => document.querySelector('[aria-label="Cerebro del chat"]').value==='gemma4:12b');
    await prompt.fill('Hola');
    await send.click();
    await page.getByText('El chat recibe mensajes.',{exact:false}).waitFor();
    await page.route('**/api/tools/text', route => {
      const {operation,write} = route.request().postDataJSON();
      if (operation === 'workspace_select' || operation === 'workspace_check') return route.continue();
      assert.equal(operation,'workspace_coding');
      assert.deepEqual(write,{target:'index.html'});
      return route.fulfill({json:{text:'Archivo guardado.',tools:['write'],files:['index.html']}});
    });
    await prompt.fill('Crea el HTML index.html.');
    await send.click();
    const workspaceQuestion = page.getByRole('region',{name:'Carpeta para guardar los archivos'});
    await workspaceQuestion.getByRole('button',{name:'Elegir carpeta',exact:true}).click();
    await page.getByRole('region',{name:'Permiso de escritura'}).getByRole('button',{name:'Permitir una vez',exact:true}).click();
    await panel.getByText('Guardar index.html · Completada',{exact:true}).waitFor();
    await page.unroute('**/api/ollama/chat');
    await page.route('**/api/ollama/chat', route => route.fulfill({
      contentType:'application/x-ndjson',
      body:'{"file_proposal":{"filename":"index.html","content":"<ul>Productos</ul>"}}\n{"done":true}\n',
    }));
    await prompt.fill('Muéstrame una propuesta.');
    await send.click();
    const pendingFile = page.getByRole('region',{name:'Propuesta de archivo: index.html'});
    await pendingFile.waitFor();
    await prompt.fill('cards');
    await prompt.press('Enter');
    await page.getByRole('region',{name:'Permiso de escritura'}).getByRole('button',{name:'Permitir una vez',exact:true}).click();
    await pendingFile.getByText('Este borrador fue reemplazado',{exact:false}).waitFor();
    await page.unroute('**/api/tools/text');
    await page.unroute('**/api/ollama/chat');
    const site={'index.html':'<a href="productos.html">Productos</a>\n','productos.html':'<p>Productos</p>\n',
      'acerca.html':'<p>Acerca</p>\n','style.css':'body { color: red; }\n'};
    const answer='Estructura:\n```\ncarpeta/\n```\n'+Object.entries(site).map(([name,text],i)=>
      `### ${i+1}. \`${name}\` (Ejemplo)\n\n\`\`\`${name.split('.').pop()}\n${text}\`\`\``).join('\n\n');
    await page.route('**/api/ollama/chat', route=>route.fulfill({
      contentType:'application/x-ndjson',body:JSON.stringify({text:answer})+'\n{"done":true}\n',
    }));
    await prompt.fill('Muéstrame el ejemplo de la web');
    await send.click();
    await page.getByText('Estructura:',{exact:false}).first().waitFor();
    const start=posts.length;
    await prompt.fill('osea lo que quiero es que, utilices el tool y crees los archivos');
    await send.click();
    await permission.waitFor();
    for(const name of Object.keys(site)) {
      assert.ok((await permission.textContent()).includes(name));
      assert.equal(fs.existsSync(`${directory}/${name}`),false);
    }
    await permission.getByRole('button',{name:'Permitir una vez',exact:true}).click();
    await panel.getByText('Guardar style.css · Completada',{exact:true}).waitFor({timeout:8000});
    for(const [name,text] of Object.entries(site)) assert.equal(fs.readFileSync(`${directory}/${name}`,'utf8'),text);
    assert.deepEqual(posts.slice(start).map(post=>post.body.operation),Object.keys(site).flatMap(()=>['preview_shell','confirm','workspace_read']));
    const savedCode=page.locator('.seiya-written-code').filter({hasText:'productos.html · Ver código guardado'}).last();
    await savedCode.locator('summary').click();
    await savedCode.locator('.seiya-line-added').first().waitFor();
    assert.equal(await savedCode.locator('.seiya-line-added').count(),site['productos.html'].trimEnd().split('\n').length);
    assert.equal(await savedCode.locator('pre code').textContent(),site['productos.html']);
    assert.equal(await savedCode.locator('pre p').count(),0);
    await savedCode.getByRole('button',{name:'Copiar código de productos.html'}).click();
    assert.equal(await page.evaluate(()=>navigator.clipboard.readText()),site['productos.html']);
    await page.waitForFunction(()=>!busy && document.querySelector('#storageStatus').textContent.includes('guardado en SQLite'));
    await page.reload();
    const restored=page.locator('.seiya-written-code').filter({hasText:'productos.html · Leer código actual'}).last();
    await restored.locator('summary').click();
    await restored.locator('pre code').filter({hasText:'Productos'}).waitFor();
    assert.equal(await restored.locator('pre code').textContent(),site['productos.html']);
    assert.equal(await page.evaluate(()=>seiyaWorkspaceWriteIntent('No quiero que crees los archivos')),false);
    assert.equal(await page.evaluate(()=>seiyaWorkspaceWriteIntent('¿Crees que estos archivos están bien?')),false);
  } finally { await browser.close(); }
})().catch(error => {
  console.error(error.message.replaceAll(bootstrap,'[bootstrap]').replaceAll(pageUrl,'[page]'));
  process.exitCode = 1;
});
