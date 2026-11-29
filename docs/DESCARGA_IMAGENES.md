# Descarga e instalación local del pipeline de imágenes

**Estado:** implementado y verificado con fixtures; **sin descarga real ni
generación de imagen probada**. No publicado. Decisión
[0077](decisions/0077-descargador-imagenes.md).

La **descarga y verificación funcionan en macOS, Windows y Linux**. El backend
de inferencia con `sd-cli`/Metal sigue disponible solo en macOS: en Windows y
Linux se pueden preparar los assets, pero no generar imágenes con este motor.

Los modelos de imagen **no están disponibles en Ollama**. El pipeline
`qwen-image-2.1-turbo-q4` necesita un ejecutable `sd-cli` compatible y tres
archivos fijados, no sustituibles por un modelo de chat GGUF:

| Archivo | Tamaño | Uso |
|---|---:|---|
| `diffusion-q4.gguf` | 4.199.565.120 B | denoiser Qwen-Image-2.1-Turbo Q4_K_M |
| `text-encoder-q4.gguf` | 5.148.699.488 B | codificador de texto Qwen3-VL-8B |
| `vae-bf16.safetensors` | 675.508.656 B | VAE BF16 |

Total ≈10,02 GB, más 5 GiB de reserva recomendada. Origen, revisiones, hashes
y licencias están en
[`qwen-image21-turbo-q4.json`](../contracts/benchmarks/image-candidates/v0.1.0/qwen-image21-turbo-q4.json).
Dos archivos están bajo *Qwen Research License Agreement*: uso de evaluación no
comercial. **No se redistribuyen en los instaladores.**

## 1 · Motor

`sd-cli` se reconstruyó desde las fuentes fijadas, fuera de iCloud y de
carpetas temporales:

```text
~/projects/seiya-runtime/stable-diffusion.cpp/build/bin/sd-cli
```

- sd.cpp `32d516c0197ed5ca31305b8575e14eb1451fad33`
- ggml `d803c238f67915fb825a9aa4df27b99356d51597`
- CMake Release, `SD_METAL=ON`, CUDA/WebP/WebM/frontend `OFF`, objetivo `sd-cli`.
- SHA256 `1278350cb9cab953222a6dee539e85dddbac406714b1dfd16f205a5d4f6806a2`.
- `--help` terminó correctamente; `otool -L` solo muestra bibliotecas del
  sistema. No se instalaron paquetes ni se cargaron modelos.

Junto al binario se creó `build-evidence.json` con el mismo hash y
`exit_code: 0`. Seiya **rechaza cualquier otro `sd-cli`**: la validación de
procedencia no se ha debilitado. El hash anclado en `runner.rs`/`job.rs` se
actualizó al del binario reconstruido; la aplicación ya instalada sigue con el
pin anterior y necesita una compilación nueva para aceptarlo.

## 2 · Descarga desde el asistente

La descarga es **explícita**: abrir la configuración no transfiere nada.

1. Crear una carpeta **permanente**, fuera de sincronización y de temporales.
   Debe existir antes de descargar. En macOS/Linux debe ser privada (`700`, sin
   bits de grupo u otros); en Windows se comprueba que no es un enlace. Seiya no
   corrige permisos automáticamente.
2. En Configuración → *Ejecutable sd-cli verificado*, seleccionar el binario de
   la sección 1; en *Carpeta de los tres assets de imagen*, seleccionar la
   carpeta creada.
3. Pulsar **Ver modelos de imagen y licencias**. Se muestran origen, revisión,
   licencia, tamaño y SHA256 de cada archivo. Es solo metadato: sin red ni
   cambios en disco.
4. Marcar la confirmación de licencia y tamaño y pulsar **Descargar modelos de
   imagen**. La transferencia usa HTTPS con DNS y TLS restringidos, sin proxy,
   reintentos ni reanudación; verifica `Content-Length`, tamaño y SHA256 antes
   de publicar cada archivo mediante `hard_link`, sin sobrescribir destinos.
5. Revisar y guardar la configuración. **Descargar no activa imágenes ni prueba
   inferencia**: los roles y el motor se comprueban en la revisión.

La operación está serializada con las demás del asistente y se cancela al
cerrar Seiya. No hay descarga automática al iniciar, guardar ni detectar.

```

# Uso alternativo del operador (requiere aprobación literal y directorio nuevo
# bajo la base temporal privada; no se usa para la instalación permanente):
seiya-image-assets --download RUTA \
  --approval image21-turbo-q4-three-assets-noncommercial-evaluation
```

## 3 · Verificación y límites

```sh
# Comprueba los tres archivos ya descargados, sin transferirlos:
seiya-image-assets --verify RUTA_DE_ASSETS
```

- Seiya no incluye motores ni pesos en DMG, PKG, DEB, ZIP ni setup.
- El pin del motor y `build-evidence.json` son obligatorios; un binario
  recompilado con otro hash se rechaza hasta documentar y actualizar la
  procedencia.
- No se ha ejecutado la descarga de 10 GB, cargado el modelo ni generado un PNG
  real en este incremento. Compilar y verificar hashes **no acredita**
  inferencia, Metal, memoria suficiente ni compatibilidad del equipo.
- El port SSH/HTTP del asistente y el servicio compartido no se modifican.
  Windows/Linux no tienen este backend; solo comparten el asistente web.

## Referencias

- [Imágenes desde el chat](IMAGENES_DESDE_CHAT.md)
- [Residencia nativa](RESIDENCIA_NATIVA.md)
- [Modelo Qwen-Image 2.1](MODELO_IMAGENES_QWEN_2_1.md)
- [Operación y rollback Rust](OPERACION_RUST_EXPERIMENTAL.md)
- [Publicación](PUBLICACION.md)
