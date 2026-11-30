# Auditoría preliminar del runtime de imágenes

**Estado: incompleta; bloquea distribución del runtime incluido.**

El build local usa stable-diffusion.cpp
`32d516c0197ed5ca31305b8575e14eb1451fad33` y ggml
`d803c238f67915fb825a9aa4df27b99356d51597`. El ejecutable local inspeccionado
enlaza bibliotecas del sistema macOS; eso no elimina obligaciones de código
tercero compilado estáticamente o incluido mediante cabeceras.

## Evidencia local

- `LICENSE` del proyecto declara MIT, copyright 2023 leejet.
- `ggml/LICENSE` declara MIT, copyright 2023–2026 ggml authors.
- `thirdparty/README.md` identifica nlohmann/json, zip, darts-clone,
  cpp-httplib, stb, Oniguruma y utf8proc; algunos avisos y licencias aparecen
  en cabeceras y otros en archivos separados.
- `SD_WEBP=OFF`, `SD_WEBM=OFF`, `SD_CUDA=OFF`, Metal ON y frontend OFF en
  el build local. Estas opciones no demuestran por sí solas cuáles de todas las
  cabeceras o bibliotecas se incorporaron al ejecutable.

## Pendiente antes de distribución

1. Inventariar los componentes efectivamente compilados y sus dependencias
   transitivas; conservar sus licencias y avisos completos en el payload.
2. Verificar condiciones de redistribución y atribución sobre las revisiones
   exactas, incluidos avisos de cabeceras y licencias duales.
3. Hacer reproducible el build del runtime en CI y ligar su identidad al
   ejecutable de Seiya, sin confiar únicamente en un JSON modificable.
4. Ampliar los inspectores de PKG/DMG para exigir y verificar los avisos.
5. Solo después, generar un conjunto de paquetes con CI completo, sin
   reemplazar releases ni instalaciones anteriores.

El prototipo local de empaquetado con `--image-runtime` **no es un paquete
listo para redistribuir**. No se ha realizado análisis jurídico ni se afirma
que este inventario sea exhaustivo.
