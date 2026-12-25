const seiyaOllamaStages = Object.freeze({
  waiting: 'Enviando la solicitud a Ollama…',
  connected: 'Ollama respondió. Esperando el primer texto…',
});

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
