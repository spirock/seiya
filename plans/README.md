# Sprints de Seiya

**En curso:** SS3 del [Contrato de experiencia de escritorio](../docs/CONTRATO_EXPERIENCIA_SEIYA.md). Cinco sprints, cuatro tareas por sprint. SS1 y SS2 terminadas en código; la prueba real de equipo corresponde a SS4.

| Sprint | Estado | Seguimiento |
|---|---|---|
| SS1 | terminada (código; CI oficial en SS4) | [Paquete verificable y motor interno · macOS](2026-11-30-seiya-simple-s1.md) |
| SS2 | terminada (código; prueba real en SS4) | [Modelos gestionados y asistente simple](2026-11-30-seiya-simple-s2.md) |
| SS3 | terminada (código; prueba real en SS4) | [Migración y recuperación](2026-11-30-seiya-simple-s3.md) |
| SS4 | pendiente | [Validación real · macOS](2026-11-30-seiya-simple-s4.md) |
| SS5 | pendiente | [Portabilidad y cierre · Windows/Linux](2026-11-30-seiya-simple-s5.md) |

**Tarea principal en curso:** [IMDL descargador de imágenes](2026-11-29-descargador-imagenes.md). Descarga integrada con aprobación explícita a carpeta privada permanente y adopción del `sd-cli` reconstruido. ADR [0077](../docs/decisions/0077-descargador-imagenes.md). Sin descargar pesos ni inferencia real.

**RL011 terminada:** [Release v0.1.1-experimental.1](2026-11-22-release-011.md) publicada desde `3b49a3f`, CI 45009382788 correcto, cinco activos y hashes verificados. Sin instalación/inferencia real; motor de imágenes no incluido.

**CI1 terminada:** [Corregir CI de main](2026-11-21-corregir-ci-main.md). Run oficial 44889974520 success para `ef3ee5e`; descargas oficiales del README actualizadas (bot `61827e5`). Sin pruebas reales en dispositivos aún.

