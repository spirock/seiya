// One writer per page. SQLite rejects stale revisions from a second tab.
const seiyaHistory = (() => {
  let url, revision, initial, last, pending, writing, failed = false, report;
  const options = {credentials:'same-origin', cache:'no-store', redirect:'error'};
  function fail(error) {
    failed = true;
    report(error.message === 'history_conflict'
      ? 'Otra pestaña ha cambiado el historial. Copia tu borrador antes de recargar.'
      : 'SQLite no está disponible. Conserva el borrador y vuelve a abrir Seiya.', true);
    return false;
  }
  async function load(surface, notify) {
    report = notify;
    url = surface === 'main' ? 'api/history/main' : '../api/history/solo';
    try {
      const response = await fetch(url,options);
      if (!response.ok) throw Error();
      const data = await response.json();
      if (!Number.isSafeInteger(data.revision) || (data.snapshot !== null && typeof data.snapshot !== 'string')) throw Error();
      revision = data.revision;
      last = initial = data.snapshot;
      report('Historial local en SQLite, sin cifrar.');
      return true;
    } catch (error) { return fail(error); }
  }
  async function drain() {
    try {
      while (pending !== undefined) {
        const snapshot = pending;
        pending = undefined;
        const body = JSON.stringify({revision,snapshot});
        const response = await fetch(url,{...options,method:'PUT',body,
          headers:{'Content-Type':'application/json'},keepalive:new Blob([body]).size < 60000});
        const data = await response.json();
        if (!response.ok || data.revision !== revision+1) throw Error(data.error);
        revision++;
      }
      report('Historial guardado en SQLite, sin cifrar.');
      return true;
    } catch (error) { return fail(error); }
    finally { writing = null; }
  }
  function save(data) {
    if (failed || revision === undefined) throw Error('history_unavailable');
    const snapshot = JSON.stringify(data);
    if (snapshot === last) return;
    pending = last = snapshot;
    report('Guardando en SQLite…');
    writing ||= drain();
  }
  window.addEventListener('beforeunload',event=>{
    if (writing || failed) {event.preventDefault();event.returnValue=true;}
  });
  return {load,save,get initial(){return initial;},flush:()=>writing ?? Promise.resolve(!failed)};
})();
