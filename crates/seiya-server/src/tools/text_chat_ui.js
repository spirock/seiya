const seiyaFileCards = new WeakMap();
let seiyaWorkspacePicking = false;

const seiyaAllowed = new WeakSet();
async function seiyaPermission(chat,workspace,remember) {
  const result=await seiyaTextRequest({operation:'workspace_check',chat:chat.id,project:workspace.id,remember});
  if(result.allowed) seiyaAllowed.add(workspace);
  else seiyaAllowed.delete(workspace);
  return result.allowed;
}

function seiyaCanWriteWorkspace(workspace) {
  return seiyaAllowed.has(workspace);
}

async function seiyaAskToWrite(workspace, prompt, inferred=false) {
  if (await seiyaPermission(activeChat(),workspace) && !inferred) return true;
  return new Promise(resolve => {
    const card = document.createElement('section');
    card.className = 'seiya-file-card';
    card.setAttribute('aria-label','Permiso de escritura');
    const question = document.createElement('strong');
    question.textContent = `¿Permites que Seiya cree o modifique archivos en ${workspace.path}?`;
    const request = document.createElement('p');
    request.textContent = prompt;
    card.append(question, request);
    for (const [label, decision] of [
      ['Permitir una vez','once'],
      ['Permitir siempre en este workspace','always'],
      ['No permitir','deny'],
    ]) {
      const option = document.createElement('button');
      option.type = 'button';
      option.textContent = label;
      option.onclick = async () => {
        card.remove();
        if (decision === 'always') {
          try { await seiyaPermission(activeChat(),workspace,true); }
          catch { $('status').textContent = 'No se pudo recordar el permiso. Se aplicará solo a este pedido.'; }
        }
        resolve(decision !== 'deny');
      };
      card.append(option);
    }
    $('history').append(card);
    card.scrollIntoView({block:'nearest'});
    card.querySelector('button').focus();
  });
}

function seiyaAskForWorkspace(chat) {
  return new Promise(resolve => {
    const card = document.createElement('section');
    card.className = 'seiya-file-card';
    card.setAttribute('aria-label','Carpeta para guardar los archivos');
    const status = document.createElement('p');
    status.textContent = '¿En qué workspace quieres guardar los archivos de este pedido?';
    status.setAttribute('role','status');
    const choose = document.createElement('button');
    const cancel = document.createElement('button');
    choose.type = cancel.type = 'button';
    choose.textContent = 'Elegir carpeta';
    cancel.textContent = 'Cancelar';
    card.append(status,choose,cancel);
    $('history').append(card);
    card.scrollIntoView({block:'nearest'});
    choose.focus();
    const finish = project => { card.remove(); resolve(project); };
    cancel.onclick = () => finish(null);
    choose.onclick = async () => {
      choose.disabled = cancel.disabled = true;
      try { finish(await seiyaSelectWorkspace(chat)); }
      catch {
        status.textContent = 'No se eligió una carpeta. Puedes elegir otra vez o cancelar.';
        choose.disabled = cancel.disabled = false;
        choose.focus();
      }
    };
  });
}

async function seiyaSelectWorkspace(chat) {
  if (!chat || seiyaWorkspacePicking) throw Error('text_busy');
  seiyaWorkspacePicking = true;
  seiyaWorkspaceButton.disabled = true;
  try {
    const {project} = await seiyaTextRequest({operation:'workspace_select',chat:chat.id});
    chat.workspace = project;
    saveChats();
    return project;
  } finally {
    seiyaWorkspacePicking = false;
    seiyaComposerState();
  }
}

function seiyaChatFile(message, previous) {
  if (message?.role !== 'assistant' || message.stopped) return null;
  const file = message.fileProposal ?? (message.content === seiyaLiteralFileReply
    ? seiyaLiteralFile(previous?.content) : null);
  return typeof file?.path === 'string' && typeof file?.text === 'string' ? file : null;
}

function seiyaFileMatchesWorkspace(file, selection) {
  return selection && (!file.folder || file.folder === selection.path)
    && (!file.namedFolder || file.namedFolder === selection.path.split('/').at(-1));
}

