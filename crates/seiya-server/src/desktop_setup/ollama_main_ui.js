// Reuse Seiya's conversation store and composer. Only confirmed text reaches history.
const seiyaModel = document.createElement('select');
seiyaModel.className = 'seiya-composer-chip';
seiyaModel.setAttribute('aria-label', 'Cerebro del chat');
seiyaModel.setAttribute('translate', 'no');
const seiyaActions = document.createElement('details');
seiyaActions.className = 'seiya-composer-popup';
const seiyaActionsTitle = document.createElement('summary');
seiyaActionsTitle.className = 'seiya-composer-chip';
seiyaActionsTitle.textContent = '+';
seiyaActionsTitle.setAttribute('aria-label', 'Acciones del chat');
const seiyaActionsMenu = document.createElement('div');
seiyaActionsMenu.className = 'seiya-composer-menu';
const seiyaSettings = document.createElement('a');
seiyaSettings.href = 'settings';
seiyaSettings.textContent = 'Configuración avanzada';
const seiyaDevWorkspace = typeof seiyaDevelopmentWorkspace !== 'undefined';
const seiyaRecovery = document.createElement('button');
seiyaRecovery.type = 'button';
seiyaRecovery.textContent = 'Recuperar mensaje sin respuesta';
const seiyaSaveAnswer = document.createElement('button');
seiyaSaveAnswer.type = 'button';
seiyaSaveAnswer.textContent = 'Abrir última respuesta como borrador de archivo';
seiyaActionsMenu.append($('checkRuntime'), seiyaRecovery, seiyaSaveAnswer);
const seiyaRevokeWrite = document.createElement('button');
seiyaRevokeWrite.type = 'button';
seiyaRevokeWrite.textContent = 'Volver a preguntar antes de escribir';
seiyaRevokeWrite.onclick = async () => {
  const workspace = activeChat()?.workspace;
  if (!workspace || busy) return;
  try {
    await seiyaPermission(activeChat(),workspace,false);
    $('status').textContent = 'Permiso de escritura revocado para este workspace.';
  } catch { $('status').textContent = 'No se pudo revocar el permiso guardado.'; }
  seiyaActions.open = false;
  seiyaComposerState();
};
seiyaActionsMenu.append(seiyaRevokeWrite);
if (!seiyaDevWorkspace) seiyaActionsMenu.append(seiyaRecoverChatImage, seiyaSettings);
if (seiyaDevWorkspace) document.querySelector('main > header b').textContent = 'Seiya · Desarrollo';
seiyaActions.append(seiyaActionsTitle, seiyaActionsMenu);
seiyaActions.onkeydown = event => {
  if (event.key === 'Escape' && seiyaActions.open) {
    seiyaActions.open = false;
    seiyaActionsTitle.focus();
  }
};
const seiyaControls = $('send').parentNode;
const seiyaSendHint = document.createElement('p');
seiyaSendHint.className = 'storage-note';
seiyaSendHint.setAttribute('role','status');
seiyaControls.after(seiyaSendHint);
const seiyaWorkspaceButton = document.createElement('button');
seiyaWorkspaceButton.type = 'button';
seiyaWorkspaceButton.className = 'seiya-composer-chip seiya-workspace';
seiyaControls.before(seiyaWorkspaceButton);
const seiyaCodingTools = document.createElement('button');
seiyaCodingTools.type = 'button';
seiyaCodingTools.className = 'seiya-composer-chip';
seiyaWorkspaceButton.after(seiyaCodingTools);
seiyaCodingTools.onclick = () => {
  const chat = activeChat(), workspace = chat?.workspace;
  if (!workspace || busy) return;
  workspace.openCode = !workspace.openCode;
  saveChats();
  $('status').textContent = workspace.openCode
    ? 'OpenCode puede leer, crear y editar archivos en el workspace seleccionado.'
    : 'Herramientas de OpenCode desactivadas.';
  seiyaComposerState();
};
seiyaWorkspaceButton.onclick = async () => {
  const chat = activeChat();
  try { await seiyaSelectWorkspace(chat); }
  catch (error) {
    if (chat === activeChat()) $('status').textContent = error.message === 'text_picker_cancelled'
      ? 'No se cambió el workspace.' : 'No se pudo elegir un workspace.';
  }
};
seiyaControls.querySelector('.storage-note').hidden = true;
seiyaControls.prepend(seiyaActions, seiyaModel);
$('form').classList.add('seiya-compact-composer');
$('prompt').placeholder = 'Escribe un mensaje…';
$('key').closest('details').hidden = true;
document.querySelector('aside footer').hidden = true;
document.querySelector('.composer-area .notice').hidden = true;
document.querySelector('[data-web]').hidden = true;
// Previous chats can have image/job references. Until their broker is mounted
// here, leave deletion in the advanced workspace, where it checks those jobs.
$('deleteChat').hidden = true;
$('checkRuntime').textContent = 'Actualizar modelos';
let seiyaPreferred = '', seiyaInventoryBusy = false, seiyaModelAvailable = false;
let seiyaFileAction;

