# ADR 0080 · Decisión de CI para el motor de imágenes

**Estado: propuesta pendiente de ejecución (SS1.2/SS1.4).**

Se debe determinar si GitHub Actions compilará `sd-cli` desde fuentes fijadas
en cada release o consumirá un artefacto verificado previamente. Ambas opciones
deben conservar la cadena de confianza y la explicación al usuario.

## Opción A · compilar en cada release

- CI comprueba `32d516c` y ggml `d803c238`, ejecuta
  `scripts/image-runtime-reproducible.sh` con esas revisiones y obtiene un SHA.
- El mismo SHA se pasa a `cargo build` como `SEIYA_IMAGE_RUNTIME_SHA256` y al
  empaquetador como `--image-runtime-sha256`.
- `seiya-desktop --image-runtime-sha256` y `build.py` comprueban que coinciden.
- Ventaja: sin binarios opacos en el repositorio. Coste: requiere toolchain,
  Xcode, caché y tiempo de compilación; el hash puede variar entre runners.

## Opción B · artefacto verificado congelado

- Se compila una vez con la receta A; se guarda el binario y su SHA como
  artefacto versionado con licencias y procedencia documentadas.
- Los builds lo consumen y comprueban; cambios de compilador no alteran la
  identidad.
- Ventaja: reproducibilidad y delta de descarga constantes. Coste: distribuir
  un binario C++ en el repositorio y su ciclo de actualización.

## Criterio y decisión

Revisar licencias de todas las dependencias incluidas y confirmar que la app
instalada puede localizar el motor. Si la opción A es reproducible en el runner
y su resultado se verifica con el ejecutable de Seiya, se prefiere A; si no,
se adopta B con un registro explícito de procedencia. No publicar un paquete
cuyo motor no pueda reconstruirse o justificarse. Sin inferencia real probada,
la capacidad sigue marcada como experimental.

Esta decisión no autoriza ejecutar modelos ni instalar paquetes del sistema.
No cambia la API OpenAI ni el comportamiento del servicio compartido.
