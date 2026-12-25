# SS1 · Paquete verificable y motor interno · macOS ARM64

**Terminado en código, pendiente de oficial.** Objetivo: que un instalador
macOS ARM64 contenga el motor de las capacidades que anuncia y que Seiya deje
de pedir la ruta del ejecutable. Las cuatro tareas están cerradas con evidencia
local; la instalación, la generación real y el CI oficial corresponden a SS4.

| ID | Estado | Tarea y evidencia de cierre |
|---|---|---|
| SS1.1 | terminada | Inventariar prototipo, `main` y artefactos existentes; identificar qué se reutiliza sin sobrescribir cambios ajenos. Registrar SHA, avisos de empaquetado y límites conocidos. Detalle abajo. |
| SS1.2 | terminada | Fijar fuentes y receta de CI de motores para capacidades anunciadas; revisar licencias directas y transitivas, dependencias y requisitos mínimos. Inventario y avisos incluidos en el paquete. Avance abajo. |
| SS1.3 | terminada | Integrar motores internos y asociar su identidad al mismo build de Seiya. Tests: motor ausente, alterado, de arquitectura incorrecta y hash discordante se rechazan sin ejecutarlo. |
| SS1.4 | terminada | Construir e inspeccionar DMG y PKG; comprobar rutas internas, allowlist, hashes y que no hay pesos. Confirmar que el asistente no pide rutas de motor. Separar evidencia de empaquetado de prueba real (SS4). |

## SS1.1 · Inventario (en curso)

Fuentes comparadas: `~/projects/seiya-release` (rama `descargador-imagenes`,
commit `ce52de8` con trabajo local sin confirmar) y `~/projects/seiya` (copia
de trabajo con historial local). Snapshot publicado: tag
`v0.1.2-experimental.1`, commit `ce52de8`. No se han fusionado cambios entre
árboles ni se ha reescrito historial.

Verificado en este inventario:
- `git status` de `~/projects/seiya-release`: 12 archivos modificados y 4 nuevos
  relativos a motor interno, descargador, contrato de frontend y decisiones,
  además de `target/`. `~/projects/seiya` contiene cambios propios y no es base
  segura para publicar directamente.
- Prototipo de empaquetado: `--image-runtime` con validación y hash explícitos,
  detección del bundle en `web_adapter.rs`, ocultación del selector y mensaje
  de error actualizado. 22 pruebas Python y pruebas Rust del incremento pasaron.
- DMG local de prueba `v3`: `a686f796cd45673a25294d54bd2f3a659d60cae96fee1222cad22ac5fa58d79f`;
  copia en `~/Desktop/Seiya-imagenes-prueba-v3.dmg`. Inspección de payload y
  CRC correcta, sin instalación ni inferencia. Persisten avisos de permisos de
  `pkgbuild` y de deprecación de `hdiutil`.
- Motor reconstruido: `~/projects/seiya-runtime/stable-diffusion.cpp/build/bin/sd-cli`,
  SHA256 `1278350cb9cab953222a6dee539e85dddbac406714b1dfd16f205a5d4f6806a2`,
  compilado de sd.cpp `32d516c` y ggml `d803c238`; licencia MIT revisada en
  fuentes directas, auditoría de dependencias transitivas pendiente (ADR 0079).
- Modelos de imagen: `~/projects/seiya-image-assets` con tres archivos y hashes
  verificados contra el manifiesto; son enlaces duros a una carpeta temporal.
- Bloqueo operativo local: `~/Library/Application Support/Seiya/coordination`
  contiene `native-model.inflight` y marcas de prueba pendientes de revisión.
  La app instalada sigue siendo la versión anterior; no se han movido marcadores.
- Disco: 20 GiB libres tras reintentar la compilación; no se borraron carpetas.

Límites: el prototipo depende de un hash del motor calculado localmente, el
empaquetado con motor es explícito en lugar de predictivo, la auditoría de
licencias y la reproducibilidad en CI no están completas, y la generación real
no se ha probado. Windows y Linux no están cubiertos por SS1.

Siguiente paso: SS1.2, fijar receta de motores y revisión de licencias antes de
hacer obligatoria la inclusión del motor en el empaquetado.

## SS1.2 · Avance

- `docs/licenses/image-runtime/INVENTARIO.md`: seis avisos conservados y
  verificados por SHA256. `compile_commands.json` confirma `zip.c`, `utf8proc.c`
  y fuentes C de oniguruma enlazadas; JSON/httplib/stb por cabecera con avisos
  MIT/dominio público. `docs/LICENSES_IMAGEN.md` exige incluir los textos.
- `scripts/image-runtime-reproducible.sh`: receta con revisiones fijadas,
  submodule verificado, CMake con Metal ON y CUDA/WebP/WebM/frontend OFF,
  salida `IMAGE-RUNTIME.txt`; sintaxis comprobada, no ejecutada de nuevo para
  no recompilar ni modificar la app instalada.
- Empaquetador e inspector: `stage_notices` copia los avisos junto al runtime;
  allowlists exigen los seis archivos y el hash. 22 pruebas de empaquetado
  pasan y comprueban que los avisos son byte-idénticos a la fuente.
- Incidente corregido: un path absoluto mal construido escribió seis avisos en
  la app instalada; se retiraron esos seis archivos y se verificó que no se
  tocó ningún binario ni otro archivo. El path quedó corregido en `build.py`.

Correlación automática implementada: `seiya-desktop --image-runtime-sha256`
publica la identidad compilada y `build.py` rechaza un empaquetado cuyo hash
explícito no coincide; probado con doble identidad (correcta y discordante) sin
ejecutar inferencia. `docs/decisions/0080-ci-runtime-imagen.md` documenta la
decisión pendiente entre compilar en cada release y congelar un artefacto.

Cierre SS1.2: los avisos de json.hpp, httplib.h y stb se extrajeron de las
cabeceras de la revisión fijada y se añadieron a `NOTICES`; 22 pruebas de
empaquetado pasan. `scripts/image-runtime-reproducible.sh` y la decisión de CI
en ADR 0080 dejan la receta y la alternativa elegida pendiente de ejecución
oficial.

Cierre SS1.3: `web_adapter.rs` detecta el motor interno y migración del borrador
sin sobrescribir perfiles; `seiya-desktop --image-runtime-sha256` informa de la
identidad compilada y `build.py` rechaza hashes discordantes. Pruebas: motor
ausente/corrupt/symlink, arquitectura inválida, hash inválido, identidad
discordante, avisos copiados byte-idénticos y migración de ruta.

Cierre SS1.4: build local con hash shared; DMG verificado y montado readonly con
inspector de allowlist/hashes; PKG expandido e inspeccionado. Sin pesos en el
payload y sin selector de ruta en el asistente. Batería final: 551 Rust
(26 ignorados), 173 Python, 4 suites Node, fmt, Clippy y diff-check correctos.

**Límites para no declarar entregado:** no hay instalación ni generación real
en SS1; CI oficial no ha ejecutado aún la nueva etapa; el binario motor depende
de una compilación local y su auditoría legal no es exhaustiva. SS4 ejecutará
esas pruebas antes de publicar.