// Keep source snapshots out of the model context and the persisted chat.
const seiyaWrittenCode=new WeakMap();
function seiyaShowChanges(code,changes){
  code.className='seiya-diff';
  const rows=document.createDocumentFragment();
  for(const {kind,text} of changes){
    for(const line of text.match(/[^\n]*\n|[^\n]+$/gu)??[]){
      const row=document.createElement('span');
      row.className=`seiya-line-${kind}`;
      row.textContent=line;
      rows.append(row);
    }
  }
  code.replaceChildren(rows);
}
function seiyaRenderWrittenCode(bubble,message){
  if(!message.content.startsWith('Guardé en el workspace:\n• ')) return;
  const chat=activeChat(), workspace=chat?.workspace;
  if(!workspace?.path) return;
  const prefix=`• ${workspace.path.replace(/\/$/u,'')}/`;
  const lines=message.content.split('\n');
  const paths=[];
  for(const line of lines.slice(1)){
    if(!line.startsWith(prefix)) break;
    const path=line.slice(prefix.length);
    if(!path || path.split('/').some(part=>!part || part.startsWith('.'))) return;
    paths.push(path);
  }
  if(!paths.length || paths.length>8) return;
  bubble.lastChild.textContent=lines[0];
  for(const path of paths){
    const panel=document.createElement('details');
    panel.className='seiya-written-code';
    const summary=document.createElement('summary');
    const filename=document.createElement('code');
    filename.textContent=path;
    filename.title=prefix.slice(2)+path;
    const snapshot=seiyaWrittenCode.get(message)?.get(path);
    let text=snapshot?.text;
    const saved=typeof text==='string';
    summary.append(filename,saved?' · Ver código guardado':' · Leer código actual');
    const bar=document.createElement('div');
    const caption=document.createElement('span');
    caption.textContent=saved?'Al guardar':'Contenido actual del workspace';
    const copy=seiyaCopyIcon('code');
    copy.title='Copiar código';
    copy.setAttribute('aria-label',`Copiar código de ${path}`);
    copy.disabled=!saved;
    copy.onclick=async()=>{
      try { await navigator.clipboard.writeText(text); $('status').textContent='Código copiado.'; }
      catch { $('status').textContent='No se pudo copiar el código.'; }
    };
    const pre=document.createElement('pre'), code=document.createElement('code');
    code.textContent=text??'';
    pre.tabIndex=0;
    pre.append(code);
    bar.append(caption,copy);
    panel.append(summary,bar,pre);
    let loading=false;
    panel.ontoggle=async()=>{
      if(!panel.open || loading) return;
      if(saved){
        if(snapshot.changes && !code.classList.contains('seiya-diff')) seiyaShowChanges(code,snapshot.changes);
        return;
      }
      loading=true;
      copy.disabled=true;
      code.textContent='Leyendo…';
      try {
        if(activeChat()!==chat || chat.workspace?.id!==workspace.id) throw Error();
        const result=await seiyaTextRequest({operation:'workspace_read',project:workspace.id,path,confirmed:true});
        if(typeof result.text!=='string' || chat.workspace?.id!==workspace.id) throw Error();
        code.textContent=text=result.text;
        copy.disabled=false;
      } catch {
        code.textContent='No se pudo leer este archivo. Comprueba el workspace y el límite de 32 KiB.';
      } finally { loading=false; }
    };
    bubble.append(panel);
  }
  const tail=lines.slice(paths.length+1).join('\n').trim();
  const repeated=/^Herramientas de OpenCode: (write|edit)(?: → \1)+\.$/u.exec(tail);
  if(repeated){
    const detail=document.createElement('details'), summary=document.createElement('summary');
    summary.textContent=`OpenCode · ${repeated[1]} × ${tail.split(' → ').length}`;
    detail.append(summary,document.createTextNode(tail));
    bubble.append(detail);
  } else if(tail) bubble.append(document.createTextNode(tail));
}

function seiyaRenderChatMessage(message, previous) {
  const bubble = render(message.role, message.content);
  if(message.role==='assistant') seiyaRenderWrittenCode(bubble,message);
  if (message.stopped) bubble.querySelector('.label').textContent='Seiya · respuesta detenida';
  if (message.role === 'assistant') seiyaAddCopyButton(bubble, () => message.content, 'top');
  const file = seiyaChatFile(message, previous);
  if (file) {
    if (!seiyaFileCards.has(message)) seiyaFileCards.set(message, seiyaFileCard(message, file, activeChat()));
    bubble.append(seiyaFileCards.get(message).card);
  }
  if (message.role === 'assistant') seiyaAddCopyButton(bubble, () => message.content, 'bottom');
}

function seiyaCopyIcon(position) {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = `seiya-copy seiya-copy-${position}`;
  button.innerHTML = '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7"><rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/></svg>';
  return button;
}

function seiyaAddCopyButton(bubble, value, position) {
  const button=seiyaCopyIcon(position);
  const positionName = position === 'top' ? 'arriba' : 'abajo';
  const description = `Copiar respuesta (${positionName})`;
  button.setAttribute('aria-label',description);
  button.title = 'Copiar respuesta';
  button.onclick = async () => {
    try {
      await navigator.clipboard.writeText(value());
      $('status').textContent = 'Respuesta copiada.';
    } catch {
      $('status').textContent = 'No se pudo copiar la respuesta.';
    }
  };
  bubble.classList.add('seiya-copyable');
  bubble.append(button);
}

