// Explicit role assignments override the legacy pool for new plans.
const sessionPanel = document.createElement('section');
sessionPanel.className = 'seiya-session';
sessionPanel.setAttribute('aria-label','Sesión de trabajo');
sessionPanel.innerHTML = `
  <h2>Sesión de trabajo</h2><p data-role="workspace"></p><p data-role="model"></p>
  <button type="button" data-role="roles">Asignar modelos</button>
  <details><summary>Modelos de apoyo</summary><div data-role="workers"></div></details>
  <form><label>Objetivo de trabajo<textarea maxlength="4000" rows="3" required></textarea></label>
  <button data-role="start">Iniciar plan</button></form>
  <h3>Tareas</h3><p data-role="status" role="status"></p><ol></ol>
  <section data-role="file-section" hidden><h3>Archivos del último pedido</h3><ol data-role="files"></ol></section>
  <button data-role="pause" hidden>Pausar al terminar el turno</button>
  <button data-role="resume" hidden>Continuar plan</button>
  <button data-role="reset" hidden>Nuevo plan</button>`;
document.querySelector('main').after(sessionPanel);
const sessionField = name => sessionPanel.querySelector(`[data-role="${name}"]`);
const sessionGoal = sessionPanel.querySelector('textarea');
const sessionQuestion = document.createElement('form');
sessionQuestion.className = 'seiya-file-card seiya-plan-question';
sessionQuestion.setAttribute('aria-label','Pregunta del plan');
sessionQuestion.innerHTML = `<p></p><button type="button" data-allow>Permitir lectura una vez</button>
  <button type="button" data-deny>No permitir</button>
  <label>Tu respuesta<textarea maxlength="4000" rows="2" required></textarea></label>
  <button>Responder y continuar</button>`;
const questionLabel = sessionQuestion.querySelector('p');
const questionAnswer = sessionQuestion.querySelector('textarea');
const questionAllow = sessionQuestion.querySelector('[data-allow]');
const questionDeny = sessionQuestion.querySelector('[data-deny]');
let seiyaRunningPlan, panelChat, workerKey, tasksKey, questionKey, readingPlanFile = false;