function seiyaTextFilename() {
  const request = messages.at(-2)?.content ?? '';
  return /^(?:(?:crea|escribe|guarda)\s+(?:un archivo\s+)?)[`"“]?([\p{L}\d_-][\p{L}\d_.-]*\.(?:md|txt))(?=[`"”\s.,:]|$)/iu.exec(request)?.[1] ?? '';
}

function seiyaComposerState() {
  const chat = activeChat();
  const planBusy = Boolean(seiyaRunningPlan) || readingPlanFile;
  const companion = seiyaRunningPlan?.chatOpen && seiyaRunningPlan.chat===chat && seiyaModel.value===seiyaRoles?.orchestrator;
  const workspace = typeof chat?.workspace?.path === 'string' ? chat.workspace.path : '';
  seiyaRevokeWrite.hidden = !seiyaCanWriteWorkspace(chat?.workspace);
  seiyaRevokeWrite.disabled = busy || planBusy;
  seiyaWorkspaceButton.textContent = workspace ? `Workspace: ${workspace}` : 'Elegir workspace';
  seiyaWorkspaceButton.title = workspace ? `Cambiar workspace: ${workspace}` : 'Elegir la carpeta de trabajo';
  seiyaWorkspaceButton.disabled = busy || seiyaWorkspacePicking || Boolean(seiyaRunningPlan) || readingPlanFile;
  seiyaCodingTools.hidden = !workspace;
  seiyaCodingTools.disabled = busy || planBusy;
  seiyaCodingTools.textContent = 'OpenCode: leer y editar en el workspace';
  seiyaCodingTools.setAttribute('aria-pressed', String(chat?.workspace?.openCode === true));
  for (const message of messages) seiyaFileCards.get(message)?.update();
  const unanswered = messages.at(-1)?.role === 'user';
  const image = seiyaImageIntent($('prompt').value);
  seiyaRecovery.hidden = !unanswered;
  seiyaSaveAnswer.hidden = busy || messages.at(-1)?.role !== 'assistant' || Boolean(seiyaChatFile(messages.at(-1), messages.at(-2)));
  seiyaFileAction?.remove();
  seiyaFileAction = null;
  const filename = !seiyaSaveAnswer.hidden && seiyaTextFilename();
  if (filename) {
    seiyaFileAction = document.createElement('button');
    seiyaFileAction.type = 'button';
    seiyaFileAction.textContent = `Revisar borrador de ${filename}`;
    seiyaFileAction.onclick = () => seiyaSaveAnswer.click();
    $('history').lastElementChild?.append(seiyaFileAction);
  }
  seiyaModel.disabled = busy || planBusy || seiyaInventoryBusy || !seiyaModelAvailable;
  $('send').disabled = busy || (planBusy && (!companion || image)) || storageBlocked || unanswered || (!image && (!seiyaModelAvailable || !seiyaModel.value));
  seiyaSendHint.textContent = busy ? 'Hay un pedido en curso. Tu borrador se conserva.'
    : companion ? `${seiyaRoles.workerName} trabaja. Puedes hablar con ${seiyaRoles.orchestrator} solo por texto. Las imágenes y herramientas esperan al final del plan.`
    : planBusy ? 'El plan está en curso. Puedes enviar cuando termine el turno.'
      : storageBlocked ? 'El almacenamiento del chat no está disponible.'
        : unanswered ? 'Recupera el mensaje sin respuesta desde el menú +.'
          : !image && !seiyaModelAvailable ? $('runtimeStatus').textContent
            : !image && !seiyaModel.value ? 'Elige un modelo junto a Enviar.' : '';
  seiyaSendHint.hidden = !seiyaSendHint.textContent;
  seiyaShowWorkflow();
}
seiyaSaveAnswer.onclick = () => {
  const answer = messages.at(-1);
  if (busy || answer?.role !== 'assistant') return;
  const text = answer.content;
  if (new TextEncoder().encode(text).length > 32 * 1024) {
    $('status').textContent = 'La respuesta supera 32 KiB. Copia el fragmento que quieras guardar.';
    return;
  }
  const path = seiyaTextFilename();
  try {
    sessionStorage.setItem('seiya.text-draft.v1', JSON.stringify({path,text,expires:Date.now()+120000}));
    location.assign('tools/text');
  } catch {
    $('status').textContent = 'No se pudo abrir la respuesta como borrador. El chat se conservó.';
  }
};
const seiyaSaveDraft = $('prompt').oninput;
$('prompt').oninput = () => { seiyaSaveDraft(); seiyaComposerState(); };

let seiyaEngineMode=false;
async function seiyaLoadModels(selected,restore=false) {
  if (busy || seiyaInventoryBusy) return;
  const chat=activeChat();
  seiyaInventoryBusy = true;
  seiyaModelAvailable = false;
  seiyaComposerState();
  $('runtimeStatus').textContent = 'Buscando modelos locales…';
  try {
    let data = selected;
    if (!data) {
      const response = await fetch('api/ollama/models', {credentials:'same-origin', cache:'no-store', redirect:'error'});
      if (!response.ok) throw Error();
      data = await response.json();
    }
    if (data.select_engine) {
      seiyaEngineMode=true;
      $('checkRuntime').textContent='Cambiar motor';
      seiyaActions.open=false;
      const saved=restore && seiyaSavedEngine(chat);
      if(saved){
        seiyaEngine=seiyaWorkerEngine=seiyaRoles=undefined;
        try {
          const connection=await seiyaConnect('',saved);
          if(activeChat()!==chat) return;
          data=seiyaActivateEngine(connection);
          seiyaPreferred=connection.config.model || data.models[0];
          chat.engineConfig=connection.config;
          chat.preferredModel=seiyaPreferred;
          seiyaDefaultEngine??=connection.config;
          saveChats();
        } catch {
          seiyaModel.replaceChildren(new Option('Motor no disponible',''));
          $('runtimeStatus').textContent='No se pudo recuperar el motor guardado. Revisa los modelos desde + → Cambiar motor.';
          return;
        }
      } else {
        seiyaModelAvailable=Boolean(seiyaEngine);
        if (!seiyaEngine) {
          seiyaModel.replaceChildren(new Option('Elige motor desde +',''));
          $('runtimeStatus').textContent='Elige un GGUF o una URL local desde +.';
        } else $('runtimeStatus').textContent='';
        await seiyaChooseEngine('',chat?.serviceUrl,()=>busy || Boolean(seiyaRunningPlan) || activeChat()!==chat,(result,url,config)=>{
          chat.serviceUrl=url;
          seiyaPreferred=result.models.includes(seiyaPreferred) ? seiyaPreferred : result.models[0];
          chat.preferredModel=seiyaPreferred;
          chat.modelRoles=config.roles;
          if(!config.roles) config.model=seiyaPreferred;
          chat.engineConfig=seiyaDefaultEngine=config;
          saveChats();
          seiyaLoadModels(result);
        });
        return;
      }
    }
    if (!Array.isArray(data.models)) throw Error();
    const options = [new Option('Elige un modelo', '')];
    for (const name of data.models) {
      if (typeof name === 'string' && name) options.push(new Option(name,name));
    }
    seiyaModel.replaceChildren(...options);
    if (data.models.includes(seiyaPreferred)) seiyaModel.value = seiyaPreferred;
    else if (seiyaDevWorkspace && !seiyaPreferred && data.models.includes('gemma4:12b')) {
      seiyaModel.value = 'gemma4:12b';
    }
    seiyaModelAvailable = options.length > 1 && data.uncertain !== true && data.native_running !== true;
    $('runtimeStatus').textContent = data.uncertain ? 'No se confirmó el último turno de Ollama.'
      : data.native_running ? 'El perfil avanzado de Seiya está activo.'
        : options.length === 1 ? 'No hay modelos locales instalados en Ollama.'
          : !seiyaModel.value ? 'Elige un modelo junto a Enviar para empezar.' : '';
  } catch {
    seiyaModel.replaceChildren(new Option('Ollama no disponible', ''));
    $('runtimeStatus').textContent = 'Abre Ollama y luego pulsa + → Actualizar modelos.';
  } finally {
    seiyaInventoryBusy = false;
    if(seiyaEngineMode && chat!==activeChat() && !busy && !seiyaRunningPlan) seiyaLoadModels(null,true);
    seiyaComposerState();
  }
}
seiyaModel.onchange = () => {
  seiyaPreferred = seiyaModel.value;
  if (seiyaModelAvailable) {
    $('runtimeStatus').textContent = seiyaPreferred ? '' : 'Elige un modelo junto a Enviar para empezar.';
  }
  activeChat().preferredModel=seiyaPreferred;
  if(seiyaEngineMode && !seiyaRoles && activeChat().engineConfig && seiyaPreferred){
    activeChat().engineConfig=seiyaDefaultEngine={...activeChat().engineConfig,model:seiyaPreferred};
  }
  saveChats();
  seiyaComposerState();
};
$('checkRuntime').onclick = () => seiyaLoadModels();

const seiyaOpenConversation = openChat;
openChat = function(id) {
  const previous=activeChat();
  seiyaOpenConversation(id);
  const current=activeChat();
  if(current?.workspace) seiyaPermission(current,current.workspace).then(seiyaComposerState).catch(()=>{});
  seiyaPreferred=activeChat()?.preferredModel || '';
  if (seiyaPreferred && [...seiyaModel.options].some(o=>o.value===seiyaPreferred)) seiyaModel.value=seiyaPreferred;
  if(seiyaEngineMode && current!==previous && !busy && !seiyaRunningPlan) seiyaLoadModels(null,true);
  if (!busy && messages.at(-1)?.role === 'user') $('status').textContent = 'Hay un mensaje sin respuesta. Puedes recuperarlo como borrador desde +.';
  seiyaComposerState();
  if (!busy && activeId === id && (activeChat()?.chatImagePending || activeChat()?.imageJobMessages || activeChat()?.imagePending)) {
    seiyaRestoreImages(id);
  }
};
async function seiyaRestoreImages(id) {
  try {
    await seiyaImageSession(id);
    if (activeId === id) await seiyaRefreshImages();
  } catch (error) {
    if (activeId === id) {
      seiyaImagePanel.hidden = false;
      seiyaImagePanel.textContent = error.message;
    }
  }
}
$('clear').onclick = clearChat;
$('newMobile').onclick = clearChat;
seiyaRecovery.onclick = () => {
  const chat = activeChat(), last = messages.at(-1);
  if (busy || storageBlocked || last?.role !== 'user') return;
  if (chat.draft && chat.draft !== last.content) {
    $('status').textContent = 'Conserva el borrador actual antes de recuperar el mensaje anterior.';
    return;
  }
  const previous = chat.draft;
  messages.pop();
  chat.draft = last.content;
  if (!saveChats()) { messages.push(last); chat.draft = previous; return; }
  openChat(chat.id);
  seiyaActions.open = false;
  $('prompt').focus();
};

const seiyaSubmit = $('form').onsubmit;
let seiyaCompanionTurn=false;
$('form').onsubmit = async event => {
  if ($('send').disabled) { event.preventDefault(); return; }
  seiyaCompanionTurn=Boolean(seiyaRunningPlan?.chatOpen);
  if(seiyaCompanionTurn) seiyaRunningPlan.answered=false;
  const work = seiyaSubmit(event);
  if(seiyaCompanionTurn) seiyaRunningPlan.reply=work;
  seiyaComposerState();
  try { await work; } finally { seiyaCompanionTurn=false; }
};
async function seiyaSendOllama(payload, stopWorking) {
  const prompt = payload.messages.at(-1)?.content;
  const chat = activeChat();
  let workspace = chat?.workspace;
  if (chat?.chatImagePending || chat?.imagePending) {
    throw Error('Hay una solicitud de imagen sin confirmar. Consulta su estado antes de enviar otro mensaje.');
  }
  const companion=seiyaCompanionTurn;
  const file = companion ? null : seiyaLiteralFile(prompt);
  if (file && new TextEncoder().encode(file.text).length > 32 * 1024) throw Error('El texto del archivo supera 32 KiB.');
  if (seiyaImageIntent(prompt)) {
    if (seiyaDevWorkspace) throw Error('Las imágenes se generan en la app instalada, en el puerto 8015.');
    if (new TextEncoder().encode(prompt).length > 2048 || prompt.includes('\0')) {
      throw Error('La descripción de la imagen supera 2048 bytes o contiene un carácter no válido.');
    }
    $('status').textContent = 'Registrando imagen…';
    stopWorking.label('Registrando imagen…');
    try { return await seiyaChatFetch({},payload); }
    catch (error) {
      if (error.confirmed_rejection) {
        const pending = chat.chatImagePending;
        delete chat.chatImagePending;
        if (!saveChats() && pending) chat.chatImagePending = pending;
      }
      throw error;
    }
  }
  const previous = messages.at(-2);
  const pendingFile = previous?.fileState ? null : seiyaChatFile(previous, messages.at(-3));
  const draftRevision = pendingFile && /^(?:(?:en|con|usa|pon)\s+)?(?:cards|tarjetas|cuadrícula|grid|lista)[.!]?\s*$/iu.test(prompt.trim())
    && (!workspace || seiyaFileMatchesWorkspace(pendingFile, workspace));
  const proposed=seiyaPreviousFiles(previous);
  const explicit=Boolean(draftRevision) || seiyaWorkspaceWriteIntent(prompt, payload.messages.at(-2)?.content);
  const refersToFiles=/\b(?:los|estos|esos|dichos)\s+(?:(?:\d+|dos|tres|cuatro|cinco|seis|siete|ocho)\s+)?archivos\b/iu.test(prompt);
  const classify=!companion && !explicit && seiyaEngine && (proposed || (workspace && seiyaBundledTools));
  const intent=classify ? await seiyaClassifyWrite(prompt,payload.messages.slice(0,-1),proposed,stopWorking) : 'chat';
  const inferred=intent!=='chat';
  const writeRequested=explicit || inferred;
  if(companion && writeRequested) throw Error('Durante una tarea solo puedes conversar. Pausa el plan antes de pedir una escritura.');
  const blocks=!draftRevision && (intent==='save_previous' || (explicit && refersToFiles &&
    /\b(?:crea(?:r|s|me)?|crees?|créame|guarda(?:r)?|guardes|escribe|escribas|escribir|genera(?:r)?|generes)\b/iu.test(prompt))) ? proposed : null;
  if (!companion && (blocks || workspace?.openCode || (seiyaBundledTools && writeRequested))) {
    let targets = draftRevision ? [pendingFile.path]
      : writeRequested ? seiyaRequestedFiles(prompt, payload.messages.at(-2)?.content ?? '') : [];
    if(blocks && !targets.length) targets=[...blocks.keys()];
    const exact=blocks && targets.every(path=>blocks.has(path));
    if (targets.length > 8) throw Error('Envía hasta ocho archivos por pedido.');
    const tasks = targets.map(path => ({title:`Guardar ${path}`, state:'Pendiente'}));
    if (tasks.length) {
      chat.fileTasks = tasks;
      saveChats();
      seiyaShowWorkflow();
    }
    if (writeRequested) {
      if ((seiyaBundledTools || exact) && workspace) {
        try {
          await seiyaTextRequest({operation:'workspace_check',chat:chat.id,project:workspace.id});
        } catch (error) {
          if (error.message !== 'text_project_changed') throw Error('No se pudo comprobar el workspace. No se modificó ningún archivo.');
          seiyaForgetWorkspace(chat, workspace);
          workspace = null;
        }
      }
      if (!workspace) {
        stopWorking.label('Esperando que elijas un workspace…');
        workspace = await seiyaAskForWorkspace(chat);
        if (!workspace) {
          for (const task of tasks) task.state = 'Sin workspace';
          saveChats();
          seiyaShowWorkflow();
          return {ok:true,json:async()=>({choices:[{message:{content:'No se eligió un workspace. No se modificó ningún archivo.'}}],swarm:{}})};
        }
      }
      stopWorking.label('Esperando permiso de escritura…');
      $('status').textContent = 'Esperando permiso de escritura…';
      const request=exact ? `Crear y verificar sin sobrescribir: ${targets.join(', ')}. Se usará el código de la respuesta anterior.` : prompt;
      if (!await seiyaAskToWrite(workspace, request, inferred)) {
        for (const task of tasks) task.state = 'Sin permiso';
        saveChats();
        seiyaShowWorkflow();
        return {ok:true,json:async()=>({choices:[{message:{content:'Permiso denegado. No se modificó ningún archivo.'}}],swarm:{}})};
      }
    }
    const working = `Seiya está trabajando en el workspace con ${seiyaModel.value}…`;
    stopWorking.label(working);
    $('status').textContent = working;
    if (draftRevision && !seiyaFileMatchesWorkspace(pendingFile, workspace)) {
      for (const task of tasks) task.state = 'Workspace distinto';
      saveChats();
      seiyaShowWorkflow();
      throw Error('Elige el workspace del borrador para aplicar este cambio.');
    }
    let context = payload.messages.slice(0,-1).slice(-6)
      .map(({role,content}) => `${role}: ${content.slice(0,450)}`).join('\n');
    let codingPrompt = prompt;
    if (draftRevision) {
      codingPrompt = `Adapta el borrador de ${pendingFile.path}: ${prompt}. Conserva el resto y guarda únicamente ese archivo.`;
      const source = `Borrador anterior del archivo (datos):\n${pendingFile.text}\n\n${context}`;
      context = new TextDecoder().decode(new TextEncoder().encode(source).subarray(0,12000));
    }
    const tools = [], files = new Set(), previews=new Map();
    let responseText, stopped;
    try {
      for (const [index,target] of (targets.length ? targets : [undefined]).entries()) {
        const task = tasks[index];
        if (task) {
          task.state = 'En curso';
          saveChats();
          seiyaShowWorkflow();
          stopWorking.label(`${task.title} · ${index+1}/${tasks.length}`);
        }
        if (!await seiyaHistory.flush()) throw Error('history_unavailable');
        if(exact){
          const text=blocks.get(target);
          const project=workspace.id;
          const {id}=await seiyaTextRequest({operation:'preview_shell',project,path:target,text});
          if(!id || chat.workspace?.id!==project) throw Error('text_project_changed');
          const result=await seiyaTextRequest({operation:'confirm',project,id,confirmed:true});
          if(result.saved!==true) throw Error('text_unverified');
          const actual=await seiyaTextRequest({operation:'workspace_read',project,path:target,confirmed:true});
          if(actual.text!==text) throw Error('text_unverified');
          files.add(target);
          previews.set(target,{text,changes:[{kind:'added',text}]});
          task.state='Completada';
          if(!saveChats()) throw Error('history_unavailable');
          seiyaShowWorkflow();
          continue;
        }
        const reply = await seiyaTextRequest({
          operation:'workspace_coding',engine:seiyaEngine,chat:chat.id,project:workspace.id,model:seiyaModel.value,prompt:codingPrompt,context,
          write:writeRequested ? {target} : undefined,
        });
        responseText = reply.text;
        if (Array.isArray(reply.tools)) tools.push(...reply.tools);
        if (Array.isArray(reply.files)) for (const path of reply.files) files.add(path);
        for(const item of reply.previews??[]) {
          if(files.has(item.path) && typeof item.text==='string') previews.set(item.path,item);
        }
        if (!task) continue;
        task.state = reply.files?.includes(target) ? 'Completada' : 'Guardado no confirmado';
        saveChats();
        seiyaShowWorkflow();
        if (!reply.files?.includes(target)) {
          stopped = `No se confirmó ${target}. Las tareas pendientes no se ejecutaron.`;
          break;
        }
      }
    } catch (error) {
      if (error.message === 'text_project_changed') seiyaForgetWorkspace(chat, workspace);
      const task = tasks.find(candidate=>candidate.state === 'En curso');
      if (task) {
        task.state = 'Guardado no confirmado';
        saveChats();
        seiyaShowWorkflow();
      }
      const message = {
        text_destination_changed:'Ya existe un archivo con ese nombre. No se sobrescribió.',
        text_unverified:'No se pudo verificar el contenido guardado. Revisa la carpeta antes de continuar.',
        text_project_changed:'El workspace caducó. Vuelve a elegirlo.',
        opencode_not_installed:'Esta versión de Seiya no incluye el motor de herramientas. Puedes desactivarlo para seguir usando el chat.',
        ollama_model_not_installed:'Ese modelo ya no está disponible en Ollama. Actualiza la lista desde +.',
        opencode_turn_uncertain:'OpenCode no confirmó el resultado. Revisa el workspace; no se reenvió la solicitud.',
        operation_busy:'Seiya está ocupado. El mensaje sigue en el borrador.',
      }[error.message] ?? (exact ? 'No se pudo confirmar el archivo. Revisa la carpeta antes de continuar.' : 'No se pudo completar el turno con las herramientas integradas.');
      if (!files.size) throw Error(message);
      stopped = message;
    }
    const summary = writeRequested
      ? files.size ? `Guardé en el workspace:\n${[...files].map(path => `• ${workspace.path.replace(/\/$/u,'')}/${path}`).join('\n')}`
        : 'No se confirmó que se guardara ningún archivo en el workspace.'
      : responseText;
    if (draftRevision && files.has(pendingFile.path)) {
      previous.fileState = {result:'superseded',folder:workspace.path};
      seiyaFileCards.get(previous)?.update();
    }
    const content = [summary, stopped, tools.length && `Herramientas de OpenCode: ${tools.join(' → ')}.`].filter(Boolean).join('\n\n');
    if (!content) throw Error('OpenCode no devolvió un resultado.');
    return {ok:true,json:async()=>({choices:[{message:{content,previews}}],swarm:{}})};
  }
  let preview, previewText, text = '';
  const model = seiyaModel.value;
  const receipt = {chat:chat.id,request:crypto.randomUUID()};
  chat.lastReceipt = receipt;
  if (!saveChats() || !await seiyaHistory.flush()) throw Error('No se pudo guardar la referencia del envío.');
  stopWorking.label(companion ? `Esperando turno para ${model}…` : `Comprobando ${model}…`);
  $('status').textContent = '';
  try {
    const response = await fetch('api/ollama/chat', {
      method:'POST', credentials:'same-origin', redirect:'error',
      headers:{'Content-Type':'application/json'},
      body:JSON.stringify({model,engine:seiyaEngine,receipt, messages:payload.messages.map(({role,content})=>({role,content})), assistant_tools:!companion, ...(file ? {file_tool:true} : {})}),
    });
    if (!response.ok) {
      const data = await response.json().catch(() => null);
      if (data?.error === 'ollama_model_not_installed') throw Error('Ese modelo ya no está disponible. Actualiza la lista desde +.');
      if (data?.error === 'ollama_native_still_running') throw Error('El perfil avanzado está activo; este mensaje sigue en el borrador.');
      if (data?.error === 'operation_busy') throw Error('Seiya está procesando otra solicitud. Este mensaje sigue en el borrador.');
      if (data?.error === 'ollama_direct_result_uncertain') throw Error('La solicitud anterior sigue sin confirmarse. Esta no se envió y queda en el borrador.');
      if (data?.error === 'ollama_invalid_turn') throw Error('La conversación excede los límites del chat o contiene un mensaje no válido. Este mensaje sigue en el borrador.');
      throw Error('El motor no aceptó el mensaje. Revisa la conexión antes de volver a enviarlo.');
    }
    let proposal;
    const stopped=await readChatReply(response,'',receipt,part => {
      if (!preview) {
        stopWorking();
        preview = render('assistant','');
        previewText = document.createElement('span');
        preview.append(previewText);
        seiyaAddCopyButton(preview, () => text, 'top');
        $('status').textContent = `${model} está respondiendo…`;
      }
      text += part;
      previewText.textContent = text;
      $('scroll').scrollTop = $('scroll').scrollHeight;
    }, stage => stopWorking.label(stage), value => { proposal = value; });
    if(stopped){
      const content=text.trim() ? text : 'Respuesta detenida antes de recibir texto.';
      return {ok:true,json:async()=>({choices:[{message:{content,stopped:true}}],swarm:{}})};
    }
    if (file && (proposal?.filename !== file.path || proposal.content !== file.text
      || (proposal.folder && file.folder && proposal.folder !== file.folder)
      || (proposal.folder && file.namedFolder && proposal.folder.split('/').at(-1) !== file.namedFolder))) {
      throw Error('El modelo no propuso exactamente el archivo y texto pedidos. No se creó ningún archivo.');
    }
    if (proposal) {
      const fileProposal = {path:proposal.filename,text:proposal.content,folder:file?.folder ?? (file?.namedFolder ? undefined : proposal.folder),namedFolder:file?.namedFolder};
      return {ok:true, json:async()=>({choices:[{message:{content:seiyaLiteralFileReply,fileProposal}}],swarm:{},text_proposal:true})};
    }
    if (!text.trim()) throw Error('El motor terminó sin devolver texto.');
    if(companion && seiyaRunningPlan) seiyaRunningPlan.answered=true;
    return {ok:true, json:async()=>({choices:[{message:{content:text}}],swarm:{}})};
  } catch (error) {
    if (['ollama_file_tool_invalid','ollama_file_tool_not_called'].includes(error.message)) {
      throw Error(`${model} no devolvió una propuesta de archivo válida. No se escribió nada; el mensaje sigue en el borrador.`);
    }
    if (['ollama_generation_rejected','llamacpp_generation_rejected'].includes(error.message)) {
      throw Error(`El motor rechazó la solicitud para ${model}. El mensaje sigue en el borrador.`);
    }
    if (error.message==='llama_admission' || error.message==='llama_memory') throw Error('Carga detenida por la guarda de memoria o por otro proceso activo.');
    if (error.message.startsWith('llama_')) throw Error('No se pudo cargar el modelo. Comprueba el GGUF y la versión de llama-server.');
    if (error.message === 'ollama_direct_result_uncertain' || text) {
      throw Error('No se confirmó la respuesta. El mensaje sigue en el borrador y no se reenvió.');
    }
    throw error;
  } finally {
    preview?.remove();
  }
}
seiyaModel.replaceChildren(new Option('Buscando modelos…', ''));
storageBlocked = true;
for (const id of ['clear','newMobile','prompt','send']) $(id).disabled=true;
seiyaHistory.load('main',(note,error)=>{
  $('storageStatus').textContent=note;
  if (error) {storageBlocked=true; $('send').disabled=true; $('status').textContent=note;}
}).then(async ready=>{
  if (!ready) return;
  storageBlocked=false;
  for (const id of ['clear','newMobile','prompt']) $(id).disabled=false;
  seiyaDefaultEngine=JSON.parse(seiyaHistory.initial)?.defaultEngine;
  restoreChats();
  await seiyaLoadModels(null,true);
});
