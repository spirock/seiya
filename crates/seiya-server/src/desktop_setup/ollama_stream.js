const seiyaOllamaStages = Object.freeze({
  waiting: 'Enviando la solicitud al motor…',
  connected: 'Conectado. Esperando respuesta del modelo…',
  processing: 'El modelo está procesando tu pregunta. Puedes pulsar Detener.',
});

// Keep reading until Seiya confirms cancellation and releases its model lease.
async function readChatReply(response,base,receipt,consume,onStage,onFile) {
  const send=document.getElementById('send');
  const stop=document.createElement('button');
  stop.type='button';
  stop.textContent='■ Detener';
  stop.setAttribute('aria-label','Detener respuesta');
  stop.style.cssText='width:auto;min-height:44px;padding:0 12px;border:0;border-radius:22px;background:#eee;color:#181818;font-size:14px;cursor:pointer;white-space:nowrap';
  const previous=send.style.display;
  send.style.display='none';
  send.after(stop);
  stop.onclick=async()=>{
    stop.disabled=true;
    stop.textContent='Deteniendo…';
    try {
      const result=await fetch(base+'api/ollama/stop',{
        method:'POST',credentials:'same-origin',redirect:'error',
        headers:{'Content-Type':'application/json'},body:JSON.stringify(receipt),
      });
      if(!result.ok) throw Error();
    } catch {
      stop.disabled=false;
      stop.textContent='Reintentar detener';
    }
  };
  let waiting=true;
  const timer=setTimeout(()=>{
    if(waiting) onStage('El modelo lleva más de 20 s sin mostrar texto. Puedes detenerlo y elegir un modelo más pequeño.');
  },20000);
  try {
    await readReply(response,part=>{
      waiting=false;
      clearTimeout(timer);
      consume(part);
    },onStage,onFile);
    return false;
  } catch(error) {
    if(error.message==='turn_stopped') return true;
    throw error;
  } finally {
    clearTimeout(timer);
    stop.remove();
    send.style.display=previous;
  }
}

async function readReply(response, consume, onStage = () => {}, onFile) {
  if (!response.body || !response.headers.get('content-type')?.startsWith('application/x-ndjson')) throw new Error('ollama_direct_result_uncertain');
  const reader = response.body.getReader(), decoder = new TextDecoder('utf-8', {fatal:true});
  let buffer = '', done = false;
  try {
    for (;;) {
      const read = await reader.read();
      if (read.done) break;
      buffer += decoder.decode(read.value, {stream:true});
      let end;
      while ((end = buffer.indexOf('\n')) !== -1) {
        const event = JSON.parse(buffer.slice(0,end));
        buffer = buffer.slice(end+1);
        if (done) throw new Error('ollama_direct_result_uncertain');
        if (typeof event.error === 'string') throw new Error(event.error);
        if (event.done === true) done = true;
        else if (typeof event.text === 'string') consume(event.text);
        else if (Object.hasOwn(seiyaOllamaStages, event.stage)) onStage(seiyaOllamaStages[event.stage]);
        else if (onFile && event.file_proposal) onFile(event.file_proposal);
        else throw new Error('ollama_direct_result_uncertain');
      }
      if (buffer.length > 1024 * 1024) throw new Error('ollama_direct_result_uncertain');
    }
    if (!done || buffer || decoder.decode()) throw new Error('ollama_direct_result_uncertain');
  } finally { await reader.cancel().catch(() => {}); reader.releaseLock(); }
}