function seiyaShowWorkflow() {
  const chat = activeChat(), run = chat?.workflow;
  const current = Boolean(seiyaRunningPlan && seiyaRunningPlan.chat === chat);
  const fileTasks = chat?.fileTasks ?? [];
  sessionField('file-section').hidden = !fileTasks.length;
  sessionField('files').replaceChildren(...fileTasks.map(task => {
    const item = document.createElement('li');
    item.textContent = `${task.title} · ${task.state}`;
    return item;
  }));
  const locked = Boolean(seiyaRunningPlan) || readingPlanFile || busy || !seiyaModelAvailable || storageBlocked;
  if (panelChat !== chat) { panelChat = chat; sessionGoal.value = chat?.workflowGoal ?? ''; }
  const models = seiyaRoles ? [seiyaRoles.workerName] : Array.from(seiyaModel.options, option => option.value).filter(Boolean);
  const selected = run?.workers ?? (seiyaWorkerEngine ? models : chat?.workflowWorkers ?? []);
  const key = JSON.stringify([chat?.id, models, selected, Boolean(run),Boolean(seiyaRoles)]);
  if (key !== workerKey) {
    workerKey = key;
    const box = sessionField('workers');
    box.replaceChildren();
    for (const model of run ? selected : models) {
      const label = document.createElement('label');
      const checkbox = document.createElement('input');
      checkbox.type = 'checkbox';
      checkbox.value = model;
      checkbox.checked = selected.includes(model);
      checkbox.disabled = Boolean(run || seiyaWorkerEngine);
      checkbox.onchange = () => {
        chat.workflowWorkers = [...box.querySelectorAll('input:checked')].map(input => input.value);
        saveChats();
      };
      label.append(checkbox, document.createTextNode(model));
      box.append(label);
    }
    if (!box.childNodes.length) box.textContent = 'Sin modelos de apoyo.';
  }
  sessionField('workspace').textContent = `Workspace: ${chat?.workspace?.path ?? 'Sin elegir'}`;
  sessionField('roles').hidden=$('checkRuntime').textContent!=='Cambiar motor';
  sessionField('roles').disabled=Boolean(seiyaRunningPlan) || readingPlanFile || busy || seiyaInventoryBusy;
  sessionField('model').textContent = `Orquestador: ${run?.orchestrator ?? (seiyaModel.value || 'Sin elegir')}` +
    (selected.length ? ` · Trabajador: ${selected.join(', ')}` : '');
  sessionGoal.form.hidden = Boolean(run);
  sessionField('start').disabled = locked || !seiyaModel.value || !chat?.workspace;
  sessionField('pause').hidden = !current;
  sessionField('pause').disabled = Boolean(seiyaRunningPlan?.pause);
  sessionField('resume').hidden = !run || current || ['done','question'].includes(run.state);
  sessionField('resume').disabled = locked;
  sessionField('reset').hidden = !run || current;
  sessionField('reset').disabled = readingPlanFile || Boolean(seiyaRunningPlan);
  sessionField('status').textContent = !run ? 'Indica un objetivo para preparar el plan.'
    : run.state === 'question' ? 'Esperando tu decisión en el chat.'
      : run.state === 'running' && !current ? 'Plan interrumpido. Puedes continuarlo.' : run.status;
  const taskKey = JSON.stringify([chat?.id, run?.tasks]);
  if (taskKey !== tasksKey) {
    tasksKey = taskKey;
    const list = sessionPanel.querySelector('ol');
    list.replaceChildren();
    for (const task of run?.tasks ?? []) {
      const item = document.createElement('li');
      const title = document.createElement('span');
      title.textContent = `${task.title} · ${task.done ? 'Completada' : task.model ? `Iniciada · ${task.model}` : 'Pendiente'}`;
      item.append(title);
      if (task.result) {
        const detail = document.createElement('details'), summary = document.createElement('summary'), result = document.createElement('pre');
        summary.textContent = 'Ver resultado';
        result.textContent = task.result;
        detail.append(summary,result);
        item.append(detail);
      }
      list.append(item);
    }
  }
  if (run?.state !== 'question') { sessionQuestion.remove(); questionKey = null; return; }
  const nextQuestion = JSON.stringify([chat.id,run.question,run.filename]);
  if (questionKey !== nextQuestion) {
    questionKey = nextQuestion;
    questionAnswer.value = '';
    const worker = run.tasks.find(task => !task.done)?.model ?? run.orchestrator;
    questionLabel.textContent = run.filename
      ? `¿Permites que ${worker} lea ${run.workspace.replace(/\/$/u,'')}/${run.filename} una vez? ${run.question}`
      : run.question;
  }
  questionAllow.hidden = !run.filename;
  questionDeny.hidden = !run.filename;
  for (const button of sessionQuestion.querySelectorAll('button')) button.disabled = locked;
  if (!sessionQuestion.isConnected) {
    $('history').append(sessionQuestion);
    sessionQuestion.scrollIntoView({block:'nearest'});
  }
}

