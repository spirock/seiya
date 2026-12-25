# Contrato de continuidad de escritorio · Seiya

**Versión:** 1.0-borrador · **Fecha:** 2026-12-03 · **Estado:** planificado, no entregado.

**Fin:** poder actualizar, abrir y usar Seiya sin volver a configurar el perfil, perder un borrador ni duplicar un envío. Un fallo de imagen no debe dejar inservible el escritorio cuando el cierre del generador ya está comprobado.

Este contrato complementa el [contrato de experiencia de escritorio](CONTRATO_EXPERIENCIA_SEIYA.md). Se aplica primero a macOS ARM64 y no amplía por sí solo el soporte de Windows o Linux.

## Comportamiento verificable

| Si sucede esto | Seiya debe hacer esto |
|---|---|
| Se actualiza o vuelve a abrir con un perfil válido | Conservar el perfil y entrar al chat si el host puede arrancar, sin revisión manual ni carga automática de modelos. Si no arranca, distinguir «perfil guardado» de «motor no disponible». |
| Se corta la conexión | Mantener conversación y borrador visibles. Consultar salud y estado con tiempo límite y espera progresiva. Al reconectar, consultar el estado autorizado del servidor antes de habilitar acciones que dependan de él. No reenviar mensajes ni imágenes. |
| Un envío no devuelve respuesta HTTP | Mantener su identidad y distinguir «no enviado», «recibido» y «sin confirmar». Consultar el recibo exacto dentro de la conversación autenticada. Ni un timeout ni una lista incompleta prueban que no llegó. |
| Una imagen falla y se confirma el cierre | Conservar el trabajo fallido en el historial, sin PNG falso ni reejecución; devolver el turno al chat sin reiniciar la app. |
| El cierre de una imagen queda incierto | Mantener las guardas compartidas y explicar qué falta. Si la revisión segura acredita el cierre del mismo incidente, reconciliar tanto coordinación como historial: conservar la solicitud interrumpida y habilitar nuevas operaciones solo si no existe otra guarda. El reinicio de macOS se reserva para el caso histórico que requiere un nuevo arranque verificado; no es el flujo normal. |
| El usuario elige **Imagen** | Exponer el acceso directo cuando corresponda y permitir una solicitud explícita sin pasar por Gemma. Usar la misma validación de recursos y coordinación que el resto de solicitudes. Si no está disponible, explicar por qué. |

## Persistencia y límites

- **Perfil:** conservar el JSON privado, versionado y con respaldo. No migrarlo a SQLite para resolver un bloqueo del motor.
- **Chats, borradores y recibos:** evaluar SQLite como almacén local del escritorio, con un contrato de privacidad y migración previo. Si se adopta, importar sin borrar el origen, evitar duplicados, separar perfiles y modos, verificar escritura antes de depender de ella y documentar rollback. No persistir credenciales de sesión.
- **Recuperación:** no retirar marcadores por antigüedad, por un PID ausente o porque `/health` responda. La evidencia debe corresponder al incidente concreto; los casos que no se puedan vincular mantienen el bloqueo. Conservar evidencia y no actuar sobre procesos ajenos.
- **Reintentos:** la recuperación puede reintentar lecturas y preparar el host sin inferencia; las solicitudes de generación requieren acción explícita. No relajar límites de memoria ni descargar pesos automáticamente.

## Puerta de cierre

Una tarea pasa de *pendiente* a *terminada* solo con evidencia: commit o snapshot, comando, resultado y límites. Distinguir **prueba de estado simulada**, **prueba con proceso sintético**, **paquete inspeccionado** e **inferencia real desde el escritorio**. En macOS, probar actualización conservando el perfil, un chat real, una imagen directa real y un fallo controlado con regreso al chat, con autorización y sin forzar presión real de memoria. Una limitación observada se documenta; no se sustituye por un resultado simulado.

Se trabaja **una tarea principal a la vez**. El índice interno de sprints registra el orden y la evidencia por tarea. La revisión de OpenCode Rune aporta patrones, no garantías de compatibilidad. No se publica automáticamente. La portabilidad sigue después de la validación macOS.
