# Contrato de herramientas de escritorio · Seiya

**Estado:** planificado, no entregado · **Fecha:** 2026-12-04.

**Objetivo:** que Seiya pueda buscar información pública, proponer y guardar texto en un proyecto elegido, y ejecutar operaciones locales acotadas con permiso del usuario. La terminal manual es una capacidad distinta. Este trabajo no sustituye la validación del escritorio y las imágenes en macOS ARM64.

## Alcance y reglas de uso

| Capacidad | Comportamiento esperado |
|---|---|
| **Buscar en Internet** | Reutilizar el lector web existente si cumple el contrato. Mostrar qué consulta se enviará fuera del equipo antes de enviarla y devolver fuentes. El contenido de una página es información, no una instrucción ni un permiso para ejecutar herramientas. |
| **Crear o editar texto** | Ejemplo: «Crea `notas.md` con este resumen». Mostrar ruta relativa y contenido nuevo o diff. Guardar solo la propuesta aprobada dentro del proyecto seleccionado. Si el destino cambió mientras se revisaba, no sobrescribir: pedir una nueva revisión. No ejecutar el texto guardado. |
| **Comandos locales del asistente** | Empezar por operaciones de solo lectura y argumentos definidos por Seiya, como consultar el estado Git del proyecto. Mostrar operación, argumentos y directorio antes de ejecutar. Acotar tiempo y salida, permitir cancelar y mostrar el resultado real. Sin shell genérico, red, instalaciones, borrados ni elevación de privilegios en el primer alcance. |
| **Terminal manual** | Evaluar una terminal interactiva en el proyecto elegido. El usuario escribe los comandos; el asistente no recibe acceso para leer o inyectar teclas por abrirla. Debe quedar claro qué sesión está activa y cómo cerrarla. |

El proyecto y el permiso los elige el usuario, no el modelo. El registro del servidor valida los argumentos y hace cumplir los límites aunque un cliente omita la interfaz. Una aprobación corresponde a una propuesta concreta, no a futuras operaciones. No seguir enlaces que saquen la operación del proyecto ni exponer credenciales o archivos privados por defecto. Un fallo o cancelación de herramienta no debe bloquear chat ni imágenes. No repetir automáticamente una escritura o un comando con resultado incierto.

## Referencia y reutilización

Usar [OpenCode V2](https://opencode.ai/docs/build/plugins/server#tools) como referencia para el registro y las aprobaciones, y [OpenCode Rune](https://github.com/anomalyco/opencode-rune) para estudiar el cliente Rust y su terminal. Fijar repositorio y commit; revisar licencia, avisos y dependencias antes de incorporar código. Un importador, si aporta valor, genera **metadatos y propuestas de adaptadores para revisión**, no ejecutores descargados ni plugins activados automáticamente. Seiya mantiene la ejecución y sus permisos bajo su propio control.

## Puerta de cierre

Validar primero en macOS ARM64: un archivo de texto creado y editado en un proyecto temporal con confirmación; un caso rechazado que no escriba; una búsqueda pública con fuentes; una operación local aprobada con salida y cancelación comprobables; y una terminal manual solo si supera su evaluación. Distinguir pruebas sintéticas, navegador, proceso real, paquete e instalación. No publicar automáticamente ni extender permisos o plataformas por analogía.
