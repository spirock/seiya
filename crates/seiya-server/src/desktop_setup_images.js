'use strict';
// Explicit image-model downloader. No network or file changes on page load.
(() => {
  const el = id => document.getElementById(id);
  const info = el('setupImageInfo');
  if (!info || !el('setupImageDownload')) return;
  const out = el('setupImageInfoOut');
  const consent = el('setupImageConsent');
  const message = text => { el('setupMessage').textContent = text; };
  const explain = code => {
    if (code === 'image_download_approval_required') return 'La descarga exige confirmación explícita; marca la casilla y vuelve a intentarlo.';
    if (code === 'image_directory_invalid') return 'Indica la carpeta de assets de imagen antes de descargar.';
    if (code === 'download_directory_missing' || code === 'download_directory_private_required' || code === 'download_directory_policy') return 'La carpeta debe existir, ser privada y estar fuera de iCloud/temporales. No se han cambiado permisos.';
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
  el('setupImageDownload').addEventListener('click', async () => {
    const directory = el('setupImageAssets').value.trim();
    if (!consent.checked) return message('Marca la confirmación de licencia y tamaño antes de descargar.');
    if (!directory) return message('Indica primero la carpeta de assets de imagen.');
    consent.disabled = true;
    out.textContent = 'Descargando y verificando tamaños y hashes; no cierres la aplicación…';
    try {
      const v = await api('image-assets/download', {directory:directory, approval:'image21-turbo-q4-three-assets-noncommercial-evaluation'});
      if (v.error) throw new Error(v.error);
      out.textContent = 'Descarga verificada. Revisa la configuración antes de activar imágenes: compilar o descargar no acredita generación real.';
      message('Modelos de imagen descargados y verificados.');
    } catch (e) { out.textContent = ''; message(explain(e.message) + ' No se reintentó la acción.'); }
    finally { consent.disabled = false; }
  });
})();
