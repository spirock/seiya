# Contrato de experiencia de escritorio · Seiya

**Versión:** `1.0-draft.1` · **Fecha:** 2026-11-30 · **Estado:** especificado, no entregado.

Complementa el [contrato técnico](CONTRATO_SEIYA.md) y los [criterios de entrega](ENTREGA_Y_MIGRACION.md). No modifica la API pública ni declara funciones operativas. La prueba local macOS con `sd-cli` dentro del DMG acredita empaquetado inspeccionado, no una instalación, migración o generación real con ese paquete. La release anterior no se modifica.

## 1 · Lo que verá el usuario

1. **Instalar → abrir → elegir Chat, Imágenes o ambos** según las capacidades disponibles. Instalar, abrir, actualizar o guardar no descarga pesos ni inicia inferencia. No se requiere configurar rutas de motores, puertos ni archivos de coordinación.
2. **Preparar el modelo** solo si falta. Seiya ofrece importar archivos existentes mediante un selector puntual o descargar explícitamente mostrando fuente, variante, licencia, tamaño y espacio necesario. Puede cancelarse. Los archivos se verifican antes de aparecer como listos; una transferencia incompleta no activa la capacidad. No hay sustitución silenciosa por otra variante o por un servicio remoto.
3. **Usar la capacidad** cuando motor y modelo estén listos y se cumplan las guardas de operación. Si una capacidad no está disponible, Seiya explica por qué y cuál es el siguiente paso. «Listo» no significa que el modelo esté cargado ni garantiza memoria para cualquier solicitud.
   Con un perfil aprobado, Seiya prepara el chat y lo abre automáticamente. Las verificaciones costosas de generación de imágenes se hacen al pedir una imagen y no retrasan el chat; las guardas compartidas de coordinación y cierre se mantienen. Si el arranque falla, el aviso queda a la vista en la pantalla inicial; solo se ofrece reintentar un arranque que no dejó un cierre incierto.
4. **Recuperar tras un fallo.** Seiya vuelve a comprobar los recursos. Si no puede confirmar el cierre anterior, muestra «No pudimos confirmar que el motor anterior se cerró», con **Comprobar de nuevo** y **Ver diagnóstico**. No pide mover archivos. El chat solo puede seguir si su motor no depende del recurso bloqueado.
   Si se interrumpe una imagen y se confirma el cierre del generador, el chat vuelve a estar disponible sin reiniciar la app. La solicitud interrumpida conserva su estado y no se repite automáticamente.

## 2 · Cómo se implementará

| Componente afectado | Cambio previsto | Límite que debe conservarse |
|---|---|---|
| Empaquetado macOS, Windows y Linux; inspectores y CI | Cada instalador incluye los motores de las capacidades que anuncia para esa plataforma y arquitectura. Compilar desde revisiones aprobadas; ligar la identidad del motor al build de Seiya y verificarla en el paquete. Incluir atribuciones y comprobar dependencias. | Sin ejecutables externos seleccionados desde el perfil normal, ni hash global como requisito para todos los builds, ni confianza en un JSON editable como única evidencia. Sin pesos en el instalador. |
| Configuración y asistente de escritorio | Resolver los motores dentro de la instalación; mostrar acciones de preparar, importar, descargar o volver a comprobar. | Mantener HTML/CSS/JS y el diseño; actualizar el contrato de frontend solo para los cambios funcionales previstos. Rutas, hashes y códigos quedan en Diagnóstico. |
| Gestor de modelos y almacén | Almacén privado, permanente y propio del usuario, fuera de temporales, sincronización en la nube y del directorio de instalación. Importar sin mover el origen; verificar tamaño y hash, publicar sin sobrescribir y reutilizar copias válidas. | Mostrar el espacio necesario antes de transferir. No descargar, borrar, cambiar permisos externos ni adoptar almacenes compartidos por defecto. |
| Migración de perfiles | Detectar perfiles anteriores y proponer el modelo del almacén gestionado o importación. Ignorar rutas de motor antiguas en el flujo normal. Si la ruta de pesos ya no existe, tratar el modelo como no preparado. | Migración versionada, repetible y con respaldo y escritura atómica. Conservar chats, historial, preferencias, permisos y pesos. No buscar archivos personales ni sustituir perfiles de forma irreversible. |
| Coordinación, recuperación y diagnóstico | Bajo exclusión, comprobar la identidad y el cierre del proceso propio, sus descendientes y los recursos registrados. Solo con evidencia suficiente archivar el registro y permitir un nuevo arranque. Si la evidencia no basta, mantener bloqueo y explicar qué falta. | Nunca considerar suficiente la edad del marcador, ausencia de un PID por sí sola o un puerto libre. No eliminar evidencias, intervenir en procesos ajenos ni saltar cuarentenas. El diagnóstico no expone rutas privadas en logs públicos. |

**Compatibilidad y rollback.** Las rutas manuales quedan, si hacen falta, en el flujo técnico anterior documentado, no en el asistente normal. Los perfiles antiguos permanecen recuperables hasta verificar la migración. Volver a la instalación anterior no debe borrar datos ni pesos; si una versión anterior no entiende el perfil nuevo, usa su copia compatible. No cambia la API OpenAI/OpenCode, el servidor activo ni el prototipo Python.

En macOS, el perfil aprobado se conserva en `~/Library/Application Support/Seiya/desktop-manager.json`, fuera de la aplicación. La persistencia del perfil no implica que el motor pueda arrancar: si un cierre queda pendiente, la pantalla inicial distingue el perfil conservado del arranque bloqueado. Volver a guardar el perfil no resuelve ese bloqueo.

Para un cierre histórico de imagen `RootExited` sin confirmación, **Comprobar de nuevo** valida los registros y guarda un punto de control bajo exclusión. Tras reiniciar macOS, una segunda comprobación exige un identificador de arranque distinto y los mismos registros antes de archivarlos. No inicia motores, no elimina evidencia y no se aplica a otros incidentes.

## 3 · Orden, proceso de trabajo y cierre

**Cinco sprints, cuatro tareas cada uno (20 tareas).** Primero se cierra el flujo real en macOS ARM64; después se porta a Windows x64 y Linux amd64. El índice local de sprints contiene los documentos de trabajo; este contrato no depende de enlaces a planificación privada.

Se ejecuta una tarea principal por vez. Cada tarea registra estado (`pendiente`, `en curso`, `bloqueada`, `terminada`), criterio, archivos afectados, comandos, resultados, evidencia, límites y siguiente paso. Al cambiar un contrato o formato, acompañar con ejemplos y pruebas de migración. Las pruebas normales usan datos sintéticos y no descargan pesos. Las pruebas reales requieren autorización, recursos aislados y un plan de rollback.

**Puerta de entrega por plataforma:** revisión de dependencias/licencias, build del commit identificado, CI y hashes, inspección de archivo, instalación limpia y actualización desde un perfil anterior en un equipo real, chat e imagen si se anuncian, y recuperación ante una interrupción controlada. Registrar plataforma, arquitectura, versión del SO, modelo y recursos observados. No confundir una compilación, un mock o un smoke test acotado con soporte general. Una plataforma que no supere la puerta no anuncia esa capacidad ni recibe una etiqueta de soporte por analogía con otra.
