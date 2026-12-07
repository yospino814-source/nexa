# Nexa POS

Punto de venta en la nube para licorerías y tiendas de barrio.

- `frontend/`: app web (Next.js). `app/` contiene rutas, `components/` componentes por función, `lib/` API/estado/utilidades, `public/` archivos servidos al navegador y `design/` diseños históricos de Stitch.
- `backend/`: API Rust, pruebas y migraciones de Supabase.
- `soporte/`: microservicio Rust del bot público de la landing (responde dudas con un LLM y un corpus versionado). Contrato en `soporte/openapi.yaml`.
- `docs/`: documentación activa de producto, decisiones, roles y plan de venta.
- `referencias/`: imágenes originales aprobadas para orientar el diseño; no se sirven directamente desde la app.
- `despliegue/`: Docker, Caddy y guía para el VPS.
- `antigravity/`: especificaciones y reportes históricos de los módulos.

## Dónde va cada archivo nuevo

| Archivo | Ubicación |
|---|---|
| Ruta o pantalla web | `frontend/app/`, dentro del grupo público, administrativo u operativo que corresponda. |
| Componente de una función | `frontend/components/<función>/`, junto a su CSS local cuando haga falta. |
| Acceso a datos, tipos y estado compartido | `frontend/lib/`, respetando la API central y el modo demo. |
| Imagen que carga el navegador | `frontend/public/<función>/`. Conservá el original de referencia en `referencias/`. |
| Decisión o plan vigente | `docs/`, en la carpeta del tema. Los diseños históricos permanecen en `frontend/design/` y `antigravity/`. |
| Servicio o binario nuevo | Carpeta propia en la raíz (como `soporte/`), con su `Cargo.toml`, su Dockerfile en `despliegue/` y su fila en este README. |

Antes de mover archivos existentes, comprobá imports, rutas y enlaces en documentación. Varios documentos históricos citan ubicaciones actuales.

Cada carpeta conserva su historial de commits original.
