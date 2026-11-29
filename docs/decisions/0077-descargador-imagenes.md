# ADR 0077 · Descargador de modelos de imagen y motor local

**Estado:** propuesto · **Fecha:** 2026-11-29 · **Alcance:** macOS.

## Contexto

Los modelos de imagen no están en Ollama: `Qwen-Image-2.1-Turbo` usa tres
archivos GGUF/safetensors fijados en
`contracts/benchmarks/image-candidates/v0.1.0/qwen-image21-turbo-q4.json`
(≈10 GB). Ya existe un descargador con política estricta en
`crates/seiya-observe/src/image/download.rs` y un comando operador
`seiya-image-assets --download ...` que exige aprobación explícita.

El descargador actual solo acepta un directorio **nuevo** directamente bajo
`LEGACY_BASE`, una ruta temporal. Esa ruta desapareció y con ella el motor y
los pesos. El usuario necesita una ubicación permanente, fuera de iCloud y de
temporales, integrada en la configuración de Seiya como el gestor de LLM.

## Decisión

1. **Descarga integrada, nunca automática.** El asistente muestra origen,
   licencia, tamaño y hashes antes de descargar. La descarga exige una
   aprobación literal explícita y una carpeta privada ya existente; no se
   inicia al abrir la aplicación ni al guardar la configuración.
2. **Directorio permanente elegido por el usuario.** Se añade
   `download_into(dir)`, disponible en las tres plataformas, que valida: ruta
   absoluta, directorio existente sin symlink, permisos privados en Unix
   (sin bits de grupo/otros) y margen de disco (`statfs`/`GetDiskFreeSpaceExW`).
   Escribe `*.part`, verifica tamaño y SHA256, y publica con `hard_link` sin
   sobrescribir. Se conserva el `download()` original del comando operador
   para compatibilidad. La inferencia con `sd-cli` sigue siendo solo macOS.
3. **Adopción del motor reconstruido.** El `sd-cli` recompilado desde
   sd.cpp `32d516c` / ggml `d803c238` tiene un SHA256 distinto al anclado.
   Se actualizan los pines de `runner.rs` y `job.rs` al nuevo hash y se
   exige un `build-evidence.json` con `binary_sha256` coincidente y
   `exit_code = 0`. No se debilita la comprobación de procedencia.

## Consecuencias y migración

- Cambia la interfaz pública de `seiya-observe` (nueva función); se añaden
  pruebas con fixtures y sin red.
- El binario instalado actualmente sigue con el pin antiguo: para usar el
  motor nuevo hay que reconstruir y redistribuir la aplicación, no basta
  con reemplazar `sd-cli` en disco.
- La descarga de ≈10 GB requiere autorización y ≈15 GB libres; no se ejecuta
  en pruebas ni en CI.
- Compilar y verificar no acredita generación de imágenes real. Queda una
  prueba real autorizada y aislada después de completar los tres pasos.

## Alternativas descartadas

- Incluir los 10 GB en el instalador: licencia de uso de investigación y
  tamaño desproporcionado; se descarta.
- Flexibilizar `LEGACY_BASE`: rompería la política de rutas privadas y volvería
  a depender de una carpeta temporal; se descarta.
- Usar un LLM de Ollama como generador: el pipeline de imagen necesita un
  codificador de texto y un VAE, no sustituible por un chat GGUF; se descarta.
