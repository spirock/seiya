# Recibos de solicitudes de escritorio · Seiya

**Estado:** recibo de imagen implementado; recibo de chat diseñado, no habilitado.

## Imagen

Una consulta `receipt` al endpoint de imágenes lleva la sesión autorizada de
la conversación y el `request_id`. No admite trabajos ni accede a artefactos.
Devuelve `accepted` y el resumen del trabajo si encuentra una coincidencia
exacta dentro de esa sesión, o `unconfirmed` y `job: null` si no puede
acreditar admisión. No revela si ese identificador existe en otra conversación.
El resumen no equivale a completado: solo la fase `completed` acredita un
artefacto validado.

El trabajo y su referencia se conservan mientras el historial local los
retenga. La ausencia tras borrado, caducidad de sesión, rollback, uso de un
host volátil o error de almacenamiento no acredita «no se envió». El cliente
conserva su referencia y no reenvía al recargar o reconectar. El rechazo solo
se presenta como previo al envío cuando la validación local o una respuesta
explícita de no admisión lo demuestra.

## Chat: contrato antes de implementar

- **Identidad:** UUID estable por intento, persistido antes de salir del
  compositor. El servidor vincula el ID a una conversación autorizada y a un
  hash de la representación canónica de ese envío.
- **Admisión:** persistir atómicamente el recibo antes de entregar el trabajo
  al motor. Repetir el mismo ID con el mismo contenido devuelve el recibo
  existente sin ejecutar; cambiar el contenido debe dar conflicto.
- **Estados:** `accepted`, `running`, `completed`, `interrupted` y
  `unconfirmed` (lectura sin prueba suficiente). El estado y el resultado son
  independientes de la conexión del navegador y de la salud del motor.
- **Reapertura:** consultar primero; nunca reanudar inferencia desde un
  recibo incompleto. Mantener el borrador editable y su referencia. Una
  solicitud deliberadamente nueva lleva otro ID; no se exige reenviar para
  recuperar un resultado confirmado.
- **Retención:** los recibos deben persistir al menos tanto como cualquier
  permiso de deduplicación. Sin registro confirmado no se habilita el
  reintento automático, ni siquiera si el servidor responde «no encontrado».

## Inventario de almacenamiento actual

| Dato | Almacén y ámbito | Límite |
|---|---|---|
| Perfil aprobado y respaldos | JSON privado fuera del bundle, por usuario de escritorio | No mover a SQLite para resolver arranque o cuarentena. |
| Chats, borradores y referencias de imagen del compositor | `localStorage`, por origen, navegador y clave de modo | No es una copia independiente del navegador. La app no guarda cookies ni claves API en ese historial. |
| Historial de imágenes, sesiones del registro y PNG validados | Almacén privado de trabajos del servidor; ruta definida por el perfil | La sesión de trabajo se obtiene de nuevo desde la conversación; no usarla como ID de usuario ni como dato de importación del navegador. |
| Trabajo de imagen en curso y evidencia de cierre | Coordinación privada y reportes acotados del motor | No es un historial de chat ni prueba de conexión. |

Una eventual base SQLite debe quedar en el directorio privado del usuario,
con lectura posterior al fallo de escritura claramente distinguida de
admisión. Antes de usarla como fuente principal: probar permisos,
transacciones, respaldo y restauración, retención y migración sin borrar
`localStorage` ni los archivos de origen. Sin esa evidencia, el navegador
sigue siendo la fuente de chats y borradores.
