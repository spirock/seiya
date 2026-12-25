# Inventario de licencias · motor de imágenes macOS

Revisión documental de las fuentes fijadas para el motor incluido:

- stable-diffusion.cpp `32d516c0197ed5ca31305b8575e14eb1451fad33`
- ggml `d803c238f67915fb825a9aa4df27b99356d51597`

No sustituye una revisión legal. `build/compile_commands.json` confirma qué
fuentes se compilan; la lista de avisos cubre esas fuentes y las cabeceras
incorporadas.

| Componente | Aviso conservado | SHA256 del aviso |
|---|---|---:|
| stable-diffusion.cpp (MIT, leejet 2023) | `LICENSE-stable-diffusion-cpp.txt` | `b53fa08f515cb5a6fff7b9fd8fcd0961a4b80df29d74372d25e1f9171aa042ee` |
| ggml (MIT, ggml authors 2023–2026) | `LICENSE-ggml.txt` | `94f29bbed6a22c35b992c5c6ebf0e7c92f13b836b90f36f461c9cf2f0f1d010d` |
| darts-clone | `LICENSE-darts-clone.txt` | `155f59997298ee336602c49f9c1110f268ac394ca2197eb02647a3555935ad52` |
| Oniguruma (BSD-2-Clause) | `LICENSE-oniguruma.txt` | `0dff717fb611b9c9bd9776a5df9c4e029030f8dbc023b77f3678cf495495b933` |
| utf8proc (MIT y licencias de datos Unicode) | `LICENSE-utf8proc.txt` | `767edbcafb23016d7f203aaf2cbdef5690ad58bcede52ee241427dcb816cd644` |
| zip / kuba-- (permiso MIT sin línea de copyright en el archivo publicado) | `LICENSE-zip.txt` | `24ef70599ae6e3dd76c2520421212f39da04a817170eb86b5b0f1f92dac22f6b` |
| nlohmann/json (MIT, bloque SPDX de la cabecera) | `LICENSE-json-header.txt` | `ca5be15f9c22e3295ff660b78bc527d3ae1da201fcee32a7d5a61f3c91985cb8` |
| cpp-httplib (MIT, bloque de la cabecera) | `LICENSE-httplib-header.txt` | `b3b3eec6024cf0c2d45b92e58ef2ba70044d93ce108dfda62b7e7dc21d8adbc8` |
| stb (MIT o dominio público, bloque de la cabecera) | `LICENSE-stb-header.txt` | `ac68af3b2aeaec848682dacc3f7354184d6ad1644906075ef9ecb9823bda7ed8` |

El build local desactiva CUDA, WebP, WebM y frontend. Esas opciones no eliminan
la obligación de atribuir código incluido estáticamente.

## Excepción de texto legal

Los avisos copiados conservan sus bytes originales, incluidos espacios finales
y saltos CRLF. `git diff --check` los marca; no se normalizan para no alterar
texto legal. Los hashes se calculan sobre los bytes tal cual.
