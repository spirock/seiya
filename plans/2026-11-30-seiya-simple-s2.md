# SS2 · Modelos gestionados y asistente simple · macOS ARM64

**Estado:** terminada en código, pendiente de prueba real (SS4) · **Depende de:** SS1 (terminada en código, commit `762d990`). Trabajo sobre `~/projects/seiya`, rama `descargador-imagenes` (reorganizado: runtime y assets dentro del repo; árbol colibri archivado en `~/projects/_archivo-colibri-2026-11-30`).

| ID | Estado | Tarea y evidencia de cierre |
|---|---|---|
| SS2.1 | terminada | Crear almacén permanente propio para chat e imágenes, con catálogo de variantes compatibles. Probar privacidad, rutas temporales/externas no admitidas como almacén gestionado y detección sin carga. |
| SS2.2 | terminada | Añadir importación con tamaño/hash y publicación sin sobrescritura; reutilizar los modelos ya disponibles sin copiarlos de nuevo si ya están verificados en el almacén. Fixtures de duplicados, corrupción, poco disco y cancelación. |
| SS2.3 | terminada | Adaptar descarga explícita: origen/licencia/tamaño, espacio disponible, progreso, cancelación y verificación. Probar respuestas y fallos sintéticos; no iniciar red al abrir o guardar. |
| SS2.4 | terminada | Integrar pantalla Chat/Imágenes/ambos y estados claros con acciones útiles. Pruebas DOM: modelo ausente, importación, cancelación, motor no disponible y aislamiento de Diagnóstico. Actualizar contrato de frontend aplicable. |


## Cierre SS2

- SS2.1: `local_models/image_store.rs` con almacén permanente privado
  (`~/Library/Application Support/Seiya/image-assets` en macOS), catálogo fijado
  desde el manifiesto y verificación sin carga. Prueba de assets incompletos y
  corruptos sin escritura.
- SS2.2: `import_from` valida tres archivos por tamaño/SHA256, omite destinos
  ya válidos, publica con rename sin sobrescritura y nunca mueve el origen.
  Endpoint `/api/image-assets/import`; rutas relativas rechazadas.
- SS2.3: `/api/image-assets/download` descarga directamente al almacén
  gestionado (sin carpeta configurable), exige aprobación literal, es
  serializable y cancelable; `/api/image-assets/info` e `/state` informan sin
  red ni mutación. Errores y licencias visibles antes de la descarga.
- SS2.4: asistente sin campo de ruta del motor; selector solo para importar;
  estado «listo/faltan modelos», confirmación explícita y mensajes legibles.
  Contrato de frontend actualizado: `desktop_setup.html` e
  `desktop_setup_images.js` congelados con nuevos hashes. Pin del legacy
  `web_adapter.rs` sustituido por almacén gestionado; ruta temporal antigua
  nunca se usa como `assets_dir` operativo.
- Batería: 553 Rust (26 ignorados), 173 Python, 4 suites Node, fmt, Clippy y
  diff-check correctos. Sin descarga real ni importación de 10 GB en tests.

**Límites:** no se probó importación/descarga real desde la app ni instalación;
la UI con `window.confirm` y el picker requieren prueba en equipo (SS4).
Pendiente para SS4: comprobar que el estado «listo» habilita imágenes y que
los modelos de `~/projects/seiya/seiya-image-assets` se importan sin copiar.
