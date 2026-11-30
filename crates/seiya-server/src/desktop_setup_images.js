'use strict';
// Explicit image-model preparation. No network or file changes on page load.
(() => {
  const el = id => document.getElementById(id);
  const info = el('setupImageInfo');
  if (!info || !el('setupImageDownload')) return;
  const out = el('setupImageInfoOut');
  const consent = el('setupImageConsent');
  const state = el('setupImageState');
  const settings = el('setupImageAssets');
  const message = text => { el('setupMessage').textContent = text; };
  const explain = code => {
    if (code === 'image_download_approval_required') return 'La descarga exige confirmación explícita; marca la casilla y vuelve a intentarlo.';
    if (code === 'image_assets_incomplete' || code === 'image_asset_mismatch') return 'La carpeta seleccionada no contiene los tres archivos válidos. No se importó ni borró nada.';
    if (code === 'image_asset_destination_exists') return 'Ya hay un archivo con otro contenido en la carpeta privada de Seiya. No se sobrescribió.';
    if (code === 'image_directory_invalid') return 'Selecciona una carpeta válida antes de importar.';
    if (code === 'download_disk_reserve') return 'No hay espacio suficiente (≈10 GB más reserva). No se descargó nada.';
    if (code === 'operation_busy' || code === 'download_deadline' || code === 'download_connect_deadline') return 'Operación ocupada o tiempo de espera agotado. No se reintentó automáticamente.';
    return code;
  };
  async function api(path, body) {
    const options = {credentials:'same-origin', cache:'no-store'};
    if (body !== undefined) Object.assign(options, {method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(body)});
    const response = await fetch(new URL('api/' + path, location.href), options);
    const data = await response.json();
    if (!response.ok) throw new Error(data.error || 'Solicitud rechazada.');
    return data;
  }
  async function refresh() {
    try {
      const v = await api('image-assets/state');
      state.textContent = v.ready
        ? 'Modelos de imagen listos en la carpeta privada de Seiya.'
        : (v.error ? 'Modelos no disponibles: ' + explain(v.error) : 'Faltan los modelos de imagen. Puedes importarlos o descargarlos.');
    } catch (e) { state.textContent = 'No se pudo comprobar el estado.'; }
  }
  refresh();
  el('setupImageInfo').addEventListener('click', async () => {
    try {
      const v = await api('image-assets/info');
      if (v.error) throw new Error(v.error);
      const gb = n => (Number(n) / 1000000000).toFixed(2) + ' GB';
      const lines = [
        'Modelo: ' + v.model + ' (' + v.purpose + ')',
        'Total: ' + gb(v.total_asset_bytes) + ' · reserva recomendada: ' + gb(v.download_reserve_bytes),
        'La descarga no carga modelos, inicia motores ni comprueba inferencia.'
      ];
      for (const a of v.assets) lines.push(['', a.local_name, '  origen: ' + a.repository + '@' + a.revision, '  tamaño: ' + gb(a.bytes), '  licencia: ' + a.license, '  sha256: ' + a.sha256].join('\n'));
      out.textContent = lines.join('\n');
      message('Detalles cargados. No se ha descargado ni modificado nada.');
    } catch (e) { message(explain(e.message) + ' No se reintentó.'); }
  });
  // The picker fills the hidden field; importing happens only when the user confirms.
  settings.addEventListener('change', async () => {
    const directory = settings.value.trim();
    if (!directory) return;
    if (!window.confirm('¿Importar los tres archivos de esa carpeta a la carpeta privada de Seiya? No se moverá ni borrará el original.')) return;
    try {
      await api('image-assets/import', {directory:directory});
      message('Modelos importados y verificados.');
      await refresh();
    } catch (e) { message(explain(e.message) + ' No se reintentó la acción.'); }
    finally { settings.value = ''; }
  });
  el('setupImageDownload').addEventListener('click', async () => {
    if (!consent.checked) return message('Marca la confirmación de licencia y tamaño antes de descargar.');
    consent.disabled = true;
    state.textContent = 'Descargando y verificando tamaños y hashes; no cierres la aplicación…';
    try {
      const v = await api('image-assets/download', {approval:'image21-turbo-q4-three-assets-noncommercial-evaluation'});
      if (v.error) throw new Error(v.error);
      message('Modelos descargados y verificados en la carpeta privada de Seiya.');
      await refresh();
    } catch (e) { message(explain(e.message) + ' No se reintentó la acción.'); }
    finally { consent.disabled = false; }
  });
})();