sessionField('roles').onclick=()=>seiyaLoadModels();
sessionGoal.oninput = () => {
  activeChat().workflowGoal = sessionGoal.value;
  saveChats();
};
sessionGoal.form.onsubmit = event => {
  event.preventDefault();
  const chat = activeChat();
  const goal = sessionGoal.value.trim();
  if (!goal || sessionField('start').disabled) return;
  const workers = [...sessionField('workers').querySelectorAll('input:checked')].map(input => input.value);
  chat.workflow = {goal, workspace:chat.workspace.path, orchestrator:seiyaModel.value, workers, paired:Boolean(seiyaRoles),
    roles:seiyaRoles ? {mind:seiyaRoles.mind,worker:seiyaRoles.worker} : undefined, tasks:[]};
  seiyaRunWorkflow(chat);
};
sessionField('pause').onclick = () => { if (seiyaRunningPlan) seiyaRunningPlan.pause = true; seiyaShowWorkflow(); };
sessionField('resume').onclick = () => seiyaRunWorkflow(activeChat());
sessionField('reset').onclick = () => {
  if (seiyaRunningPlan || readingPlanFile) return;
  delete activeChat().workflow;
  saveChats();
  seiyaShowWorkflow();
};
function answerWorkflow(chat, answer, approvedFile) {
  const run = chat?.workflow, step = run?.tasks.find(task => !task.done);
  if (run?.state !== 'question' || !step || seiyaRunningPlan || busy) return;
  (step.decisions ??= []).push({pregunta:run.question, respuesta:answer});
  delete step.result;
  delete run.question;
  delete run.filename;
  run.state = 'paused';
  seiyaRunWorkflow(chat, approvedFile);
}
sessionQuestion.onsubmit = event => {
  event.preventDefault();
  if (questionAnswer.value.trim() && !readingPlanFile) answerWorkflow(activeChat(), questionAnswer.value.trim());
};
questionDeny.onclick = () => {
  const chat = activeChat();
  if (!questionDeny.disabled && chat?.workflow?.filename) answerWorkflow(chat,'No autorizo leer este archivo.');
};
questionAllow.onclick = async () => {
  const chat = activeChat(), run = chat?.workflow, filename = run?.filename;
  const project = chat?.workspace;
  if (questionAllow.disabled || !filename) return;
  if (project?.path !== run.workspace) {
    questionLabel.textContent = `Selecciona de nuevo el workspace ${run.workspace} para permitir la lectura.`;
    return;
  }
  readingPlanFile = true;
  seiyaComposerState();
  try {
    const {text} = await seiyaTextRequest({operation:'workspace_read',project:project.id,path:filename,confirmed:true});
    if (typeof text !== 'string') throw Error('workflow_invalid');
    answerWorkflow(chat, `Lectura autorizada una vez: ${filename}.`, {nombre:filename, contenido:text});
  } catch (error) {
    if (error.message === 'text_project_changed') seiyaForgetWorkspace(chat, project);
    if (chat === activeChat()) questionLabel.textContent = `No se pudo leer ${filename}. Puedes reintentar o escribir una respuesta.`;
  } finally {
    readingPlanFile = false;
    seiyaComposerState();
  }
};

async function seiyaWorkflowTurn(model, workflow, details) {
  const control=seiyaRunningPlan;
  const paired=control.chat.workflow.paired && workflow==='work';
  const response = await fetch('api/ollama/chat', {
    method:'POST', credentials:'same-origin', redirect:'error',
    headers:{'Content-Type':'application/json'},
    body:JSON.stringify({model, engine:paired?seiyaWorkerEngine:seiyaEngine,
      ...(paired?{worker_chat:control.chat.id}:{}), workflow, messages:[{role:'user',content:JSON.stringify(details)}]}),
  });
  if (!response.ok) throw Error((await response.json().catch(() => null))?.error ?? 'workflow_unavailable');
  let text = '';
  if(paired){
    control.reply=null;
    control.chatOpen=true;
    seiyaComposerState();
  }
  try {
    await readReply(response, part => { text += part; });
  } catch(error) {
    if(error.message==='worker_yielded' && control.reply){
      control.chat.workflow.status='Tarea pausada para responder a tu pregunta.';
      seiyaShowWorkflow();
    }
    throw error;
  } finally {
    if(paired){
      control.chatOpen=false;
      seiyaComposerState();
      await control.reply;
    }
  }
  if (!text.trim() || new TextEncoder().encode(text).length > 16000) throw Error('workflow_invalid');
  return text;
}

