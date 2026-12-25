# ADR 0078 · Motor de imágenes en la aplicación macOS

**Estado: propuesta, no implementada.**

## Objetivo

El instalador macOS ARM64 debe poder incluir un `sd-cli` compatible dentro de
la aplicación sin requerir una ruta temporal del equipo de desarrollo.
Los pesos se mantienen separados y requieren consentimiento explícito.

## Alternativas

1. Copiar el ejecutable del equipo de desarrollo al repositorio: acopla la
   distribución a un binario local, dificulta reproducirlo y no demuestra la
   procedencia del CI. No se adopta.
2. Descargar un ejecutable arbitrario al abrir la aplicación: introduce red y
   ejecución implícitas, sin una raíz de confianza suficiente. No se adopta.
3. Compilar en CI las revisiones fijadas de sd.cpp y ggml, empaquetar el binario
   y registrar su hash en el manifiesto del build. La identidad esperada debe
   ligarse al ejecutable de Seiya del mismo build, no solo a un JSON modificable
   junto al runtime. Revisar licencias y dependencias antes de distribuir.

Se propone la alternativa 3. Implementación local parcial: la variable de build
`SEIYA_IMAGE_RUNTIME_SHA256` fija en el binario Rust la identidad aprobada de
ese build; sin variable se conserva el hash anterior para rollback. El
empaquetador recibe el hash explícito y valida el runtime y el payload.
Falta verificar automáticamente que el hash pasado al empaquetador coincide con
el incorporado en ambos ejecutables Rust, y fijar compilación y procedencia en
CI antes de distribuir. Un hash no demuestra por sí solo procedencia.

## Migración y límites

- Conservar el perfil existente y la aplicación previa; no instalar ni borrar
  automáticamente. El motor incluido debe detectarse sin cargar modelos.
- El perfil nuevo debe poder seleccionar la ruta incluida; la selección no
  elimina perfiles con rutas externas. Las rutas de assets no deben depender
  del directorio temporal del equipo de desarrollo.
- Mantener rechazo ante alteraciones y fallos de procedencia; comprobar también
  que la ubicación del binario pertenece al payload validado. No aceptar como
  prueba un `build-evidence.json` escrito por el usuario junto a un binario.
- Ampliar allowlists, inspección de PKG/DMG, licencias, tests y rollback antes de
  distribuir. Compilar no demuestra instalación, uso de Metal o inferencia real.
- El motor de esta decisión es para macOS ARM64; no afirmar soporte equivalente
  de Windows o Linux sin adaptadores y pruebas correspondientes.
