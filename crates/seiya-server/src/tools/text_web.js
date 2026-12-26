// Only a user action can request a preview or confirm an exact proposal.
const $ = id => document.getElementById(id);
let project, proposal, comparison, expectedFolder, namedFolder, shell = false, canEdit = false, canUndo = false, busy = false;
try {
  const key = 'seiya.text-draft.v1';
  const draft = JSON.parse(sessionStorage.getItem(key));
  sessionStorage.removeItem(key);
  if (typeof draft?.text === 'string' && typeof draft?.path === 'string' && Date.now() <= draft.expires) {
    $('filename').value = draft.path;
    $('content').value = draft.text;
    if (typeof draft.folder === 'string') expectedFolder = draft.folder;
    if (typeof draft.namedFolder === 'string') namedFolder = draft.namedFolder;
    shell = draft.shell === true;
  }
} catch {}
const messages = {
  text_busy: 'Hay otra operación en curso. No se repitió esta solicitud.',
  text_picker_cancelled: 'No se seleccionó ninguna carpeta.',
  text_picker_timeout: 'Se agotó el tiempo para elegir carpeta.',
  text_project_invalid: 'No se pudo abrir la carpeta elegida.',
  text_project_changed: 'La carpeta cambió. Vuelve a elegirla.',
  text_preview_unavailable: 'La propuesta caducó o ya no está disponible.',
  text_destination_changed: 'El archivo ya existe. No se sobrescribió.',
  text_comparison_unavailable: 'No se pudo leer un archivo de texto válido con ese nombre.',
  text_comparison_too_many_lines: 'El archivo y el borrador tienen demasiadas líneas para comparar.',
  text_no_changes: 'El archivo ya contiene este texto.',
  text_edit_failed: 'No se pudo aplicar la edición; comprueba el archivo.',
  text_edit_conflict: 'El archivo cambió. Vuelve a revisar la edición antes de guardar.',
  text_edit_unsupported: 'Solo se pueden editar archivos de texto normales, sin permisos de ejecución ni enlaces físicos adicionales.',
  text_edit_result_unknown: 'No se pudo confirmar la edición. Comprueba el archivo y la copia .seiya-… .bak en la carpeta antes de continuar.',
  text_undo_unavailable: 'Ya no hay una edición disponible para deshacer.',
  invalid_project_relative_path: 'Escribe solo un nombre de archivo válido.',
  unsupported_text_scope: 'Usa un nombre sin subcarpetas.',
  unsupported_text_file: 'El nombre debe terminar en .md o .txt.',
  invalid_text_contents: 'El texto supera el límite de 32 KiB o no es válido.',
};
function matchesFolder() {
  if (!project) return false;
  if (expectedFolder) return expectedFolder === project.path;
  return !namedFolder || namedFolder === project.path.split('/').at(-1);
}
function render() {
  $('select').disabled = busy;
  $('reset').disabled = busy || !project;
  $('editor').disabled = busy || !matchesFolder() || Boolean(proposal);
  $('save').disabled = busy || !proposal;
  $('save').textContent = proposal?.undoing ? 'Confirmar restauración' : proposal?.editing ? 'Confirmar edición' : proposal?.shell ? 'Crear archivo con el shell' : 'Guardar archivo nuevo';
  $('edit').hidden = !canEdit;
  $('undo').hidden = !canUndo;
  $('cancel').disabled = busy || !proposal;
  $('project').textContent = expectedFolder || namedFolder
    ? `Carpeta solicitada: ${expectedFolder ?? namedFolder}${project ? ` · Elegida: ${project.path}` : ''}`
    : project?.path ?? 'Sin carpeta seleccionada.';
  $('review').hidden = !proposal;
  $('target').textContent = proposal ? `${project.path}/${proposal.preview.path}` : '';
  $('preview').textContent = proposal?.editing ? '' : proposal?.preview.text ?? '';
  const diff = proposal?.comparison ?? comparison;
  $('comparison').hidden = !diff;
  $('diff').replaceChildren();
  for (const change of diff?.changes ?? []) {
    const marker = {added:'+ ', removed:'− ', context:'  '}[change.kind];
    if (!marker) continue;
    const lines = change.text.match(/[^\n]*\n|[^\n]+$/g) || [];
    $('diff').append(document.createTextNode(lines.map(line=>marker+line).join('')));
  }
}
const request = frame => seiyaTextRequest(frame, '../api/tools/text');
function action(id, run, fallback) {
  $(id).onclick = async () => {
    if (busy) return;
    busy = true;
    comparison = null;
    $('status').textContent = '';
    render();
    try { await run(); }
    catch (error) {
      if (error.message === 'text_project_changed') { project = null; proposal = null; canEdit = false; canUndo = false; }
      $('status').textContent = Object.hasOwn(messages, error.message) ? messages[error.message] : fallback;
    } finally { busy = false; render(); }
  };
}
action('select', async () => {
  project = null;
  proposal = null;
  canEdit = false;
  canUndo = false;
  // Keep the draft, but never carry an approval into a different folder.
  const result = await request({operation:'select'});
  project = result.project;
  canEdit = result.editing === true;
  if (!matchesFolder()) {
    $('status').textContent = 'Elige la carpeta indicada en el mensaje para preparar el guardado.';
  }
}, 'No se pudo elegir la carpeta.');
action('reset', async () => {
  project = null;
  proposal = null;
  canEdit = false;
  canUndo = false;
  await request({operation:'reset'});
}, 'No se confirmó que se quitara la selección del servidor.');
action('prepare', async () => {
  proposal = await request({operation:shell ? 'preview_shell' : 'preview', project:project.id, path:$('filename').value, text:$('content').value});
}, 'No se pudo preparar la propuesta.');
action('compare', async () => {
  comparison = await request({operation:'compare', project:project.id, path:$('filename').value, text:$('content').value});
}, 'No se pudo comparar el texto.');
action('edit', async () => {
  proposal = await request({operation:'edit', project:project.id, path:$('filename').value, text:$('content').value});
}, 'No se pudo revisar la edición.');
action('undo', async () => {
  proposal = await request({operation:'undo', project:project.id});
}, 'No se pudo preparar la restauración.');
for (const id of ['filename','content']) {
  $(id).oninput = () => { if (comparison) { comparison = null; render(); } };
}
action('cancel', async () => {
  const id = proposal.id;
  proposal = null;
  await request({operation:'cancel', project:project.id, id});
}, 'No se confirmó la cancelación. No se solicitó guardar.');
action('save', async () => {
  const {id, preview, editing, undoing} = proposal;
  proposal = null;
  const result = await request({operation:'confirm', project:project.id, id, confirmed:true});
  if (result.saved !== true) throw new Error('text_result_unknown');
  if (editing) canUndo = !undoing;
  $('status').textContent = `Archivo ${undoing ? 'restaurado' : 'guardado'}: ${preview.path}${result.backup ? ` · Copia anterior: ${result.backup}` : ''}`;
}, 'No se pudo confirmar el guardado. Comprueba la carpeta antes de crear otra propuesta.');
