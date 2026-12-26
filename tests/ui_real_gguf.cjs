// Real development router, local llama-server and bundled Seiya Tools.
// The two native picker results are supplied by the opt-in Rust test.
const fs = require('node:fs');
const assert = require('node:assert/strict');
const {chromium} = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const {bootstrap,directory} = JSON.parse(fs.readFileSync(0,'utf8'));
const stability=process.env.SEIYA_GGUF_STABILITY==='1';
const {execFileSync}=require('node:child_process');
const samples=[];
function sample(){
  const sys=execFileSync('/usr/sbin/sysctl',['-n','kern.memorystatus_vm_pressure_level','vm.swapusage'],{encoding:'utf8'});
  const swap=Number(sys.match(/used =\s*([\d.,]+)M/)[1].replace(',','.'));
  const rows=execFileSync('/bin/ps',['-axo','pid=,rss=,comm='],{encoding:'utf8'}).split('\n')
    .filter(row=>row.endsWith('/llama-server')).map(row=>row.trim().split(/\s+/));
  const point={pressure:parseInt(sys,10),swap,rss:Math.round(rows.reduce((n,r)=>n+Number(r[1]),0)/1024),pids:rows.map(r=>r[0])};
  samples.push(point);
  return point;
}

(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROMIUM_EXECUTABLE});
  let monitor;
  try {
    if(stability){
      assert.deepEqual(sample().pids,[]);
      monitor=setInterval(sample,1000);
    }
    const page=await browser.newPage();
    page.setDefaultTimeout(15000);
    page.on('pageerror',e=>console.error(e.message));
    await page.goto(bootstrap);
    if(['1','inventory','priority'].includes(process.env.SEIYA_TEST_PAIR)){
      assert.deepEqual(sample().pids,[]);
      monitor=setInterval(sample,1000);
      await page.getByLabel('Orquestador',{exact:true}).selectOption({label:'gemma4:e2b-mlx · Ollama'});
      await page.getByLabel('Trabajador',{exact:true}).selectOption({label:'Qwen3-8B-Q4_K_M.gguf · GGUF'});
      await page.getByRole('button',{name:'Usar estos modelos'}).click();
      await page.locator('dialog').waitFor({state:'detached'});
      assert.equal(await page.getByLabel('Cerebro del chat').inputValue(),'gemma4:e2b-mlx');
      if(process.env.SEIYA_TEST_PAIR==='inventory'){
        // Existing chats only had the two role keys, preferred model and URL.
        await page.evaluate(()=>{
          delete activeChat().engineConfig;
          seiyaDefaultEngine=undefined;
          saveChats();
          return seiyaHistory.flush();
        });
        await page.reload();
        await page.waitForFunction(()=>seiyaModelAvailable && Boolean(seiyaWorkerEngine));
        assert.equal(await page.locator('dialog.seiya-engine').count(),0);
        assert.equal(await page.getByLabel('Cerebro del chat').inputValue(),'gemma4:e2b-mlx');
        await page.getByRole('button',{name:'Asignar modelos'}).click();
        const mind=page.getByLabel('Orquestador',{exact:true}), worker=page.getByLabel('Trabajador',{exact:true});
        await worker.waitFor();
        const models=await mind.locator('option').allTextContents();
        assert.deepEqual(models.slice(1),(await worker.locator('option').allTextContents()).slice(1));
        console.log(models.slice(1));
        await mind.selectOption({label:'Qwen3-8B-Q4_K_M.gguf · GGUF'});
        await worker.selectOption({label:'gemma4:e2b-mlx · Ollama'});
        await page.getByRole('button',{name:'Usar estos modelos'}).click();
        await page.locator('dialog').waitFor({state:'detached'});
        assert.equal(await page.getByLabel('Cerebro del chat').inputValue(),'Qwen3-8B-Q4_K_M');
        assert.equal(await page.evaluate(()=>seiyaRoles.workerName),'gemma4:e2b-mlx');
        await page.getByRole('button',{name:'Asignar modelos'}).click();
        await page.getByRole('button',{name:'Elegir GGUF de chat'}).click();
        await page.locator('dialog').waitFor({state:'detached'});
        await page.evaluate(()=>seiyaHistory.flush());
        assert.ok(await page.evaluate(()=>activeChat().engineConfig.selection.saved_file));
        await page.reload();
        await page.waitForFunction(()=>seiyaModelAvailable && seiyaModel.value==='Qwen3-8B-Q4_K_M');
        assert.equal(await page.locator('dialog.seiya-engine').count(),0);
        assert.equal(await page.evaluate(()=>Boolean(seiyaWorkerEngine)),false);
        assert.deepEqual(sample().pids,[]);
        return;
      }
      await page.getByRole('button',{name:'Elegir workspace',exact:true}).click();
      await page.getByText(`Workspace: ${directory}`,{exact:true}).first().waitFor();
      await page.getByLabel('Objetivo de trabajo').fill('En una única tarea escribe una lista numerada de 35 animales con una frase sobre cada uno.');
      const order=[];
      page.on('request',req=>{
        if(req.url().endsWith('/api/ollama/chat'))order.push(req.postDataJSON().workflow??'chat');
      });
      await page.getByText('Iniciar plan',{exact:true}).click();
      await page.waitForFunction(()=>seiyaRunningPlan?.chatOpen || activeChat().workflow?.state==='paused',null,{timeout:120000});
      assert.ok(await page.evaluate(()=>seiyaRunningPlan?.chatOpen),await page.evaluate(()=>activeChat().workflow.status));
      await page.locator('#prompt').fill('Capital de España, solo el nombre.');
      await page.locator('#send').click();
      await page.waitForFunction(()=>!busy,null,{timeout:120000});
      assert.match(await page.evaluate(()=>messages.at(-1)?.content ?? $('status').textContent),/Madrid/i);
      if(process.env.SEIYA_TEST_PAIR==='priority'){
        await page.waitForFunction(()=>!seiyaRunningPlan || seiyaRunningPlan.chatOpen,null,{timeout:30000});
        console.log('Orden:',order);
        assert.deepEqual(order.slice(0,4),['plan','work','chat','work']);
      } else assert.ok(sample().pids.length===1,'Qwen debe seguir activo mientras responde Gemma');
      await page.waitForFunction(()=>!seiyaRunningPlan,null,{timeout:180000});
      const run=await page.evaluate(()=>activeChat().workflow);
      console.log(run.status,run.tasks.map(t=>[t.model,t.result?.length,t.done]));
      if(run.state!=='done' && process.env.SEIYA_TEST_PAIR==='priority') assert.match(run.status,/presión de memoria/);
      else assert.equal(run.state,'done');
      assert.deepEqual(sample().pids,[]);
      return;
    }
    const detected=page.getByRole('button',{name:'Usar Qwen3-8B local'});
    if(process.env.SEIYA_TEST_GGUF.endsWith('/Qwen3-8B-Q4_K_M.gguf')) await detected.click();
    else await page.getByText('Elegir GGUF de chat').click();
    await page.locator('dialog').waitFor({state:'detached'});
    console.log('Modelo:',await page.getByLabel('Cerebro del chat').inputValue());
    if(process.env.SEIYA_TEST_INTENT==='1'){
      await page.getByRole('button',{name:'Elegir workspace',exact:true}).click();
      await page.getByText(`Workspace: ${directory}`,{exact:true}).first().waitFor();
      const sampleFiles={'inicio.html':'<p>Prueba</p>\n','sitio.css':'p { color: blue; }\n'};
      await page.evaluate(files=>{
        const content=Object.entries(files).map(([name,text])=>`### \`${name}\`\n\`\`\`${name.split('.').pop()}\n${text}\`\`\``).join('\n');
        messages.push({role:'user',content:'Prepara una web de ejemplo'},{role:'assistant',content});
        saveChats();
      },sampleFiles);
      await page.locator('#prompt').fill('Déjamelo listo en la carpeta del proyecto, por favor.');
      await page.locator('#send').click();
      const permission=page.getByRole('region',{name:'Permiso de escritura'});
      await permission.waitFor({timeout:90000});
      assert.deepEqual(fs.readdirSync(directory),[]);
      assert.match(await permission.textContent(),/inicio\.html, sitio\.css/);
      await permission.getByRole('button',{name:'Permitir una vez',exact:true}).click();
      await page.waitForFunction(()=>!busy);
      for(const [name,text] of Object.entries(sampleFiles)) assert.equal(fs.readFileSync(`${directory}/${name}`,'utf8'),text);
      console.log('Petición indirecta: dos archivos verificados en workspace temporal.');
      return;
    }
    if(process.env.SEIYA_TEST_STOP==='1'){
      await page.locator('#prompt').fill('Enumera los números del 1 al 200 con palabras, uno por línea.');
      await page.locator('#send').click();
      await page.waitForFunction(()=>document.querySelector('#history .assistant .seiya-copy')!==null,null,{timeout:120000});
      await page.getByRole('button',{name:'Detener respuesta'}).click();
      await page.getByText('Seiya · respuesta detenida',{exact:true}).waitFor();
      assert.deepEqual(sample().pids,[]);
      console.log('Detención confirmada, sin llama-server activo.');
    }
    async function turn(prompt,write=false,expected=write?/saludo\.py/:/Madrid/i){
      const before=fs.readdirSync(directory);
      const first=samples.length;
      await page.locator('#prompt').fill(prompt);
      const start=Date.now();
      const response=page.waitForResponse(r=>write
        ? r.url().endsWith('/api/tools/text') && r.request().postDataJSON().operation==='workspace_coding'
        : r.url().endsWith('/api/ollama/chat'),{timeout:290000});
      await page.locator('#send').click();
      if(write){
        const once=page.getByRole('button',{name:'Permitir una vez',exact:true});
        await once.waitFor();
        assert.deepEqual(fs.readdirSync(directory),before);
        await once.click();
      }
      const r=await response;
      await page.waitForFunction(()=>!busy,null,{timeout:290000});
      const {answer,status}=await page.evaluate(()=>({answer:messages.at(-1),status:$('status').textContent}));
      console.log(write?'OpenCode':'Chat',Date.now()-start,'ms',r.status());
      assert.ok(r.ok(),status);
      assert.equal(answer?.role,'assistant',status);
      if(stability){
        const end=sample(), batch=samples.slice(first);
        console.log('Turno',await page.evaluate(()=>messages.length/2),'RSS máx. MiB',Math.max(...batch.map(p=>p.rss)),'swap MiB',end.swap,'presión máx.',Math.max(...batch.map(p=>p.pressure)));
        assert.deepEqual(end.pids,[]);
        assert.equal(new Set(batch.flatMap(p=>p.pids)).size,1);
      }
      assert.match(answer.content,expected);
    }
    await turn('¿Cuál es la capital de España? Responde solo con el nombre. /no_think');
    await page.getByRole('button',{name:'Elegir workspace',exact:true}).click();
    await page.getByText(`Workspace: ${directory}`,{exact:true}).first().waitFor();
    await turn('Crea el archivo saludo.py con exactamente esta línea de Python: print("Hola Seiya"). Usa la herramienta write. /no_think',true);
    assert.deepEqual(fs.readdirSync(directory),['saludo.py']);
    assert.equal(fs.readFileSync(`${directory}/saludo.py`,'utf8').trim(),'print("Hola Seiya")');
    console.log('Contenido verificado sin ejecutar el archivo.');
    if(stability){
      await turn('Recuerda el código LUNA-714. Contesta solo con ese código.',false,/LUNA-714/i);
      await turn('¿Cuánto es 17 por 9? Solo el número.',false,/153/);
      await turn('¿Cuál es la capital de Portugal? Solo el nombre.',false,/Lisboa/i);
      await turn('Explica en unas 80 palabras cómo funciona una lista de Python.',false,/lista/i);
      await turn('¿Qué código te pedí recordar? Repite solo el código.',false,/LUNA-714/i);
      await turn('Crea el archivo prueba.txt con el contenido exacto ESTABLE-42. Usa write.',true,/prueba\.txt/);
      assert.equal(fs.readFileSync(`${directory}/prueba.txt`,'utf8').trim(),'ESTABLE-42');
      await turn('Dime la capital de Francia, solo su nombre.',false,/Par[ií]s/i);
      await turn('Responde con la última palabra del siguiente bloque: '+ 'uno dos tres cuatro cinco seis siete ocho nueve diez '.repeat(60)+' FINALISTA',false,/FINALISTA/i);
      await turn('¿Qué código que comienza por LUNA te pedí recordar?',false,/LUNA-714/i);
      await turn('¿Cuál es la capital de España? Responde solo con el nombre.',false,/Madrid/i);
      assert.equal(fs.readFileSync(`${directory}/saludo.py`,'utf8').trim(),'print("Hola Seiya")');
      assert.deepEqual(fs.readdirSync(directory).sort(),['prueba.txt','saludo.py']);
      assert.equal(await page.evaluate(()=>messages.length),24);
    }
  } finally {
    clearInterval(monitor);
    if(samples.length) console.log(JSON.stringify({samples:samples.length,swapStart:samples[0].swap,swapPeak:Math.max(...samples.map(s=>s.swap)),swapEnd:samples.at(-1).swap,pressureMax:Math.max(...samples.map(s=>s.pressure)),rssPeak:Math.max(...samples.map(s=>s.rss)),processes:new Set(samples.flatMap(s=>s.pids)).size}));
    await browser.close();
  }
})().catch(err=>{console.error(err.message.replaceAll(bootstrap,'[bootstrap]'));process.exitCode=1;});
