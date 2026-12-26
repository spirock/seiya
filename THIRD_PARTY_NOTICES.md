# Dependencias y procedencia de Seiya

El árbol activo ya no incluye el motor, kernels, interfaces o paquetes del
proyecto anterior. Sus avisos originales se conservan en el historial Git y
en la copia local anterior a la limpieza; no se atribuye ese trabajo a Seiya.
El repositorio público Seiya parte de un snapshot nuevo: el historial y backup
del legado se conservan solo localmente, no se distribuyen con ese snapshot.
El texto Apache-2.0 de `LICENSE` se conserva.

## Núcleo Rust

- `serde` / `serde_derive`: MIT OR Apache-2.0.
- `serde_json`: MIT OR Apache-2.0.
- Las versiones y dependencias transitivas quedan fijadas en `Cargo.lock`.
  Revisar sus avisos antes de distribuir binarios.

## Servidor Rust experimental

Declaraciones de licencia verificadas en metadata de las versiones resueltas:

- Axum 0.8.9 y Tokio 1.53.3: MIT.
- libc 0.2.191: MIT OR Apache-2.0; bindings macOS usados directamente por
  seiya-observe para metadata y listado de hijos propios. No se copia código XNU.
- subtle 2.6.1: BSD-3-Clause.
- Tower 0.5.3 y http-body-util 0.1.5: MIT (dependencias de tests directas;
  algunas también forman parte del grafo transitivo HTTP).
- Reqwest 0.12.28: MIT OR Apache-2.0 (solo HTTP local/JSON; sin TLS).
- UUID 1.28.0: Apache-2.0 OR MIT (generación de IDs v4).
- tokio-rustls 0.26.6: MIT OR Apache-2.0; rustls 0.23.46: Apache-2.0 OR ISC OR MIT.
- webpki-roots 1.0.11: CDLA-Permissive-2.0; ring 0.17.14: Apache-2.0 AND ISC.
- html5ever / markup5ever: MIT OR Apache-2.0; tokenizer HTML usado sin copiar
  un motor externo. Declaraciones exactas de cada transitiva en su manifest.

No se copió implementación de servidores o herramientas del proyecto anterior.
La resolución completa está fijada en `Cargo.lock`; generar inventario de
dependencias/avisos transitivos y revisión de vulnerabilidades antes de una
distribución. Esta comprobación de metadata no sustituye esa auditoría.

## Componentes externos, no incluidos en los instaladores actuales

- Python, runtimes MLX/MLX-LM u Ollama y modelos descargados por separado.
- `curl` del sistema para la búsqueda web del prototipo.
- OpenCode es un cliente externo; no se ha copiado su implementación de tools.

## Código de Rune incluido

Seiya reutiliza `crates/rune-kit/src/diff/myers.rs` y sus pruebas
`myers_tests.rs` de [Rune, revisión `6f0df42`](https://github.com/anomalyco/rune/tree/6f0df42b84991341134f5dea59aad0ac73bd59ac/crates/rune-kit/src/diff),
la revisión de `rune-kit` fijada por OpenCode Rune en `ce1cff2`. Se copia
el algoritmo de comparación, sin importar la interfaz Rune ni invocar un
servidor OpenCode. Las copias están en
`crates/seiya-server/src/tools/rune_diff/`; se omitió la prueba que depende
del módulo separado de resaltado por palabras.

```text
MIT License

Copyright (c) 2026 Anomaly

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Terminal de escritorio

Archivos de distribución de `@xterm/xterm` 6.0.0 y `@xterm/addon-fit`
0.11.0 se sirven localmente desde `crates/seiya-server/src/tools/vendor/xterm/`.
`portable-pty` 0.9.0 (WezTerm) proporciona la PTY nativa.

```text
MIT License

xterm.js:
Copyright (c) 2017-2019, The xterm.js authors (https://github.com/xtermjs/xterm.js)
Copyright (c) 2014-2016, SourceLair Private Company (https://www.sourcelair.com)
Copyright (c) 2012-2013, Christopher Jeffrey (https://github.com/chjj/)

addon-fit:
Copyright (c) 2019, The xterm.js authors (https://github.com/xtermjs/xterm.js)

portable-pty:
Copyright (c) 2018 Wez Furlong

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

Las licencias de pesos y runtimes son independientes. Antes de empaquetar un
modelo, runtime, framework de UI o código de terceros, verificar la licencia
exacta, redistribución, atribución, recursos y dependencias de la versión elegida.
Este archivo no certifica compatibilidad legal de componentes aún no elegidos.
## Seiya Tools para macOS ARM64

El motor opcional `Contents/Resources/tools/seiya-tools` integra OpenCode
SDK/Core 2.4.5 y el runtime Bun 1.4.5. `rg`, de
`@vscode/ripgrep-darwin-arm64` 1.18.0, se incluye junto al motor.
El directorio incluye `LICENSES.txt` con los avisos de OpenCode, Bun,
ripgrep y las dependencias de la compilación. Las versiones y sus
integridades están en `swarm-app/tools/package-lock.json`.
