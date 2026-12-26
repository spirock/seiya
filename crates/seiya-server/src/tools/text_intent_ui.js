// Literal file requests can be prepared without asking the model for commands.
function seiyaLiteralFile(message) {
  const match = /^(?:¿\s*)?(?:por favor[,:]?\s+)?(?:(?:quiero|necesito)\s+que\s+|(?:puedes|podrías)\s+)?(?:crea(?:me|r|s)?|créame|escribe|escribir|escribas|guarda(?:r|s)?|guardes)\s+(?:un archivo(?:\s+de texto)?\s+(?:(?:llamado|con nombre)\s+)?)?(?<target>`[^`\r\n]+`|"[^"\r\n]+"|[^\s]+)(?:(?:\s*,)?\s+en\s+(?<folder>\/[^\s,]+|(?:(?:la|mi)\s+)?carpeta\s+[\p{L}\d_.-]+))?(?:\s*,)?\s+(?<connector>con\s+(?:el\s+)?(?:texto|contenido)|que\s+diga|con)\s*:?\s*(?<body>[\s\S]+)$/iu.exec(message ?? '');
  if (!match) return null;
  const target = match.groups.target.replace(/^([`"])(.*)\1$/u,'$2');
  const file = /^(?:(?<directory>\/(?:[^/\u0000-\u001f]+\/)*))?(?<path>(?:[\p{L}\d_-][\p{L}\d_.-]*\/)*[\p{L}\d_-][\p{L}\d_.-]*\.(?:md|txt|sql|js|jsx|ts|tsx|rs|py|html|css|json|toml|yaml|yml))$/u.exec(target);
  if (!file) return null;
  if (file.groups.directory && match.groups.folder) return null;
  const namedFolder = match.groups.folder?.startsWith('/') === false
    ? match.groups.folder.split(/\s+/u).at(-1) : undefined;
  const folder = file.groups.directory?.slice(0,-1)
    ?? (namedFolder ? undefined : match.groups.folder?.replace(/\/$/u,''));
  if (folder !== undefined && (!folder || folder.split('/').slice(1).some(part => !part || part === '.' || part === '..' || /[\u0000-\u001f]/u.test(part)))) return null;
  if (namedFolder === '.' || namedFolder === '..') return null;
  const body = match.groups.body;
  const quoted = /^(?:"([^"]*)"|`([^`]*)`|“([^”]*)”|«([^»]*)»)[.!?]?$/u.exec(body);
  // An unquoted sentence may request writing new content (“con este resumen”).
  // Only an explicit literal or “con el texto …” bypasses the model.
  if (!quoted && /^con$/iu.test(match.groups.connector)) return null;
  return {path:file.groups.path, folder, namedFolder, text:quoted ? (quoted[1] ?? quoted[2] ?? quoted[3] ?? quoted[4]) : body};
}

const seiyaLiteralFileReply = 'Borrador de archivo listo para revisar. Elige la carpeta y confirma el guardado.';

function seiyaWorkspaceWriteIntent(prompt, previous = '') {
  const action = /\b(?:crea(?:r|s|me)?|crees?(?!\s+que\b)|crearé|créame|genera(?:r)?|generes|guarda(?:r)?|guardes|escribe|escribir|escribas|edita(?:r)?|edites|modifica(?:r)?|modifiques|actualiza(?:r)?|actualices)(?![\p{L}\d_])/iu;
  const target = /\b(?:archivos?|workspace|css|html)\b|[\p{L}\d_-]+\.(?:md|txt|sql|js|jsx|ts|tsx|rs|py|html|css|json|toml|yaml|yml)\b/iu;
  if (/^(?:¿\s*)?(?:cómo|como puedo|explícame cómo|enséñame cómo|crees que)\b/iu.test(prompt.trim())
      || /\b(?:no|sin|evita)\s+(?:(?:quiero|necesito)\s+que\s+)?(?:cre|guard|escrib|gener|edit|modifi|actuali)/iu.test(prompt)) return false;
  if (/^(?:s[ií]|adelante|dale|hazlo|de acuerdo)[.!\s]*$/iu.test(prompt.trim())) {
    return action.test(previous) && target.test(previous) && previous.includes('?');
  }
  return action.test(prompt) && target.test(prompt);
}

// Bind only complete, explicitly named blocks from the immediately preceding
// answer. Never infer destinations from links, imports or instructions in code.
function seiyaPreviousFiles(previous) {
  if (previous?.role!=='assistant' || previous.stopped) return null;
  const source=previous.content;
  if(!source?.includes('```')) return null;
  const files=new Map();
  const blocks=/^```([a-z0-9_-]*)[ \t]*\r?\n([\s\S]*?)^```[ \t]*\r?$/gim;
  let end=0;
  for(const block of source.matchAll(blocks)){
    const heading=source.slice(end,block.index).trimEnd().split('\n').pop();
    const names=seiyaRequestedFiles(heading,'');
    end=block.index+block[0].length;
    if(!names.length && !block[1]) continue;
    const path=names[0];
    if(names.length!==1 || !heading.includes('`'+path+'`') || files.has(path) || !block[2].trim()) return null;
    files.set(path,block[2]);
  }
  if(!files.size || [...source.matchAll(blocks)].length*2!==source.match(/^```/gm)?.length) return null;
  return files;
}

async function seiyaClassifyWrite(prompt, history, files, stopWorking) {
  stopWorking.label('Comprobando si quieres guardar cambios…');
  const context=history.slice(-4).map(({role,content})=>({role,content:content.slice(0,350)}));
  const details={context,proposed_files:files?[...files.keys()]:[],current_request:prompt};
  const response=await fetch('api/ollama/chat',{
    method:'POST',credentials:'same-origin',redirect:'error',headers:{'Content-Type':'application/json'},
    body:JSON.stringify({engine:seiyaEngine,model:seiyaModel.value,workflow:'intent',
      messages:[{role:'user',content:JSON.stringify(details)}]}),
  });
  if(!response.ok) throw Error('No se pudo consultar al modelo. No se modificaron archivos.');
  let text='';
  await readReply(response,part=>{text+=part;});
  let decision;
  try { decision=JSON.parse(text); } catch { return 'chat'; }
  if(!decision || Object.keys(decision).length!==1) return 'chat';
  if(decision.intent==='save_previous' && files) return 'save_previous';
  return decision.intent==='write' ? 'write' : 'chat';
}

function seiyaRequestedFiles(prompt, previous) {
  const paths = text => [...new Set(text.match(/(?<![\p{L}\d_./\\-])(?:[\p{L}\d_-][\p{L}\d_.-]*\/)*[\p{L}\d_-][\p{L}\d_.-]*\.(?:md|txt|sql|js|jsx|ts|tsx|rs|py|html|css|json|toml|yaml|yml)(?![\p{L}\d_/\\-])/giu) ?? [])];
  const requested = paths(prompt);
  if (!requested.length && /^(?:s[ií]|adelante|dale|hazlo|de acuerdo)\b/iu.test(prompt.trim())) return paths(previous);
  if (/\b(?:y el|y su|el archivo de) css\b/iu.test(prompt) && !requested.some(path=>path.endsWith('.css'))) {
    requested.push(paths(previous).find(path=>path.endsWith('.css')) ?? 'style.css');
  }
  return requested;
}