function seiyaFileCard(message, file, chat) {
  const card = document.createElement('section');
  card.className = 'seiya-file-card';
  card.setAttribute('aria-label', `Propuesta de archivo: ${file.path}`);
  const question = document.createElement('strong');
  const target = document.createElement('p');
  const content = document.createElement('pre');
  content.className = 'seiya-file-content';
  content.textContent = file.text;
  const status = document.createElement('p');
  status.setAttribute('role', 'status');
  const pick = document.createElement('button');
  const save = document.createElement('button');
  const cancel = document.createElement('button');
  for (const button of [pick, save, cancel]) button.type = 'button';
  save.textContent = 'Crear archivo';
  cancel.textContent = 'Cancelar';
  card.append(question, target, content, status, pick, save, cancel);

  let pending = false;
  const matches = selection => seiyaFileMatchesWorkspace(file, selection);
  function update() {
    const state = message.fileState;
    const ready = matches(chat.workspace);
    question.hidden = Boolean(state);
    question.textContent = ready ? '¿Confirmas que Seiya cree este archivo?' : '¿Quieres crear este archivo?';
    const folder = state?.folder ?? file.folder ?? file.namedFolder ?? chat.workspace?.path;
    target.textContent = folder ? `${folder.replace(/\/$/u, '')}/${file.path}` : file.path;
    save.hidden = Boolean(state) || !ready;
    pick.hidden = Boolean(state) || Boolean(ready);
    pick.textContent = chat.workspace ? 'Cambiar workspace' : 'Elegir workspace';
    cancel.hidden = Boolean(state);
    for (const button of [pick, save, cancel]) button.disabled = pending;
    if (state?.result === 'superseded') status.textContent = 'Este borrador fue reemplazado por el archivo guardado en un mensaje posterior.';
  }
  function showResult() {
    const state = message.fileState;
    if (state?.result === 'saved') status.textContent = `Archivo creado: ${target.textContent}`;
    if (state?.result === 'cancelled') status.textContent = 'Propuesta cancelada. No se creó el archivo.';
    if (state?.result === 'uncertain') status.textContent = 'No se confirmó el guardado. Comprueba la carpeta antes de intentarlo de nuevo.';
  }
  function action(button, run) {
    button.onclick = async () => {
      if (pending || message.fileState) return;
      pending = true;
      status.textContent = '';
      update();
      try { await run(); }
      finally { pending = false; update(); showResult(); }
    };
  }
  action(pick, async () => {
    try {
      const selected = await seiyaSelectWorkspace(chat);
      if (!matches(selected)) {
        status.textContent = `La ruta solicitada no está en este workspace. Elige ${file.folder ?? file.namedFolder} o pide un nombre sin ruta.`;
        return;
      }
      status.textContent = file.path.includes('/')
        ? 'Revisa la ruta y el contenido. Al confirmar, Seiya creará las carpetas que falten.'
        : 'Revisa la ruta y el contenido antes de confirmar.';
    } catch (error) {
      status.textContent = error.message === 'text_picker_cancelled' ? 'No se eligió ninguna carpeta.'
        : 'No se pudo elegir el workspace.';
    }
  });
  action(save, async () => {
    const project = chat.workspace;
    if (!matches(project)) return;
    let id;
    try {
      ({id} = await seiyaTextRequest({operation:'preview_shell', project:project.id, path:file.path, text:file.text}));
      if (project.id !== chat.workspace?.id) throw Error('text_project_changed');
    } catch (error) {
      if (error.message === 'text_project_changed') seiyaForgetWorkspace(chat, project);
      status.textContent = 'No se pudo preparar el guardado. Comprueba el workspace.';
      return;
    }
    // Persist the pending result before the write so a reload cannot offer
    // another confirmation for an operation that may already have succeeded.
    message.fileState = {result:'uncertain', folder:project.path};
    if (!saveChats() || !await seiyaHistory.flush()) {
      delete message.fileState;
      status.textContent = 'No se pudo guardar el estado del chat. No se solicitó crear el archivo.';
      return;
    }
    try {
      const result = await seiyaTextRequest({operation:'confirm', project:project.id, id, confirmed:true});
      if (result.saved === true) message.fileState.result = 'saved';
    } catch (error) {
      if (['text_project_changed','text_preview_unavailable','text_destination_changed','text_busy'].includes(error.message)) {
        delete message.fileState;
        if (error.message === 'text_project_changed') seiyaForgetWorkspace(chat, project);
        status.textContent = error.message === 'text_destination_changed' ? 'El archivo ya existe. No se sobrescribió.'
          : 'La propuesta ya no se pudo confirmar. Vuelve a elegir la carpeta.';
      }
    }
    saveChats();
  });
  action(cancel, () => {
    message.fileState = {result:'cancelled'};
    saveChats();
  });
  update();
  showResult();
  return {card, update};
}

function seiyaForgetWorkspace(chat, project) {
  if (chat?.workspace?.id !== project?.id) return;
  delete chat.workspace;
  saveChats();
  seiyaComposerState();
}
