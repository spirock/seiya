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
  const action = /\b(?:crea(?:r|s|me)?|cree|crearé|créame|genera(?:r)?|guarda(?:r)?|escribe|escribir|edita(?:r)?|modifica(?:r)?|actualiza(?:r)?)(?![\p{L}\d_])/iu;
  const target = /\b(?:archivos?|workspace|css|html)\b|[\p{L}\d_-]+\.(?:md|txt|sql|js|jsx|ts|tsx|rs|py|html|css|json|toml|yaml|yml)\b/iu;
  if (/^(?:¿\s*)?(?:cómo|como puedo|explícame cómo|enséñame cómo)\b/iu.test(prompt.trim())) return false;
  if (/^(?:s[ií]|adelante|dale|hazlo|de acuerdo)[.!\s]*$/iu.test(prompt.trim())) {
    return action.test(previous) && target.test(previous) && previous.includes('?');
  }
  return action.test(prompt) && target.test(prompt);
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
