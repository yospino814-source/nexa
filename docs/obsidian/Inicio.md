# NEXA: contexto de trabajo

Actualizado: 2026-12-07. Comprobar el estado del código y de las pruebas antes de tomar decisiones.

## Proyecto

- `backend/`: API Rust y migraciones PostgreSQL en `supabase/migrations/`.
- `frontend/`: aplicación Next.js; las llamadas de datos pasan por `lib/api/`.
- `despliegue/`: configuración de despliegue existente.
- Las reglas de permisos, sucursales y negocios deben verificarse con pruebas de aislamiento.

## Decisiones y pendientes

- Se quiere usar PostgreSQL en el VPS y dejar de depender de Supabase para las cuentas. La autenticación propia aún no está implementada ni verificada.
- No hay datos de clientes reales que migrar. La base nueva debe conservar y probar las reglas de acceso existentes.
- La última versión publicada como punto de partida es `b8ac83e`; verificar Git antes de trabajar.
- La prueba del backend en el VPS quedó detenida porque PostgreSQL no podía leer el directorio temporal de migraciones. Falta ejecutarla y revisar el resultado.
- Hay cambios locales no confirmados en las pruebas del backend y una eliminación local de la plantilla CSV; revisarlos antes de sustituirlos.

## Consultas de código

Desde la carpeta `nexa`, usar `codegraph.cmd query NOMBRE` para buscar símbolos, `codegraph.cmd callers NOMBRE` para localizar llamadas y `codegraph.cmd sync` para actualizar el índice después de cambios. El índice `.codegraph/` es local y se regenera con `codegraph.cmd init --yes .`.

La instrucción en `AGENTS.md` pide sincronizar antes de consultar el índice y después de modificar código. El servidor MCP de Codegraph también puede vigilar archivos mientras está ejecutándose, pero su conexión a Codex aún no está configurada.

Para usar estas notas en Obsidian, abrir `nexa/docs/obsidian` como bóveda existente. No guardar contraseñas ni tokens en las notas.

## Mapa de esta bóveda

Abrí la vista **Grafo** de Obsidian: los enlaces internos conectan las notas. Este índice conserva el contexto técnico anterior y añade el mapa de producto.

- [[Qué es NEXA]] — propósito, alcance y lenguaje común.
- [[Tipos de negocio]] — cómo se usaría NEXA según el negocio.
- [[Barbería y belleza]] — servicios, disponibilidad por WhatsApp y portafolio por profesional.
- [[Servicios y estado]] — catálogo de capacidades con su estado comprobable.
- [[Nexi]] — identidad, funciones actuales y diseño de la asistente.
- [[Brechas y decisiones]] — mejoras priorizadas y preguntas para Pedro.
- [[Fuentes y actualización]] — procedencia y reglas para mantener el contexto confiable.

**Regla de lectura:** una propuesta en estas notas no equivale a una función lista para vender. Verificá código, pruebas, configuración y operación real antes de afirmarlo.
