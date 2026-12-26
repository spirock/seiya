'use strict';
const $ = id => document.getElementById(id);
let messages = [], busy = false, blocked = false, nativeRunning = false, uncertain = false;
let soloId=crypto.randomUUID(), soloReceipt=null, storageFailed=false;
function saveSolo() {
  if (storageFailed) return;
  seiyaHistory.save({version:1,chats:[{id:soloId,messages,draft:$('prompt').value,receipt:soloReceipt,engineConfig:seiyaDefaultEngine}]});
}
let preferredModel = new URLSearchParams(location.search).get('model');
const errors = {
  ollama_unavailable: 'No se encontró Ollama local. Ábrelo y actualiza la lista.',
  ollama_native_still_running: 'Para usar Ollama, cambia primero a Solo chat.',
  ollama_native_stop_unconfirmed: 'No se confirmó el cierre de Seiya. No se inició un chat con Ollama.',
  ollama_direct_result_uncertain: 'No se confirmó el cierre del último turno de Ollama. Revisa Ollama antes de volver a intentarlo.',
  ollama_model_not_installed: 'Ese modelo ya no aparece en Ollama. Actualiza la lista.',
  ollama_generation_rejected: 'Ollama no pudo generar la respuesta.',
  ollama_empty_reply: 'Ollama terminó sin devolver texto.',
  ollama_invalid_turn: 'El mensaje o la conversación superó el límite. Prueba con un texto más corto o una conversación nueva.',
  operation_busy: 'Seiya está ocupado. No se reenvió nada.',
};
function display() {
  $('refresh').disabled = busy;
  $('activate').hidden = !nativeRunning || uncertain;
  $('activate').disabled = busy;
  $('models').disabled = busy || !$('models').options.length;
  $('send').disabled = storageFailed || busy || blocked || uncertain || nativeRunning || !$('models').value || !$('prompt').value.trim();
  $('new').disabled = busy || !messages.length;
}
function status(text) { $('status').textContent = text; }
async function post(operation, body) {
  const response = await fetch(`../api/ollama/${operation}`, {
    method:'POST', headers:{'Content-Type':'application/json'}, cache:'no-store',
    credentials:'same-origin', redirect:'error', body:JSON.stringify(body),
  });
  if (!response.ok) {
    const data = await response.json().catch(() => null);
    throw new Error(data?.error ?? (response.status === 413 ? 'ollama_invalid_turn' : 'ollama_unavailable'));
  }
  return response;
}
function showError(error, fallback) {
  if (error.message === 'ollama_native_still_running') nativeRunning = true;
  if (error.message === 'ollama_direct_result_uncertain') uncertain = true;
  status(Object.hasOwn(errors,error.message) ? errors[error.message] : fallback);
}
async function refresh(restore=false) {
  const response = await fetch('../api/ollama/models', {cache:'no-store', credentials:'same-origin', redirect:'error'});
  const data = await response.json().catch(() => null);
  if (data?.select_engine) {
    $('refresh').textContent='Cambiar motor';
    actions.open=false;
    blocked=!seiyaEngine;
    status('Elige el motor desde +.');
    function apply(result,url,config){
      $('models').replaceChildren(...result.models.map(m=>new Option(m,m)));
      $('models').value=config.model;
      seiyaDefaultEngine=config;
      blocked=false;
      status('Motor seleccionado.');
      saveSolo();
      display();
    }
    if(restore && seiyaDefaultEngine){
      try {
        const connection=await seiyaConnect('../',seiyaDefaultEngine);
        apply(seiyaActivateEngine(connection),null,connection.config);
      } catch {
        status('Motor guardado no disponible. Revisa + → Cambiar motor.');
      }
      return;
    }
    return seiyaChooseEngine('../',seiyaDefaultEngine?.selection?.url,()=>busy,apply);
  }
  if (!response.ok || !Array.isArray(data?.models)) throw new Error('ollama_unavailable');
 const previous = preferredModel || $('models').value;
  $('models').replaceChildren();
  for (const name of data.models) {
    const option = document.createElement('option');
    option.value = name;
    option.textContent = name;
    $('models').append(option);
  }
 if (data.models.includes(previous)) { $('models').value = previous; preferredModel = null; }
 else if (previous) { $('models').selectedIndex = -1; }
  nativeRunning = data.native_running === true;
  uncertain = data.uncertain === true;
  blocked = false;
 status(uncertain ? errors.ollama_direct_result_uncertain : nativeRunning ? 'Para entrar en Solo chat primero se cerrará el modo actual de Seiya.' : !data.models.length ? 'No hay modelos locales instalados en Ollama.' : !$('models').value ? 'El modelo elegido no está disponible. Selecciona otro en el chat.' : 'Ollama está listo.');
}
async function run(action, fallback) {
  if (busy) return;
  busy = true;
  display();
  try { await action(); } catch (error) { showError(error, fallback); }
  finally { busy = false; display(); }
}
$('refresh').onclick = () => run(async () => { blocked = true; await refresh(); });
$('activate').onclick = () => run(async () => {
  status('Esperando el cierre del modo actual…');
  await post('activate', {stop_native:true});
  await refresh();
});
$('models').onchange = () => {
  preferredModel = $('models').value;
  if(seiyaDefaultEngine){seiyaDefaultEngine.model=preferredModel;saveSolo();}
  display();
};
$('prompt').oninput = () => {saveSolo();display();};
$('prompt').addEventListener('keydown', event => {
  if (event.key === 'Enter' && !event.shiftKey && !event.isComposing && event.keyCode !== 229) {
    event.preventDefault();
    if (!$('send').disabled) $('chat').requestSubmit();
  }
});
const actions = document.querySelector('.actions');
actions.addEventListener('keydown', event => {
  if (event.key === 'Escape' && actions.open) {
    actions.open = false;
    actions.querySelector('summary').focus();
  }
});
$('new').onclick = () => {
  messages = [];
  soloReceipt=null;
  soloId=crypto.randomUUID();
  $('prompt').value='';
  saveSolo();
  $('history').replaceChildren();
  status('Nueva conversación.');
  display();
};
function line(label, text) {
  const article = document.createElement('article');
  const title = document.createElement('strong');
  const paragraph = document.createElement('p');
  title.textContent = label;
  paragraph.textContent = text;
  article.append(title, paragraph);
  $('history').append(article);
  if (label === 'Tú') article.classList.add('user');
  return {article, title, paragraph};
}
$('chat').onsubmit = event => {
  event.preventDefault();
  if ($('send').disabled) return;
  const content = $('prompt').value;
  if (!content.trim()) return;
  return run(async () => {
    const pending = [...messages,{role:'user',content}];
    const user = line('Tú',content);
    const reply = line('Seiya','');
    let text = '';
    let stopped=false;
    status(`Comprobando ${$('models').value}…`);
    try {
      soloReceipt={chat:soloId,request:crypto.randomUUID()};
      saveSolo();
      if (!await seiyaHistory.flush()) throw Error('history_unavailable');
      const response = await post('chat',{model:$('models').value,engine:seiyaEngine,messages:pending,receipt:soloReceipt});
      stopped=await readChatReply(response,'../',soloReceipt,part => {
        text += part;
        reply.paragraph.textContent = text;
        status('Generando…');
      }, status);
      if(stopped){
        reply.title.textContent='Seiya · respuesta detenida';
        if(!text.trim()) reply.paragraph.textContent=text='Respuesta detenida antes de recibir texto.';
      }
      if (!text.trim()) throw new Error('ollama_empty_reply');
    } catch (error) {
      if (text) reply.title.textContent = 'Seiya · respuesta parcial, no guardada';
      else { user.article.remove(); reply.article.remove(); }
      throw error;
    }
    messages = [...pending,{role:'assistant',content:text}];
    if ($('prompt').value === content) $('prompt').value = '';
    saveSolo();
    if (!await seiyaHistory.flush()) return;
    status(stopped?'Respuesta detenida.':'Respuesta completa.');
  }, 'Se interrumpió la respuesta. El mensaje sigue en el editor; no se reenvió.');
};
blocked = true;
display();
$('prompt').disabled=true;
run(async()=>{
  if (!await seiyaHistory.load('solo',(note,error)=>{
    if(error){storageFailed=true;status(note);display();}
  })) return;
  const saved=JSON.parse(seiyaHistory.initial)?.chats[0];
  if(saved){
    soloId=saved.id;
    soloReceipt=saved.receipt;
    seiyaDefaultEngine=saved.engineConfig;
    messages=saved.messages;
    $('prompt').value=saved.draft;
    for (const message of messages) line(message.role==='user'?'Tú':'Seiya',message.content);
  }
  $('prompt').disabled=false;
  await refresh(true);
},'Error al abrir el historial local.');
