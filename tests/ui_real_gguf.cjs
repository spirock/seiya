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
    const detected=page.getByRole('button',{name:'Usar Qwen3-8B local'});
    if(process.env.SEIYA_TEST_GGUF.endsWith('/Qwen3-8B-Q4_K_M.gguf')) await detected.click();
    else await page.getByText('Elegir GGUF de chat').click();
    await page.locator('dialog').waitFor({state:'detached'});
    console.log('Modelo:',await page.getByLabel('Cerebro del chat').inputValue());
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