async function seiyaRunWorkflow(chat, approvedFile) {
  const run = chat?.workflow;
  if (!run || busy || seiyaRunningPlan || ['done','question'].includes(run.state)) return;
  const control = {chat, pause:false};
  seiyaRunningPlan = control;
  async function persist(status) {
    run.state = 'running';
    run.status = status;
    if (!saveChats() || !await seiyaHistory.flush()) throw Error('workflow_storage');
    seiyaComposerState();
  }
  function checkWorkspace() {
    if (chat.workspace?.path !== run.workspace) throw Error('workflow_workspace');
    if (chat.chatImagePending || chat.imagePending) throw Error('operation_busy');
  }
  try {
    checkWorkspace();
    if(run.paired && (!seiyaWorkerEngine || seiyaRoles?.orchestrator!==run.orchestrator ||
        seiyaRoles.workerName!==run.workers[0] || (run.roles &&
        (seiyaRoles.mind!==run.roles.mind || seiyaRoles.worker!==run.roles.worker)))) throw Error('pair_missing');
    if (!run.tasks.length) {
      await persist('El orquestador está preparando el plan…');
      const {tasks} = JSON.parse(await seiyaWorkflowTurn(run.orchestrator,'plan',{objetivo:run.goal}));
      if (!Array.isArray(tasks) || !tasks.length || tasks.length > 8
        || tasks.some(title => typeof title !== 'string' || !title.trim() || title.length > 240)) throw Error('workflow_invalid');
      run.tasks = tasks.map(title => ({title}));
      await persist('Plan preparado.');
    }
    for (const [index, task] of run.tasks.entries()) {
      if (task.done) continue;
      if (control.pause) break;
      checkWorkspace();
      const workers = run.workers.length ? run.workers : [run.orchestrator];
      task.model = workers[index % workers.length];
      const context = {
        objetivo:run.goal, tarea:task.title,
        anteriores:run.tasks.slice(0,index).map(previous => ({tarea:previous.title, resultado:previous.result.slice(0,600)})),
        decisiones:task.decisions ?? [],
      };
      if (!task.result) {
        while(!task.result && !control.pause){
          checkWorkspace();
          await persist(`Tarea ${index+1}/${run.tasks.length} · ${task.model} está trabajando…`);
          try {
            task.result = await seiyaWorkflowTurn(task.model,'work',{...context,archivo_autorizado:approvedFile});
          } catch(error) {
            // Only replay a confirmed interruption of this text-only work step.
            if(error.message!=='worker_yielded' || !control.reply || !control.answered ||
              approvedFile || storageBlocked || activeChat()!==chat) throw error;
          }
        }
        if(!task.result) break;
        approvedFile = undefined;
        await persist(`Tarea ${index+1} preparada para revisión.`);
      }
      if (control.pause) break;
      checkWorkspace();
      await persist(`El orquestador está revisando la tarea ${index+1}…`);
      const review = JSON.parse(await seiyaWorkflowTurn(run.orchestrator,'review',{...context,resultado:task.result}));
      if (review?.decision === 'complete') {
        task.done = true;
        await persist(`Tarea ${index+1} completada.`);
        continue;
      }
      if (!['ask','read'].includes(review?.decision) || typeof review.question !== 'string'
        || !review.question.trim() || review.question.length > 1200) throw Error('workflow_invalid');
      if ((task.decisions?.length ?? 0) >= 4) throw Error('workflow_limit');
      if (review.decision === 'read') {
        if (typeof review.filename !== 'string' || review.filename.length > 512
          || !review.filename.split('/').every(part => /^[\p{L}\d_-][\p{L}\d_. -]{0,254}$/u.test(part))) throw Error('workflow_invalid');
        run.filename = review.filename;
      }
      run.question = review.question;
      run.state = 'question';
      return;
    }
    run.state = run.tasks.every(task => task.done) ? 'done' : 'paused';
    run.status = run.state === 'done' ? 'Plan completado.' : 'Plan pausado.';
  } catch (error) {
    run.state = 'paused';
    run.status = {
      workflow_storage:'No se pudo guardar el plan.',
      pair_missing:'Vuelve a asignar los modelos originales de este plan para continuar.',
      llama_memory:'Plan pausado por presión de memoria.',
      worker_yielded:'Tarea pausada. Pulsa Continuar plan para retomarla.',
      llama_admission:'No se pudo reservar el motor local. El plan quedó pausado.',
      workflow_workspace:'El workspace cambió. Selecciona de nuevo el workspace del plan para continuar.',
      workflow_limit:'Esta tarea sigue bloqueada. Revisa el objetivo antes de empezar otro plan.',
      operation_busy:'Seiya está ocupado. Puedes continuar el plan cuando termine.',
      ollama_model_not_installed:'Un modelo del plan ya no está disponible.',
      ollama_direct_result_uncertain:'No se confirmó el último turno de Ollama. El plan quedó pausado.',
    }[error.message] ?? 'No se pudo confirmar el resultado del modelo. El plan quedó pausado.';
  } finally {
    seiyaRunningPlan = null;
    saveChats();
    seiyaComposerState();
  }
}
