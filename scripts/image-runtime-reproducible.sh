#!/bin/sh
# SS1.2 · reproducir el motor incluido desde fuentes fijadas.
# No instala paquetes del sistema, no descarga pesos y no ejecuta sd-cli.
set -eu

SD_CPP_REV=32d516c0197ed5ca31305b8575e14eb1451fad33
GGML_REV=d803c238f67915fb825a9aa4df27b99356d51597
OUT="${1:?Uso: image-runtime-reproducible.sh DIRECTORIO_SALIDA}"

command -v git >/dev/null
command -v cmake >/dev/null
command -v shasum >/dev/null

case "$(uname -s)" in Darwin) ;; *) echo 'Solo macOS ARM64 en este sprint' >&2; exit 1 ;; esac
case "$(uname -m)" in arm64) ;; *) echo 'Se requiere ARM64' >&2; exit 1 ;; esac

mkdir -p "$OUT"
src="$OUT/stable-diffusion.cpp"
if [ ! -d "$src/.git" ]; then
  git clone --filter=blob:none https://github.com/leejet/stable-diffusion.cpp.git "$src"
fi
(cd "$src" && git checkout --detach "$SD_CPP_REV" && git submodule update --init --depth 1 ggml)
(cd "$src/ggml" && test "$(git rev-parse HEAD)" = "$GGML_REV")

cmake -S "$src" -B "$src/build" -DCMAKE_BUILD_TYPE=Release \
  -DSD_METAL=ON -DSD_CUDA=OFF -DSD_WEBP=OFF -DSD_WEBM=OFF \
  -DSD_SERVER_BUILD_FRONTEND=OFF
cmake --build "$src/build" --target sd-cli --parallel 1

bin="$src/build/bin/sd-cli"
test -x "$bin"
hash=$(shasum -a 256 "$bin" | cut -d ' ' -f 1)
printf 'source=%s\nggml=%s\nbinary_sha256=%s\n' "$SD_CPP_REV" "$GGML_REV" "$hash" > "$OUT/IMAGE-RUNTIME.txt"
printf 'Revisar IMAGE-RUNTIME.txt; compilar no demuestra inferencia ni licencias completas.\n'
