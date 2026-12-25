# SS4 · Validación de extremo a extremo · macOS ARM64

**Estado:** pendiente · **Depende de:** SS1–SS3 y autorización de pruebas reales.

| ID | Estado | Tarea y evidencia de cierre |
|---|---|---|
| SS4.1 | en curso | Probar instalación limpia y apertura en entorno aislado; registrar checks de seguridad del SO, avisos de permisos de PKG y estado de firma/notarización, sin debilitar protecciones. |
| SS4.2 | pendiente | Probar actualización desde un perfil con rutas temporales y recuperar pesos existentes sin redescarga. Verificar preservación de historial y retorno al perfil anterior. |
| SS4.3 | pendiente | Probar chat e imagen real explícitos, por separado, con límites de memoria/tiempo y registro del cierre. Comprobar una interrupción controlada y una recuperación segura sin editar marcadores. |
| SS4.4 | pendiente | Revisar evidencia, umbrales y fallos abiertos; preparar guía breve y candidato verificable de macOS. Si no supera la puerta, mantener la capacidad sin anunciar. No publicar automáticamente. |


## Avance SS4

Prueba de UI con Playwright (`tests/ui_ss4_preview.cjs`, script
`scripts/run_ss4_preview_ui.sh`) contra el servidor efímero `--preview` en
127.0.0.1:8016: sin instalador, modelos, redes externas ni cambios en la app
instalada. Resultado: sin selector de ruta del motor, estado de modelos
consultado, licencias/tamaños/hashes visibles y controles de recuperación
ocultos cuando no hay bloqueo. Chromium se tomó de la caché existente de
Playwright (no se descargó).

Esto es una prueba de UI con mocks: **no acredita instalación, inferencia,
permisos del SO ni recuperación real**. SS4.1–SS4.4 siguen abiertas hasta
probar en un equipo con autorización explícita.


## Prueba real de generación de imagen (30 nov 2026)

Autorizada por el usuario, aislada del preview y de la app instalada:
- Entradas: tres assets con hashes verificados contra el manifiesto; `sd-cli`
  ARM64 compilado en `~/projects/seiya/seiya-runtime/stable-diffusion.cpp`.
- Comando: 512x512, 8 pasos, CFG 1.0, Euler, semilla 42, lote 1, preset
  `qwen-image-2.1-turbo`, sin metadata.
- Salida: `exit=0`; PNG 512x512 RGBA generado en 152,43 s de muestreo/decodificado
  (157,71 s reales). SHA256
  `8022fc6c3ed33faab3de7f865559f6fc78600a96959ba00ddb88f1d6f489fdaa`.
- Recursos: pico de memoria residente 6.414.696.448 B, footprint pico
  13.303.720.088 B, 0 swaps; Apple M4 con Metal, 9.067 MB de pesos en RAM.
- Limpieza: proceso `sd-cli` terminado; no apareció un marcador nuevo en
  coordinación; enlaces del directorio temporal retirados sin tocar los modelos.
- Copia de la imagen en `~/Desktop/Seiya-imagen-prueba-real.png`.

Esto valida el motor y los modelos, **no** el flujo completo de Seiya con la app
instalada: no se probó instalación del nuevo DMG, importación desde la UI,
revisión de permisos del SO, actualización de perfil ni chat real.
