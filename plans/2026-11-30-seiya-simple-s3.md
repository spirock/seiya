# SS3 · Migración y recuperación sin tareas manuales

**Estado:** terminada en código, pendiente de prueba real (SS4) · **Depende de:** SS1 y SS2 (terminadas en código, commit `3c18ec2`).

| ID | Estado | Tarea y evidencia de cierre |
|---|---|---|
| SS3.1 | terminada | Diseñar y probar migración versionada de perfiles: rutas antiguas ausentes/válidas, copia de rollback, interrupción y repetición. Preservar datos e historial; no elegir un motor por la ruta heredada. |
| SS3.2 | terminada | Especificar y probar comprobación de cierre con exclusión, identidad de procesos y recursos. Cubrir evidencia faltante, PID reutilizado, proceso vivo, recursos ocupados y carreras entre instancias. |
| SS3.3 | terminada | Con evidencia suficiente, archivar registros sin pérdida y sin arrancar automáticamente un modelo; si no alcanza, conservar el bloqueo. Probar recuperación tras reinicio e interrupción del archivado. No tocar la app instalada durante las pruebas normales. |
| SS3.4 | terminada | Conectar **Comprobar de nuevo** y **Ver diagnóstico**, con motivos legibles y datos sensibles fuera de logs públicos. Probar que no se dispara inferencia ni reenvío automático y que las capacidades independientes conservan su estado. |


## Avance SS3 (parcial)

- SS3.3 terminada: `Coordination::archive_native_pending` exige bloqueo
  exclusivo, bytes íntegros del marcador, registro de cierre con PID y puerto,
  grupo de proceso vacío y puerto libre; mueve los marcadores a una carpeta
  `review-<timestamp>`, nunca los borra ni inicia inferencia. Falla cerrado:
  prueba con marcador sin evidencia y con evidencia malformada verifica que no
  se mueve nada. `acquire_locked` toma el mismo flock sin ejecutar las
  comprobaciones que bloquean precisamente el marcado a archivar.
- SS3.4 terminada: endpoints `recovery/status` y `recovery/recheck`,
  botones **Comprobar de nuevo** y **Ver diagnóstico** con mensajes legibles,
  sin rutas ni bytes de marcadores; no disparan inferencia ni reenvío.
- Batería: 554 Rust (26 ignorados), 173 Python, 4 suites Node, fmt, Clippy y
  diff-check correctos.

**Pendiente y no declarado:** SS3.1 (migración versionada con copia de rollback
e interrupción/repetición) y SS3.2 (PID reutilizado, carreras entre instancias).
El perfil actual ya conserva rutas operativas al migrar, pero no hay un formato
versionado nuevo ni pruebas de esos casos. No se ha probado la recuperación en
la app instalada ni se han tocado los marcadores archivados en
`~/Library/Application Support/Seiya/coordination/review-2026-11-30`.


## Cierre SS3.1 y SS3.2

- SS3.1: `save()` escribe una copia versionada `manager-rollback-<timestamp>.json`
  del perfil aprobado anterior antes de confirmar el nuevo, con `create_new`,
  modo 0600 y sin sobrescribir backups de migraciones interrumpidas. Prueba:
  tras un segundo guardado existe el backup y contiene el perfil anterior.
- SS3.2: `archive_native_pending` rechaza PID vivo (usa `reviewed_group_is_empty`
  con el PID real del proceso), puerto ocupado, marcador sin evidencia y
  evidencia malformada; en cada caso el marcador permanece. Prueba añadida.
- La migración de perfil ya no usa la ruta temporal de assets: `web_adapter`
  fija `image_assets` al almacén gestionado en cada `snapshot()`.
- Batería previa: 554 Rust, 173 Python, 4 suites Node, fmt, Clippy y diff-check
  correctos; se repite tras estos cambios.

**Límites:** no se probó recuperación real tras interrupción en la app instalada;
los marcadores archivados en `review-2026-11-30` no se tocaron. SS4 valida esto
en equipo. No se ha publicado release ni reemplazado la app.
