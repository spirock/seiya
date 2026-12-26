// Only opaque server-issued identifiers travel with a turn.
let seiyaEngine;
async function seiyaChooseEngine(base, previous, locked, apply) {
  const dialog = document.createElement('dialog');
  dialog.style.cssText='width:min(34rem,92vw);box-sizing:border-box;border:1px solid #7778;border-radius:16px;padding:1.3rem;background:Canvas;color:CanvasText';
  const style=document.createElement('style');
  style.textContent=`dialog.seiya-engine::backdrop{background:#0008}
    dialog.seiya-engine h2{margin:0 0 .75rem;font-size:1.25rem}
    dialog.seiya-engine p{font-size:.92rem;line-height:1.45}
    dialog.seiya-engine :is(input,select){display:block;font:inherit;width:100%;min-width:0;box-sizing:border-box;padding:.65rem;margin:.5rem 0;border-radius:8px;background:Canvas;color:CanvasText;border:1px solid #8889}
    dialog.seiya-engine [hidden]{display:none!important}
    dialog.seiya-engine button{margin:.25rem .4rem .25rem 0}
    dialog.seiya-engine hr{border:0;border-top:1px solid #8886;margin:1rem 0}`;
  dialog.className='seiya-engine';
  const title = document.createElement('h2');
  title.textContent = 'Motor de conversación';
  const note = document.createElement('p');
  note.textContent = 'Buscando modelos y servidores locales…';
  const servers=document.createElement('select');
  servers.id='seiya-local-servers';
  servers.disabled=true;
  const label=document.createElement('label');
  label.htmlFor=servers.id;
  label.textContent='Servidor local compatible con OpenAI';
  const hint=document.createElement('p');
  hint.setAttribute('role','status');
  const input = document.createElement('input');
  input.type = 'url';
  input.hidden=true;
  input.placeholder = 'http://127.0.0.1:8080/v1';
  input.setAttribute('aria-label','URL local OpenAI-compatible');
  input.value = previous || '';
  function button(label, action) {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = label;
    b.onclick = action;
    return b;
  }
  const gguf = button('Elegir GGUF de chat',()=>select({}));
  const detected = button('Usar Qwen3-8B local',()=>select({use_detected:true}));
  detected.hidden=true;
  detected.style.marginRight='0.5rem';
  gguf.disabled = true;
  const url = button('Conectar URL local',()=>select({url:servers.value || input.value.trim()}));
  url.disabled=true;
  const cancel = button('Cerrar',()=>dialog.close());
  const downloads=document.createElement('details');
  const summary=document.createElement('summary');
  summary.textContent='Descargar modelos';
  downloads.style.marginBlock='1rem';
  downloads.append(summary);
  function link(label,href,help){
    const row=document.createElement('p');
    const a=document.createElement('a');
    a.textContent=label;
    a.href=href;
    a.target='_blank';
    a.rel='noopener noreferrer';
    row.append(a,document.createElement('br'),help);
    downloads.append(row);
    return row;
  }
  const download=link('Descargar Qwen3-8B · GGUF (5,03 GB)',
    'https://huggingface.co/Qwen/Qwen3-8B-GGUF/resolve/7c41481f57cb95916b40956ab2f0b139b296d974/Qwen3-8B-Q4_K_M.gguf?download=true',
    'Después de la descarga, elige el archivo .gguf desde este panel.');
  link('Buscar más modelos GGUF','https://huggingface.co/models?library=gguf','Comprueba el tamaño y la licencia antes de descargar.');
  if(location.port==='8015') link('Gestor de descargas de Ollama',base+'settings#managerDownloads',
    'Para perfiles avanzados. Los modelos de Ollama pueden venir divididos en un formato distinto de GGUF.');
  dialog.append(style,title,note,detected,gguf,downloads,document.createElement('hr'),label,servers,input,hint,url,cancel);
  dialog.onclose = ()=>dialog.remove();
  document.body.append(dialog);
  dialog.showModal();
  const options = {cache:'no-store',redirect:'error',credentials:'same-origin'};
  const probe = await fetch(base+'api/llamacpp/status',options).then(r=>r.json()).catch(()=>null);
  const verified = probe?.status === 'binary_verified';
  detected.hidden=!(verified && probe.detected);
  if (probe?.detected) download.textContent='Qwen3-8B ya está en este Mac.';
  if (!detected.hidden) detected.focus();
  gguf.disabled = !verified;
  const services=Array.isArray(probe?.services)?probe.services:[];
  for(const service of services){
    const state=service.count===null?' · sin conexión':service.count===0?' · sin modelos':'';
    const option=new Option(`${service.name} — ${service.url}${state}`,service.url);
    option.disabled=!service.count;
    servers.append(option);
  }
  servers.append(new Option('Otra URL…',''));
  servers.value=previous
    ? services.find(s=>s.url===previous && s.count)?.url || ''
    : services.find(s=>s.count)?.url || '';
  function showServer(){
    const service=services.find(s=>s.url===servers.value);
    input.hidden=Boolean(service);
    hint.textContent=service
      ? `${service.count} ${service.count===1?'modelo disponible':'modelos disponibles'}. Elige el modelo junto a Enviar después de conectar.`
      : 'Escribe una URL de este Mac, por ejemplo http://127.0.0.1:8080/v1.';
    url.disabled=!service && !input.value.trim();
  }
  servers.disabled=false;
  servers.onchange=()=>{showServer();if(!servers.value) input.focus();};
  input.oninput=showServer;
  showServer();
  note.textContent = !detected.hidden ? 'Encontré Qwen3-8B-Q4_K_M.gguf en ~/models/qwen3-8b/.'
    : verified
    ? 'llama-server verificado. La compatibilidad del GGUF se comprobará al cargarlo.'
    : 'No se pudo verificar llama-server. Puedes conectar un servidor OpenAI-compatible local.';
  async function select(body) {
    if (locked()) return;
    detected.disabled = gguf.disabled = url.disabled = input.disabled = servers.disabled = true;
    note.textContent = 'Comprobando selección…';
    try {
      const response = await fetch(base+'api/engine',{...options,method:'POST',
        headers:{'Content-Type':'application/json'},body:JSON.stringify(body)});
      const data = await response.json();
      if (!response.ok || !data.engine || !data.models?.length) throw Error(data.error);
      if (!dialog.open || locked()) return;
      seiyaEngine = data.engine;
      apply(data,data.url || '');
      dialog.close();
    } catch (error) {
      note.textContent = error.message === 'picker_cancelled' ? 'Selección cancelada.'
        : error.message === 'picker_timeout' ? 'Se agotó el tiempo para elegir el archivo. Vuelve a intentarlo.'
        : error.message === 'picker_unavailable' ? 'macOS no pudo abrir el selector de archivos.'
        : error.message === 'llama_model_changed' ? 'El modelo ya no está en la carpeta detectada. Elige el archivo GGUF.'
        : error.message === 'llama_memory' ? 'El modelo completo supera el presupuesto de memoria. Seiya reserva 4 GiB para el sistema y la generación.'
        : error.message === 'llama_first_shard' ? 'Elige el primer fragmento GGUF (00001).'
        : body.url !== undefined ? 'Comprueba la URL http://127.0.0.1:puerto/v1 y la lista de modelos.'
          : 'No se pudo abrir el GGUF. Elige un archivo local compatible.';
    } finally {
      gguf.disabled = !verified;
      detected.disabled = input.disabled = servers.disabled = false;
      showServer();
    }
  }
}