**UP14 terminada:** [Actualizaciones y releases](2026-11-20-actualizaciones-releases.md). [Release experimental v0.1.0-experimental.1](https://github.com/spirock/seiya/releases/tag/v0.1.0-experimental.1), SHA `5c8e284`, CI 44725520419 success y cinco paquetes auditados; avisos de prerelease/consulta automática y pruebas reales pendientes.

**IG2 terminada sin inferencia:** [Motivo privado de bloqueo de imagen](2026-11-18-diagnostico-bloqueo-imagen.md). 522 Rust, 199 Python, 12 suites Node, formato y Clippy correctos. Sin despliegue, reintento ni cambios en 8016; ensayo real pendiente de autorización.

**PL1 terminada (CI y descargas para feedback, no prueba de equipo real):** [Paquetes Windows/Linux descargables](2026-11-16-paquetes-prueba-windows-linux.md). Run 43838001423 success y SHA fb66788; `main` y app instalada intactos. Linux amd64 exige glibc 2.43; Qwen nativo no disponible en Windows/Linux.

**ST1 debug8016 recuperado:** [Plazo de preflight de imagen](2026-11-15-timeout-preflight-imagen-desktop.md). Binario debug arm64 nuevo; PID18763 `running/restored_host=true`, imágenes disponibles sin inferencia; 521 Rust/199 Python/12 Node, fmt/Clippy/build correctos. Primera batería falló por fixture de socket2s, pasó aislado y en repetición. **UI1 navegador aislado verificado:** [Progreso junto al mensaje](2026-11-15-progreso-imagen-en-chat.md), barra indeterminada/ID/cancelar y estado bloqueado sintéticos; Safari del usuario y PNG real no probados. El job original sigue `blocked/permission_or_resources` antes de spawn, sin cuarentena; [IG1 diagnóstico](2026-11-15-diagnosticar-imagen-no-completada-8016.md) no identifica causa granular. No reintentar automáticamente.

**IC1 imagen explícita habilitada en debug8016, sin inferencia real:** [Activación de imagen desde chat](2026-11-15-activar-imagenes-chat-8016.md). Manager revisado, tres assets y binario con hashes pinned, preflight sin carga, `running`, `/health.images` `configured/chat_enabled/available=true`; features CAS revisión3→4 solo imágenes, límite chat4000 MiB intacto. Generación end-to-end y app instalada pendientes.

**AH1 debug8016 probada sin inferencia:** [Host guardado listo tras reinicio](2026-11-15-reanudar-host-guardado.md), ADR0075. Nuevo PID15328, status autenticado `running/restored_host=true`, Chrome entró al chat con texto habilitado sin prompt; 520 Rust/199 Python/11 Node/26 ignored, fmt/Clippy/build/diff correctos. App normal instalada sin actualizar.

**RO1 admisión inicial real debug8016 verificada:** [Recuperación revisada de `OwnershipChanged` solo debug8016](2026-11-15-recuperacion-ownership-changed-8016.md), ADR0074. PID15328 `running` tras revisión; cuatro marcadores byte-idénticos y sin inferencia nueva. No se demostró cleanup de un turno posterior. 518 Rust/199 Python/11 Node/26 ignored, fmt/Clippy/build y test release correctos.

**AC1 entrada automática real debug8016 verificada:** [Entrada automática al chat](2026-11-15-entrada-automatica-chat.md). PID15328 restauró el host; Chrome autenticado llegó al chat con compositor habilitado sin enviar inferencia. Guardas de ownership conservadas.

**SC1 4000 MiB efectivo en debug8016 para turnos nuevos:** [Swap chat 4000 MiB](2026-11-15-swap-chat-4000.md). Perfil anterior 2048/revisión2; CAS autenticado guardó solo 4000 y verificó revisión3 HTTP200, demás límites intactos. No se probó parada con inferencia real ni app instalada.

**UT1 panel vacío no visible en chat real debug8016:** [Panel vacío solo Gemma](2026-11-15-panel-trabajos-solo.md). Chrome autenticado comprobó ausencia del texto sin jobs sin enviar prompt; jobs históricos/errores cubiertos por mocks, seis assets congelados intactos.

**NC3 terminada:** [Diagnóstico presión crítica debug8016](2026-11-15-navegacion-chat-dev-8016.md), ADR0072. Chrome aislado recibió «OK» real de Gemma en5,1 s (HTTP200), cleanup confirmado y admisión disponible; presión máxima observada 2, así que no demuestra que el opt-in crítico fuera necesario.514 Rust/199 Python/10 Node/26 ignored, fmt/Clippy/release/diff OK. El host8016 sigue con opt-in diagnóstico; no se tocó8015 ni se confirmaron los hechos históricos.

**Navegación chat dev8016:** [NC1 terminada](2026-11-15-navegacion-chat-dev-8016.md). Playwright real abrió «Conversación real» y conservó un borrador sin enviarlo; 512 Rust/199 Python/10 Node/26 ignored, formato/Clippy/build/diff correctos. Host iniciado manualmente por usuario tras liberar caché incremental autorizada; sin prueba de inferencia ni cambios en8015.

**Respuesta real Gemma, NC2 bloqueada:** un único envío sintético en Chrome
activó MLX pero presión crítica de memoria detuvo el runtime sin respuesta.
Cleanup de este intento confirmado; sesión requiere recuperación antes de otro
turno. No reintentar automáticamente ni desactivar guardas. Véase plan NC2.

**Prioridad vigente:** [Criterio dev RootExited](2026-11-15-recuperacion-root-exited.md).
R3 terminada: criterio revisado solo debug8016 con journal nuevo; marcadores
históricos byte-idénticos.509 Rust+199 Python/10 Node/26 ignored, fmt/Clippy,
build y diff OK; release rechaza excepción, test real de lectura de lease OK.
Nuevo test-chat PID1272 en8016, shell200 sin motor iniciado;8015 intacto.
Inferencia y carga real pendientes; ninguna tarea principal en curso.

**Prioridad vigente:** [Entrada directa dev8016](2026-11-15-entrada-directa-dev-8016.md).
ED1/ED2 terminadas. `localhost:8016/app/` crea cookie sin sesión previa en debug,
probado con HTTP real tras reinicio (PID95085). Release rechaza `--test-chat` y
no registra alias,8015 intacto.508 Rust+199 Python/10 Node/25 ignored,
fmt/Clippy/build/diff OK. Safari cookie e inferencia sin validar; sin tarea en curso.

**Prioridad vigente:** [Entrada /app/ sin login manual](2026-11-15-entrada-app-8016.md).
EA1/EA2 terminadas. Solo8016 con clave privada persistente, navegador abierto
automáticamente y `/app/` fijo tras reinicio real (PID93513);8015 intacto.
508 Rust+199 Python/10 Node/25 ignored; fmt/Clippy/build/diff correctos.
Safari cookie no inspeccionada, inferencia real bloqueada/no probada; ninguna
tarea principal en curso.

**Prioridad vigente:** [Acceso reutilizable8016](2026-11-15-acceso-reutilizable-8016.md).
ER1/ER2 terminadas. Enlace de pruebas reusable mientras proceso8016 viva,
sin timer;8015 conserva un solo uso. Nuevo host propio PID91272, smoke real de
dos aperturas303/home autenticado200.506 Rust+199 Python/10 Node/25 ignored,
fmt/Clippy/diff correctos. Sin inferencia, publicación o limpieza de bloqueos.
Safari/inferencia pendientes; ninguna tarea principal en curso.

**Prioridad vigente:** [Chat real de pruebas8016](2026-11-15-chat-real-8016.md).
CR1/CR2 terminadas: ruta real local activa en8016 PID89886, enlace de acceso
generado;8015 intacto.505 Rust+199 Python/10 Node/25 ignored, fmt/Clippy/diff
correctos, frozen intacto. Sin iniciar modelos ni borrar cuarentena. Requiere
confirmación/inicio explícito del usuario para habilitar el compositor real;
Safari e inferencia pendientes. Ninguna tarea principal en curso.

**Prioridad vigente:** [Preview local8016](2026-11-15-preview-8016.md).
PV1/PV2 terminadas. Para pruebas usar siempre8016; no modificar/cerrar8015.
Preview UI activa PID87661 en127.0.0.1:8016, --preview, sin inferencia y guardado
solo memoria.504 Rust+199 Python/10 Node/25 ignored, fmt/Clippy/diff/frozen OK.
Sin perfiles personales, instalaciones o publicación; Safari real pendiente.
35 archivos en publisher d699099 sin stage; ninguna tarea principal en curso.

**Prioridad vigente:** [Iconos de app](2026-11-15-iconos-app.md).
IC1/IC2 terminadas: PNG aceptado → ICNS/ICO/PNG hicolor integrados en empaquetado.
503 Rust+199 Python/10 Node/25 ignored, fmt/Clippy/diff/frozen OK. Mac PKG/DMG e
iconos reales inspeccionados; Linux DEB/Windows ZIP recompuestos con binarios
610d697 sin ejecutar. Setup/atajos Windows con mocks, sin PE portable personalizado.
Sin publicación/instalación ni cambios de runtime. Publisher d699099 conserva33
archivos sin stage, incluidos11 previos del popup. Ninguna principal en curso.

**Prioridad vigente:** [Setup inicial sin popup](2026-11-15-setup-sin-popup.md).
SP1/SP2 terminadas: shell anterior al host con submenú y vista central exclusiva,
sin popup.503 Rust+196 Python/10 Node/25 ignored, fmt/Clippy/diff/frozen OK.
Sin inferencia ni publicación; Safari real pendiente. Cuarentena intacta.
Icono Pegaso generado como propuesta PNG, no integrado. Publisher d699099 conserva
11 archivos acotados sin stage. Ninguna tarea principal en curso.

**Prioridad vigente:** [Publicar instalador con submenú](2026-11-15-publicacion-submenu.md).
PS1/PS2/PS3 terminadas. Publicación autorizada del cambio CM por Actions;
sin instalar/modelos/servicios/OpenCode o recuperación de cuarentena.
Código610d697 publicado; run43707118427 SUCCESS. Botd699099 actualiza portadas;
5 hashes/payloads oficiales inspeccionados sin instalar/inferir. Captura posterior
descubre popup en shell inicial, corregido aparte en setup-sin-popup (no publicado).

**Prioridad vigente:** [Submenú de configuración](2026-11-15-submenu-configuracion.md).
CM1/CM2 terminadas offline: modelos/general dentro del chat, historial/borrador
conservados;502 Rust+196 Python,9 Node/25 ignored, fmt/Clippy/diff-check/frozen OK.
Sin principal en curso, motores reales, servicios, publicación o delegación.
Diagnóstico del bloqueo del chat preservado (critical y cleanup RootExited), no
recuperado. Submenú aún no incluido en b8ae9e2; Safari real pendiente. Publisher
8c6a8eb tiene9 archivos de verificación modificados/nuevos sin stage, no descartar.

**Prioridad vigente:** [Publicar chat e imágenes](2026-11-15-publicacion-chat-imagen.md).
PC1–PC4 terminadas. Publicadob8ae9e2, run43683284917 SUCCESS; bot8c6a8eb actualiza
ambas portadas.499 Rust+196 Python,8 Node/25 ignored y fmt/Clippy/hashes OK.
5 artefactos oficiales SHA/payload/revisión inspeccionados (DMG/PKG/ZIP/EXE/DEB),
sin instalar/inferencia; publisher8c6a8eb limpio. Sin principal en curso o nueva
carga real autorizada; bloqueo de memoria de RI4 intacto. Sin pesos u OpenCode.

**Prioridad vigente:** [Recuperación de imágenes desde chat](2026-11-15-recuperacion-imagen-chat.md).
RI1–RI3 terminadas offline:499 Rust+196 Python,8 Node/25 ignored; fmt/Clippy/hashes
OK en snapshot fuera de iCloud (fixture reader_frame timeout2s en árbol original,
aislada/serial OK sin cambiarla). RI4 bloqueada tras un intento real autorizado:
presión crítica al cargar Gemma a3,527s, sin imagen; cleanup propio confirmado,
sin retry. Sin principal ejecutable/nueva carga autorizada. Perfil original intacto,
Publicación posterior terminada arriba (b8ae9e2, bot8c6a8eb): snapshot ya incluido
en24 archivos publicados; publisher limpio. Assets congelados intactos.

**Prioridad vigente:** [Cierre del chat de texto](2026-11-15-cierre-chat.md).
CT1–CT3 terminadas offline:499 Rust+196 Python,7 Node/24 ignored en regresión
serial; fmt/Clippy/diff-check y6 hashes frozen OK. Primera regresión concurrente
falló en helper nativo sin cambios (IdentityChanged); aislado y serial OK, causa
no probada/corregida. Ninguna principal en curso; navegador/modelos reales pendientes.
Distribución terminada en b8ae9e2/run43683284917. Sin delegación ni cambios OpenCode.

**Prioridad vigente:** [Sesión local](2026-11-14-sesion-local.md).
SL1–SL3 terminadas:499 Rust+196 Python,6 Node/24 ignored, fmt/Clippy/hashes OK.
Publicadobbe3139, run43609266226 SUCCESS; bot20979fa actualiza ambas portadas.
DMG Actions SHA/CRC/payload/revision inspeccionado, sin instalar. URL /app/,
auth/revocación conservadas; sin principal pendiente, motores reales o cambios OpenCode.

**Prioridad vigente:** [Publicación de instaladores](2026-11-14-publicacion-instaladores.md).
PI1–PI3 y feedback UI/README bilingüe/DMG terminados. Run43590893876 SUCCESS,
665edce; botd0a2e0d actualiza ambas portadas.497 Rust+196 Python,6 Node,
24 ignored; fmt/Clippy/hashes y DMG Actions inspeccionado OK. Sin principal en
curso, instalación/inferencia real o delegación. OpenCode401 pendiente de datos
no secretos; no se modificó config/servicio. Planes internos ignorados/no publicados.

**Prioridad vigente:** [Residencia nativa macOS](2026-11-14-residencia-nativa.md).
RN1–RN4 terminadas:496 Rust+194 Python,5 suites Node,24 ignored, fmt/Clippy/
diff-check y6 hashes congelados OK. Driver y journal nativos, chat imagen opt-in
y3584bytes intactos. Sin principal en curso, motores/pesos reales, instalación/
publicación o delegación. Ensayo con modelos/VRAM reales pendiente separado.

**Prioridad vigente:** [Modelos e imágenes desde el chat](2026-11-14-modelos-imagen-chat.md).
MI1/MI2/IC1/IC2/V1 terminadas offline:484 Rust+194 Python,5 suites Node,
24 ignored, fmt/Clippy/diff-check y6 hashes congelados OK. Sin principal en curso.
MR1 continuada y terminada en el plan nativo aceptado de arriba. Motores HTTP
externos arbitrarios conservan gestión de residencia externa; no se amplía esa garantía.
Sin motores reales, instalación/publicación o delegación.

**Prioridad vigente:** [Búsqueda integrada Rust](2026-11-14-busqueda-integrada.md).
WB1–WB4, OD1 y PD1 terminadas:471 Rust+194 Python,4 suites Node,24 ignored,
fmt/Clippy/diff-check y6 hashes congelados OK. Driver común de plataforma,
rutas Ollama editables y búsqueda opt-in probados con fixtures; sin principal
en curso, red/modelos reales o delegación. Tools futuras documentadas, no loader.
Compilación Linux/Windows reservada para después, no autorizada aquí como CI/push.

**Prioridad vigente:** [Modelos intercambiables y backends Windows/Linux](2026-11-14-modelos-backends.md).
PB1–PB4 terminadas en alcance de texto offline/local:452 Rust+194 Python,
4 suites Node, fmt/Clippy/diff-check y paquete ARM64 inspeccionado.24 ignored.
HTML/CSS/JavaScript permanente, seis assets congelados intactos. Sin principal
en curso. Targets/builds nativos y GUI/motores reales Windows/Linux pendientes
de entorno/autorización aislada. Sin instalación, pesos, OpenCode o publicación.

**Prioridad vigente:** asistente web desktop, WU1–WU4 en
[aplicación Rust](2026-11-13-app-rust.md). WU1–WU3 terminadas (438 Rust+192 Python,
4 suites Node;24 ignored), WU4 terminada: paquete macOS local inspeccionado y
documentación al día; ninguna principal en curso. Sin delegación,
instalación, inferencia real ni publicación autorizadas en este incremento.

**Prioridad actual:** [Aplicación Rust instalable](2026-11-13-app-rust.md).
M3 launcher macOS y ajustes README/privacidad: L5 en curso (Actions);425 Rust+
191 Python OK,24 ignored y3 suites Node. Diálogos/browser/host simulados, paquete
reconstruido sin instalar. README con roles/modelos, SVG y enlaces autoactualizables.
No paridad total, GUI o inferencia real de la nueva entrada acreditadas.
Windows/Node24 terminados en alcance de empaquetado: run43493781845 SUCCESS,
ZIP y setup.exe x64 compilados e inspeccionados, acciones/suites Node24 sin aviso
Node20. Sin instalación real/inferencia Windows o UI nativa acreditadas.
Ese incremento quedó sin principal pendiente. Local414 Rust+185 Python OK,24 ignored.
Usuario pidió instalador/.exe Windows: ZIP y setup per-user
x64 sin modelos/UI nativa Windows; W1/W2 con pruebas sintéticas. Linux/macOS
P-R4 terminado, Actions43487352926 SUCCESS. Sin instalación automática.
Usuario prioriza instaladores tras M2: P-R3 y P-R4 verificadas,
paquetes Rust paralelos sin sustituir Python. M3/paridad continúa pendiente.
M1 terminada: contrato portable y comprobador offline, sin cargar modelos ni
sustituir servicios/paquetes Python.399 Rust+172 Python OK,24 ignored,3 suites
Node y fmt/Clippy/diff-check OK. M2 terminada offline/helpers: host portable y
puente de coordinación,411 Rust+172 Python OK,24 ignored,3 suites Node,
fmt/Clippy/release/diff-check OK. Sin cargas reales o cambios
a servicios; M3 aún no iniciado. Estado y límites detallados en el plan.
ADR0057. Settings/empaquetado anterior terminado;
Actions43456809371 SUCCESS, enlaces temporales de evaluación ya caducados.

**Solicitud actual:** [Settings y evaluación](2026-11-12-settings-evaluacion.md).
S1–S3 y P1–P3 terminadas en alcance documentado: interruptores reales para imágenes/multiagente y host manual por
turnos, sin mensajes automáticos, manteniendo diseño/historial. ADR0056.

**Solicitud actual:** [Gemma web para el usuario](2026-11-12-gemma-web-usuario.md).
W1–W3 preparados/verificados y acceso entregable: chat real bajo demanda en8015,
sin mensajes automáticos, Qwen o imágenes. Host manual02 caduca2026-11-12
22:08:21+01:00. TLS/auth/página200/JS parseados; no POST chat del agente.
388 Rust+171 Python/UI OK,24 ignored; fmt/Clippy/release/diff-check OK. Sin tarea
principal en curso; conversación y acceso desde otro PC pendientes del usuario.

**Prueba autorizada actual:** [Gemma E2B breve](2026-11-12-prueba-gemma.md).
G1–G3 terminadas: una respuesta real SEIYA_OK válida,22tokens entrada/5salida,
última muestra a5,257s, warning2,020s sin critical; swap+678,625MiB. RSS máximo
muestreado de un proceso propio≈2,105GiB (no footprint/Metal/MLX total ni suma).
Cleanup3procesos/grupo vacío, puertos/lease confirmados.388 Rust+171 Python/UI
OK,24 ignored; fmt/Clippy/release/diff-check OK. Permiso consumido, sin principal
en curso o retry; no web/Qwen/imagen/sesión larga validados por este ensayo.

**Prioridad actual:** [LAN y diagnóstico](2026-11-11-lan-y-diagnostico.md).
Punto3 y después1 implementados/verificados en alcance local: host diagnóstico
HTTPS8016 temporal y panel de límites/observaciones sin inferencia.388 Rust+171
Python/UI OK,24 ignored;3 suites DOM y fmt/Clippy/release/diff-check OK. TLS1.3/
auth/Host/Origin/configuración reales desde el Mac verificados; otro PC pendiente
de confirmación humana. Host02 caduca2026-11-11 22:55:48+01:00, sin reinicio.
Host02 ya finalizó normalmente (final-evidence: serve_ok/server_stopped y ningún
runtime iniciado); enlace entregado caducado, configuración conservada, sin
reinicio automático. Ninguna principal en curso o carga de modelos;
ADR0053/activación bloqueada intactas.

**Prioridad autorizada:** [historial y robustez](2026-11-11-historial-y-robustez.md).
Punto2 y después4 terminados offline: historial opt-in de borradores/PNG sin replay
y robustez de reconexión/cancel/errores, mismo diseño.381 Rust+171 Python/UI OK,
24 ignored y suites DOM imágenes/historial OK; fmt/Clippy/diff-check OK.
Sin principal en curso o nueva inferencia. ADR0052; activación real sigue bloqueada.

**Activación autorizada:** [host de imágenes aislado](2026-11-11-activacion-imagenes.md),
A1/A2 terminadas offline; A3 bloqueada: carga de Gemma en release alcanza critical
a3,006s, cleanup propio confirmado. No web LAN activa o enlace funcional;
no imagen generada ni acceso desde otro PC validado.371 Rust+171 Python/UI OK,
24 ignored; fmt/Clippy/release OK. ADR0051; no retries o cambios de límites por
defecto. Requiere recursos liberados con autorización o decisión de perfil.

**Incremento anterior:** [punto2 · imágenes en la web](2026-11-11-imagenes-web.md).
I1–I5 terminadas en alcance offline: petición/estado/cancelación/descarga,
misma UI, lógica Rust y controles JS mínimos; ADR0050.365 Rust+171 Python/UI OK,
24 ignored, suite Node de imágenes OK; fmt/Clippy locked/offline/diff-check OK.
Sin tarea en curso, activación CLI, nueva generación real o navegador gráfico
validados. Activar/probar requiere permiso y coordinación de recursos con Gemma.

Antecedente: [web completa Gemma+auxiliares+imágenes](2026-11-11-web-completa-imagenes.md).
**Último estado ADR0049:** usuario elige probar conversación **Gemma real solo**.
Revisión/archivo de cuarentena autorizados y realizados bajo lease, evidencia
preservada. Prueba temporal05/8014 **ya expiró a30min**, cleanup confirmado de3
procesos/grupo vacío, sin reinicio automático. Tuvo mismo diseño, un residente Gemma,
warmup y chat browser SEIYA_WEB_OK reales validados. Qwen/jobs/imágenes apagados,
sin simulación de respuestas; enlace privado entregado, expira≤30min o por guardas.
347 Rust+171 Python/UI OK,24 ignored, fmt/Clippy/release OK. W7-S1 terminado en
alcance de arranque; no estabilidad sostenida o conjunto completo acreditados.
Ninguna principal en curso; mantener bloqueos del par y no reactivar por defecto.

### Histórico previo a la prueba reducida

Usuario elige variante Turbo Q4 Unsloth (3 archivos10,02GB), preparación privada
de runtime y una imagen sintética; Gemma+Qwen **solo preparación/mocks**, no
ensayo conjunto. W1–W6 terminadas en alcance declarado:3 assets verificados,
runtime privado, supervisor/downloader/PNG Rust y una imagen real512×512 en
167,335s, cleanup confirmado. Hubo presión crítica/swap alto; no presupuesto
conjunto validado. Integración browser Rust preparada con gate denegado, modelos
falsos y diseño existente preservado.334 Rust+171 Python/UI OK,24 ignored,
fmt/Clippy/diff-check OK en W6. **Actualización ADR0046–48:** prueba real autorizada,
preflight corregido (ventana normal/swap estable, no confundir caché con falta
de RAM), límites JSON del operador configurables.344 Rust+171 Python/UI OK,
24 ignored, Clippy/fmt/diff-check OK también tras refuerzo final de cleanup;
helper nativo padre+worker OK. Build release previo al refuerzo no promovido.
Usuario elige warning10s y luego swap2GiB: Gemma responde SEIYA_OK, pero cargar
Qwen alcanza **critical** y se para según permiso, sin par/tool-smoke validados.
Cleanup original incierto (OwnershipChanged); revisión posterior ve raíz/grupo/
puerto ausentes y presión normal, sin retroprobar todo el árbol. Cuarentena
preservada, no más cargas automáticas. Cierre reforzado y probado con helper
padre+worker sin modelos, no MLX. UIs temporales bloqueadas expiran30min;
no presentarlas como web real funcional. W7 bloqueada por recursos/revisión de
cuarentena; no otra tarea autorizada ejecutable. Imágenes web no integradas,
visión/audio/control PC solo declarados/planeados.8010 simulada preservada.

## Antecedentes (evidencia histórica; estado actual arriba)

Incremento anterior autorizado: [trabajos auxiliares con chat disponible](2026-11-11-trabajos-chat.md),
J1–J4 terminadas en alcance experimental. Vista previa **simulada** activa en
http://127.0.0.1:8010/ con broker Rust real y modelos falsos; submit/estado/chat
independiente/cancel/descarga de borrador probados vía HTTP. No modelos reales
activados o configuración principal cambiada.305 Rust +153 Python/UI,24 ignored,
fmt/Clippy/diff-check OK. Sin tarea en curso; pool real bloqueado por
presupuesto/ownership/perfil y autorización concurrente específica. Orquestador elegido
gemma4:e2b-mlx, auxiliar qwen3.5:9b-mlx. No se ha validado el par simultáneo.
Permiso posterior para **dos pruebas individuales secuenciales** y reanudación
experimental con caché recuperable ADR0039: checker Rust/adaptador macOS y
protección de escritura/árbol propio probados. Intento real Gemma E2B inició MLX
pero se detuvo por presión warning a3,224s; árbol/puertos/lease limpiados y
preview intacta. Sin respuesta validada, Qwen o retry. R2 bloqueada, intento
Gemma consumido; nueva campaña requiere autorización/condiciones revisadas.
No cambiar gate global o habilitar concurrencia por esta excepción. Detalles en plan actual y
[ensayo privado](../docs/PRUEBAS_OLLAMA_PRIVADO.md).
Regresión de esta continuación:308 Rust+160 Python/UI,24 ignored, fmt/Clippy y
diff-check OK; no publicación/instalación ni modelos reales activos en preview.
**Actualización12:05 +01:00:** usuario autorizó calibración E2B única con warning
acotado ADR0040. Completada: SEIYA_OK,22tokens entrada/5salida,4,416s incluyendo
carga4,214s, warning contabilizado1,431s y swap+139MiB, final presión normal.
Cleanup propio/puertos/lease verificados; perfil preview sigue simulado. No
memoria total/pool concurrente/Qwen/sesiones sostenidas validados. Permiso
consumido, R4 terminada en ese alcance; sin tarea principal en curso.
Regresión final R4:310 Rust+163 Python/UI,24 ignored, fmt/Clippy/diff-check OK.
**Actualización12:12 +01:00:** permiso específico para Qwen solo con warning
acotado ADR0041. Inició carga real pero pasó a **presión crítica a3,296s**;
abortado con cleanup propio/puertos/lease confirmados, sin respuesta o retry.
Warning959ms y swap+329,3MiB no agotaron sus límites. Final presión normal,
preview sana/simulada. R5/calibración Qwen bloqueada; permiso consumido, sin
tarea en curso ni par simultáneo autorizado/validado. Evidencia en plan actual.
**Actualización12:17 +01:00:** usuario autoriza nuevo intento Qwen tolerando
critical (ADR0042). Critical sí se permitió; stop a3,543s por **swap+872,7MiB**
(límite512MiB), no por critical ni presupuesto10s. Sin respuesta válida,
cleanup/puertos/lease confirmados y final presión normal, preview intacta.
R6 bloqueada y permiso consumido; no retries automáticos o concurrencia.
Regresión final R5/R6:312 Rust+168 Python/UI,24 ignored; fmt/Clippy/diff-check OK.
**Actualización12:31 +01:00:** permiso ADR0043 para Qwen sin cortes de memoria,
manteniendo aislamiento/plazo120s y una respuesta≤256tokens. **Completado**:
SEIYA_OK,24tokens entrada/4salida,4,859s (carga4,008s), warning transitorio,
swap+470,75MiB, final presión normal y cleanup confirmado. R7 terminada en ese
alcance; dos tags ya tienen respuestas breves individuales (R4/R7), no prueba
simultánea o sesiones sostenidas. Supervisor general intacto, preview simulada,
permiso consumido y sin tarea en curso. Registros fallidos anteriores conservados.
Regresión final R7:313 Rust+171 Python/UI,24 ignored; fmt/Clippy/diff-check OK.
Imágenes: Qwen-Image-2.1 original≈33,1GB no cabe en≈14GiB libres; descarga no
iniciada, variante/runtime/licencia pendientes. Detalles en docs/MODELO_IMAGENES_QWEN_2_1.md.

Prioridad solicitada después: [Gemma interactivo con auxiliares](2026-11-11-orquestacion-gemma-auxiliares.md),
objetivo concretado en el incremento experimental anterior, no activación real. Qwen `qwen3.5:9b` está instalado en Ollama
y ya cargado por el usuario; no se inició inferencia desde Seiya para comprobarlo.
Reanudación Sprint03: S3-05 preparó harness ABBA/resumen y reforzó caducidad;
S3-05/S3-06 reales bloqueadas por gate normal/exclusión, no sprint terminado.
Preparación S3-06 pausada ante nueva prioridad; sin tarea de código en curso.

IM-02 (canal supervisado de memoria) terminada con streams sintéticos y helper
Python propio sin modelos;288 Rust +141 Python/UI,23 ignored, fmt/Clippy OK.
Nueva calibración Gemma única completada (120s/≤256tokens, excepción ADR0016):
RSS máximo muestreado3,89GiB; MLX activo3,93GiB, pico asignador3,99GiB y caché
14,37MiB, **no sumables**.6 frames propios, respuesta sintética478ms, presión
normal y cleanup/lease reacquirido confirmados. Permiso nuevo consumido.
Detalle en `2026-11-11-instrumentacion-memoria-offline.md`; no tarea en curso.
Ollama cerrado y servicio Podcast detenido con permisos específicos, sin
restauración automática. Regresión final288 Rust +142 Python/UI,23 ignored,
fmt/Clippy/diff-check OK. Sin publicación ni validación de sesiones largas.

Hito previo: [IM-01 · instrumentación de memoria offline](2026-11-11-instrumentacion-memoria-offline.md)
terminada con fixtures,284 Rust +136 Python/UI,22 ignored y fmt/Clippy OK.
En ese hito no se importó MLX o cargó Gemma; IM-02/03 posteriores, arriba,
completaron canal y calibración autorizada sin activar servicio operativo.

Mantenimiento previo terminado, aparte de las campañas bloqueadas:
[mantenimiento offline CI/socket](2026-11-10-mantenimiento-offline.md).
Terminado: CI GitHub42767480071 success (Linux/paquetes Ubuntu/macOS), socket
cerrado determinísticamente y suite280 Rust +126 Python/UI sin ResourceWarning
observado con trazas activadas. Publicación de correcciones autorizada explícitamente;
no incluye evidencia S4-08 nueva. No hay tarea principal en curso ni modelos cargados.

## Repositorio de publicación

Repositorio público creado por petición explícita del usuario:
https://github.com/spirock/seiya · remoto local `seiya`, URL SSH
`git@github.com:spirock/seiya.git`. Acceso comprobado con `git ls-remote seiya`
mediante SSH BatchMode y host key estricta; creado inicialmente vacío. Por petición
posterior de limpieza/publicación, se retiró el remoto local de JustVugg/colibri;
el `.git`/historial original se conserva solo localmente sin reescritura. Publicación
desde snapshot independiente revisado, no desde el index del legado. Detalles en
`docs/PUBLICACION.md`. No se publica el árbol/historial heredado ni archivos externos.

Publicación completada:245 archivos en main, commit raíz
`19cbbebe5401e55c139e9955326029d74c6bf169`; push SSH y ref remota verificados,
visibilidad PUBLIC. Snapshot sin historial Colibri, pesos, logs o binarios.
Validación local del snapshot279 Rust +124 Python/UI,22 ignored, fmt/Clippy OK;
payload de paquetes reconstruido e inspeccionado sin instalación. GitHub Actions
no se presenta como validación terminada. El directorio original conserva su
historial local; no hacer push de sus commits heredados al remoto seiya.

**S4-08 terminada (lectura real aislada):**3/3 URLs públicas autorizadas con
transporte/extracción reales,673ms en esta ejecución, sin cuerpos guardados,
modelos, Safari, retries o servicio modificado. Evidencia acotada en
`contracts/benchmarks/web-reader/v0.1.0/`, reporte original local conservado.
Última suite offline280 Rust +124 Python/UI,22 ignored; fmt/Clippy locked/
diff-check OK. Persiste ResourceWarning Python sin fallo. No calidad LLM probada.

Revisión2026-11-10 00:15 +01:00: presión normal pero0,080–0,089GiB de páginas
libres frente a2GiB de puerta normal. S3-05/06 y S4-03 siguen bloqueadas; S4-09
bloqueada por S4-03, presupuesto/perfil y permiso real de carga/sesiones, S4-10
depende de S4-09. No bajar gates, iniciar calibración o cerrar más apps por defecto.
No queda tarea principal en curso o pendiente ejecutable sin recursos/decisión
humana. Retomar S4-03/S3-05 con preflight nuevo y autorización específica del
experimento; luego S4-09/10. La autorización de lectura web no autoriza modelos.

Los contratos describen el destino; los sprints delimitan trabajo ejecutable.
Cada sprint tiene un archivo fechado, tareas, dependencias y evidencia. No hay
fechas de entrega garantizadas: se cierra por criterios de aceptación.

## Estado y continuidad

**Calibración Gemma real completada2026-11-10** con aprobación específica de
excepción ADR0016, una carga≤120s/una respuesta≤256tokens. RSS máximo observado
3,89GiB en8 muestras; respuesta sintética verificada en2,06s, presión muestreada
normal7 veces y cleanup propio/lease reacquirido confirmados. No es peak total,
desglose MLX/Metal/footprint, baseline A/B o sesión estable. Detalles/evidencia
derivada en docs/BASELINE_MEMORIA.md y Sprint03; originales solo locales.
Ollama y llama-server cerrados con permiso; Docker ya estaba detenido. Nueva
ventana de memoria normal tras prueba≈2,39GiB libres, supera gate preliminar
pero no presupuesto/preflight para otra carga. S3-05/S4-03 siguen pendientes de
presupuesto/perfil y experimentos aprobados; permiso de carga única consumido,
sin tarea en curso. No repetir ni promover automáticamente por este resultado.
Resumen derivado contrastado con originales; regresión offline280 Rust +127
Python/UI OK,22 ignored, fmt/Clippy locked/diff-check OK y sin ResourceWarning
observado con trazas. Ninguna segunda carga o publicación de estas métricas.

**[Sprint 01 · servidor Rust mínimo compatible con OpenCode](2026-10-19-sprint-01-nucleo-rust.md)**

Estado: **cerrado**, S1-00 a S1-07 terminadas en su alcance experimental. Chat
JSON/SSE bufferizado, cola y tools externas con dos smoke tests OpenCode/Gemma,
ensayo de rollback sintético y guía de operación. Sin instalar/promocionar, ni
acreditar paridad total, sesiones largas o contexto 32K.

**[Sprint 02 · presupuestos explícitos](2026-10-19-sprint-02-presupuestos.md)**:
cerrado, S2-01 a S2-04 terminadas. Presupuestos/opciones y regresión combinada
TCP con backend sintético; baseline de memoria diseñada y verificada offline,
**no medida**. No hay recolector/runner ni gestor adaptativo implementados.
La campaña de baseline sigue pendiente de runner y autorización vigente.
Guía de operación: [`OPERACION_RUST_EXPERIMENTAL.md`](../docs/OPERACION_RUST_EXPERIMENTAL.md).

**Sprint 03 · [recolector mínimo](2026-10-19-sprint-03-recolector.md): abierto,
sin tareas en ejecución; S3-05/S3-06 siguen bloqueadas y no se descartan.**
S3-01 a S3-04 terminadas: núcleo, parsers, probes propios con smoke nativo sin
modelo, y framework runner A/B simulado con artefactos. S3-04b: driver integrado
con receta/provenance/lease/preflight, terminada en su alcance sin modelo:
ensayo final de cinco tests nativos aprobado, 12 runs/84 fases. Campaña real
no ejecutada: S3-05 recibió autorización para el intento, pero quedó bloqueada
por preflight conservador de páginas libres. No hay baseline ni ahorro demostrado.
S3-06: R1-Distill-Qwen-7B MLX4-bit descargado y verificado; auditoría de archivos/
tokenizador aprobada. Inferencia y tools no probadas: host con presión warning.
La plantilla ignora los esquemas tools suministrados; no promoverlo como worker.
S3-06a terminada: provenance admite tokenizer grande con cotas específicas;
verificación nativa R1 aprobada sin cargar modelo.159 Rust +90 Python OK.
S3-07 terminada: camino Rust valida una vez y mueve historial; overhead reducido
en microbenchmark sintético, no mejora de inferencia medida ni servidor promovido.

**Sprint activo desde 2026-10-25:**
[Sprint 04 · chat estable y resúmenes de páginas](2026-10-24-sprint-04-chat-estable-web.md).
[Contrato de aceptación](../docs/CONTRATO_CHAT_ESTABLE_Y_WEB.md) y
[ADR 0019](../docs/decisions/0019-chat-estable-y-web.md). Primero perfil de memoria
medido y estados de parada, después lector seguro y síntesis con citas. Desarrollo
offline puede avanzar por tareas; pruebas reales requieren autorización vigente.
Sprint 03 permanece abierto y sus bloqueos S3-05/S3-06 no se cierran por este plan.
El smoke manual Gemma y su parada posterior por presión no son baseline ni
validación de estabilidad. S4-01 terminada: workload/evidencia sintéticos acotados,
índice recuperable, publicación atómica y14 regresiones;173 Rust +90 Python OK.
Sin cargar modelos, visitar páginas o cambiar la configuración activa. S4-02 terminada experimental:
S4-02a terminada, disponibilidad/error/health Rust opt-in;185 Rust +90 Python OK.
S4-02b.1 terminada: guardia stop-only/scheduler con observaciones inyectadas,
200 Rust +90 Python OK en ese incremento. Núcleo supervisor b.2 probado con
capacidades inyectadas:215 Rust +90 Python OK. Actualización2026-10-26: lease macOS
probado con kernel flock y fixtures propias,222 Rust +90 Python OK. Child nativo
probado solo con helper auditado sin fork (smoke separado),223 Rust +90 Python OK
en suite normal en ese incremento. Actualización posterior: productor nativo de
presión read-only y bridge/UI opt-in probados con fixtures/smoke separado;
validación final226 Rust +102 Python y Node, fmt/Clippy/diff-check OK.
En ese incremento MLX/descendientes y unión operativa seguían pendientes. El sondeo nativo
encontró warning y detuvo solo helper propio; no se cargó modelo. No hay tarea
en ejecución al cerrar el incremento. S4-04 parcial: inferencia/estado ADR0026,
esquema del lector aún pendiente. La mejora no está activada en el servicio
Python/OpenCode y no autoriza cargar un modelo ni completar b por un helper.
Revisión posterior17:54: presión normal y3,88–3,92 GiB de páginas libres;
gate preliminar de recursos satisfecho en esa muestra, sin lease/preflight
completo, presupuesto validado o carga. Esa muestra no completaba ownership.

Actualización final ADR0028: binding macOS restringido sin fork/posix_spawn,
bootstrap con exec/PID original, socket propio por libproc, guardia/supervisor/
lease unidos a chat por librería. S4-02 se cierra en ese alcance experimental:
234 Rust +102 Python/Node OK, smokes de kernel/HTTP sintético, presión nativa e
inyectada, cancelación/deadlines, puerto ajeno y cuarentena/recovery nativas OK.
No árboles arbitrarios ni compatibilidad MLX/Metal o estabilidad real probadas;
S4-03 requiere aún autorización, presupuesto, perfil/contexto y preflight frescos.
CLI/servicio Python/OpenCode intactos, sin instalación o inferencia real. No hay
tarea principal en curso al terminar. S4-04 sigue parcial, lector de páginas pendiente.
Intento posterior de compatibilidad autorizado: Python3.11.9 del venv pasa
restricción fork/spawn con -I/-S, sin MLX. S4-03 bloqueada: nueva revisión normal
pero0,081–0,123 GiB libres, presupuesto Gemma pendiente y Ollama aún escuchando.
No se importó MLX ni se probó Metal/Gemma; no declarar compatibilidad por Python
o puerto abierto. Evidencia en registro S4-03 del sprint activo, sin carga real.

Histórico S4-04 (cerrada en alcance contractual tras ADR0030, ver cierre abajo): [borrador ADR0029](../docs/decisions/0029-lector-web-ipc-propuesta.md)
propone framing y límites de responsabilidad; existen dos fixtures sintéticas y
validador Rust offline, lector síncrono acotado y comparación con resultados que
aporte el host. Faltan integración y compatibilidad entre extremos, plazo real,
procedencia confiable de resultados e identidad del ejecutable sin carrera. No habilita
red ni lector.
S4-04 ahora incluye esquemas descriptivos, fixtures y siete tests Rust de frames;
última suite 241 Rust +102 Python/UI Node OK (21 ignored). La validación por
schema no sustituye el parser ni los controles de proceso/red aún pendientes.
Nueva prueba de pipes con hijo sintético 3/3 OK; `make test` interrumpido a los
240 s y Clippy a los 60 s. Muestra posterior de presión macOS `2`/warning;
no se ha establecido causa. No continuar cargas con presión warning. Reanudar
con presión normal y autorización vigente para lo que la requiera, repetir suite
y continuar S4-04; no confundir fixture de proceso con lanzador seguro.
Reintento autorizado: WhatsApp/Docker detenidos sin force, presión normal;
suite244 Rust +102 Python/UI Node OK (21 ignored), fmt/Clippy locked/diff-check
OK por separado. Se retira bloqueo de comprobaciones; S4-04 sigue incompleta.
Docker no reiniciado y OpenCode intacto. Evidencia en el sprint activo.

## Orden posterior previsto

**S4-05 terminada en alcance offline de librería** tras ADR0031: transporte TLS
con IP fijada, HTTP1 estricto acotado y compresión rechazada, políticas SSRF/DNS/
redirects, router opt-in autenticado, slot por batch, deadline y cuarentena.
Usuario autorizó dependencias TLS y eligió cancelación explícita por run (202
no acredita cleanup; pérdida de TCP deja deadline como respaldo). No CLI/perfil
operativo activado, chatlector o red externa probados. Última suite268 Rust
+107 Python/UI,21 ignored, fmt/Clippy locked/diff-check OK; persiste aviso de
socket Python. S4-06 es la siguiente tarea: extracción/selección offline.

**S4-06 terminada en librería offline** tras ADR0032 y autorización del parser
HTML5: texto UTF-8, selección por ID/run, exclusión conservadora de zonas no
útiles, truncamiento Unicode20000/30000 y selección8000/16000. Sin navegador,
DOM, JS, fechas verificadas, páginas reales o UI de lector.276 Rust +107 Python/
UI Node OK,21 ignored; fmt/Clippy locked/diff-check OK. El presupuesto real de
tokens y render seguro se deben aplicar en S4-07 antes de activar el flujo web.

**S4-07 terminada offline, no activada en el servicio**: ADR0033, perfil Python
explícito y frontend autenticado con runs/estado/cancel, deadline de búsqueda,
selección Rust autenticada, presupuesto estimado completo (no tokenizador real),
UI/fuentes/drafts/historial seguros con DOM simulado.10 casos integrados por
HTTP Python→Rust usan modelo y páginas falsos: no evidencia de calidad real.
278 Rust +124 Python/UI OK,21 ignored; fmt/Clippy locked/diff-check OK. Persiste
aviso de socket Python sin fallo. Sin perfil activo, modelos o páginas reales.
S4-08 siguiente tarea de lectura pública aislada con permiso específico; S4-09
además requiere perfil/preflight/modelo aprobados. S4-03 sigue bloqueada y no hay
tarea principal en curso. Encargo limitado a S4-07, no inicia esas pruebas reales.
Detalles y límites: [lector experimental](../docs/LECTOR_WEB_EXPERIMENTAL.md).

**Cierre S4-04:** [ADR0030](../docs/decisions/0030-lector-en-proceso-rust.md)
congela contrato interno y sustituye helper externo por librería en instancia
Rust configurada, sin lanzamiento por pathname. Codecs/fixtures compartidos
Rust/Python y ensayo de pipes con peers sintéticos: OK. Última suite246 Rust
+107 Python/UI Node (21 ignored), fmt/Clippy locked/diff-check OK; persiste aviso
de socket Python. **S4-04 terminada como contrato, no lector operativo.** No nuevo
endpoint, red segura, extracción, cancelación HTTP o activación probados; S4-05
debe implementarlos y verificarlos con mocks. S4-03 conserva su bloqueo y no hay
tarea en curso. El encargo actual limita ejecución a S4-04; no inicia S4-05.

1. Implementar recolector/runner de baseline según [el diseño](../docs/BASELINE_MEMORIA.md).
2. Medir con autorización y decidir memoria adaptativa: presupuesto, cachés e idle eviction
   cuando el adaptador lo soporte, con mediciones antes/después.
3. Paridad de consenso/enjambre y migración controlada del coordinador.
4. Broker nativo: aplicaciones y Mail de solo lectura; visión probada.
5. UI común empaquetada y prototipo local en iPhone 15 Pro Max.
6. Ejecución remota emparejada y experimentos MoE/SSD solo tras sus pruebas.

Este orden es una orientación, no estados de implementación. Una fase posterior
requiere su propio sprint y revisión de dependencias. Al sustituir un plan,
marcarlo como reemplazado con enlace al nuevo; conservar sus resultados.
