# Índice de código

Para tareas que requieran explorar o modificar código, si Codegraph está disponible e inicializado, ejecuta `codegraph sync` desde la raíz antes de consultar el índice y al finalizar los cambios. En PowerShell de Windows puede usarse `codegraph.cmd sync`.

Usa el índice para localizar símbolos y relaciones; verifica los detalles en los archivos fuente. Si Codegraph falla o no está instalado, continúa con búsquedas de texto y comunica la limitación cuando sea relevante.

Las instrucciones específicas de cada directorio siguen siendo aplicables.

## Depuración y corrección de fallos

- Reproduce siempre el fallo con una prueba automatizada antes de modificar el código de producción.
- Confirma que la prueba falla por el motivo esperado e identifica la causa raíz.
- Si un bloqueo técnico impide reproducir el fallo, documéntalo antes de continuar.
- Aplica el cambio mínimo necesario, comprueba que la prueba pasa y ejecuta las pruebas de regresión relacionadas.

## Cambios quirúrgicos

- Modifica únicamente los archivos necesarios. Evita refactorizaciones ajenas al problema y abstracciones innecesarias.
- Preserva los contratos de API y las reglas de negocio.
- No actualices dependencias sin autorización ni elimines pruebas para conseguir una ejecución exitosa.

## Verificación obligatoria

- En Rust, ejecuta `cargo check` y `cargo test` según corresponda en los servicios afectados.
- En el frontend, ejecuta `npm run lint`, `npm run build` y las pruebas relacionadas.
- Verifica los flujos de interfaz afectados con Playwright cuando esté disponible.
- En n8n, prueba con eventos simulados y entregas deshabilitadas.
- No declares una corrección completada sin evidencia. Informa qué comprobaste y qué quedó pendiente.

## Seguridad

- No expongas secretos, tokens ni credenciales.
- No utilices datos de producción en pruebas automatizadas.
- Revisa el contenido de los scripts externos antes de ejecutarlos.
- No apliques correcciones automáticas de dependencias sin autorización.
- No modifiques producción sin autorización explícita.
