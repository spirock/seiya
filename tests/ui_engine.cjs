const assert = require('node:assert/strict');
const http = require('node:http');
const fs = require('node:fs');
const {chromium} = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const {bootstrap} = JSON.parse(fs.readFileSync(0,'utf8'));

(async()=>{
  const calls=[];
  let closed=false;
  const api=http.createServer(async(req,res)=>{
    if(req.url==='/v1/models') return res.end(JSON.stringify({data:[{id:'uno'},{id:'dos'}]}));
    assert.equal(req.url,'/v1/chat/completions');
    let body='';
    for await(const part of req) body+=part;
    const {model}=JSON.parse(body);
    calls.push(model);
    res.setHeader('content-type','text/event-stream');
    const frame={model,object:'chat.completion.chunk',choices:[{delta:{content:`Respuesta de ${model}`},finish_reason:'stop'}]};
    if(calls.length===1){
      res.on('close',()=>{closed=true;});
      frame.choices[0].finish_reason=null;
      res.write(`data: ${JSON.stringify(frame)}\n\n`);
      return;
    }
    res.end(`data: ${JSON.stringify(frame)}\n\ndata: [DONE]\n\n`);
  });
  await new Promise(resolve=>api.listen(0,'127.0.0.1',resolve));
  const browser=await chromium.launch({executablePath:process.env.CHROMIUM_EXECUTABLE});
  try {
    const page=await browser.newPage();
    page.setDefaultTimeout(7000);
    page.on('pageerror',err=>console.error(err.message));
    const endpoint=`http://127.0.0.1:${api.address().port}/v1`;
    await page.route('**/api/llamacpp/status',route=>route.fulfill({json:{services:[
      {name:'Ollama',url:endpoint,count:2},
      {name:'LM Studio',url:'http://127.0.0.1:1234/v1',count:null},
    ]}}));
    await page.goto(bootstrap);
    await page.getByText('Descargar modelos',{exact:true}).click();
    const file=page.getByRole('link',{name:/Descargar Qwen3-8B/});
    assert.match(await file.getAttribute('href'),/^https:\/\/huggingface\.co\/Qwen\/Qwen3-8B-GGUF\/resolve\/[a-f0-9]{40}\/Qwen3-8B-Q4_K_M\.gguf\?download=true$/);
    assert.equal(await page.getByRole('button',{name:'Usar Qwen3-8B local'}).count(),0);
    const servers=page.getByLabel('Servidor local compatible con OpenAI');
    await servers.locator('option').first().waitFor({state:'attached'});
    assert.equal(await servers.inputValue(),endpoint);
    assert.equal(await servers.locator('option').nth(1).isDisabled(),true);
    assert.deepEqual(calls,[]);
    await page.getByText('Conectar URL local').click();
    for(const model of ['uno','dos']){
      await page.getByLabel('Cerebro del chat').selectOption(model);
      await page.locator('#prompt').fill('Hola');
      await page.locator('#send').click();
      await page.locator('#history .message.assistant').filter({hasText:`Respuesta de ${model}`}).waitFor().catch(async err=>{
        throw Error(`${err.message} ${await page.locator('#status').textContent()} ${calls.join(',')}`);
      });
      if(model==='uno'){
        const wrong=await page.evaluate(async()=>{
          const receipt=activeChat().lastReceipt;
          return (await fetch('api/ollama/stop',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({...receipt,request:crypto.randomUUID()})})).status;
        });
        assert.equal(wrong,409);
        await page.getByRole('button',{name:'Detener respuesta'}).click();
        await page.getByText('Seiya · respuesta detenida',{exact:true}).waitFor();
        assert.equal(await page.evaluate(async()=>{
          const {chat,request}=activeChat().lastReceipt;
          return (await (await fetch(`api/receipt/${chat}/${request}`)).json()).state;
        }),'stopped');
        assert.equal(closed,true);
      }
    }
    await page.locator('#prompt').fill('Borrador pendiente');
    await page.waitForFunction(()=>document.querySelector('#storageStatus').textContent.includes('guardado en SQLite'));
    await page.reload();
    await servers.selectOption('');
    await page.getByLabel('URL local OpenAI-compatible').waitFor();
    await page.getByLabel('URL local OpenAI-compatible').fill(`http://localhost:${api.address().port}`);
    await page.getByText('Conectar URL local').click();
    await page.locator('dialog').waitFor({state:'detached'});
    assert.equal(await page.locator('#prompt').inputValue(),'Borrador pendiente');
    await page.getByText('Seiya · respuesta detenida',{exact:true}).waitFor();
    assert.equal(await page.evaluate(()=>messages[1].content),'Respuesta de uno');
    assert.deepEqual(calls,['uno','dos']);
  } finally {await browser.close();api.close();}
})().catch(err=>{console.error(err.message.replaceAll(bootstrap,'[bootstrap]'));process.exitCode=1;});
