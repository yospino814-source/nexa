# Brechas y decisiones

Actualizado: 2026-12-07 · Lista de trabajo, no autorización de implementación.

## Primero: dejar claro qué se puede vender

1. Probar POS, caja, inventario, cartera y reportes con datos y roles representativos en el entorno adecuado.
2. Verificar la configuración real de Meta, asistente IA, extracción de facturas y proveedor fiscal antes de anunciar esos servicios.
3. Convertir [[Servicios y estado]] en una ficha comercial por plan después de cerrar precios, soporte, límites y requisitos. `docs/planes-y-costos.md` es borrador.

## Mejoras de producto visibles en las fuentes

| Tema | Estado de la decisión | Próxima definición |
|---|---|---|
| Nexi | Se acordó preservar mascota; chat actual es de consulta. | Elegir primera necesidad y usuario; ver [[Nexi]]. |
| Perfil y capacidades | Decidido: el tipo de negocio es un punto de partida; peso, mesas y demás operaciones son combinables. | Definir dependencias y comportamiento al activar/desactivar por sede; ver [[Tipos de negocio]]. |
| Barbería y belleza | Decidido: Nexi confirma citas por WhatsApp según servicio/profesional y las añade a su calendario; n8n automatiza los envíos. Nada de esto aparece implementado. | Precisar “las partes”, calendario externo, cambios/cancelaciones y alcance de la página; ver [[Barbería y belleza]]. |
| Pagos | La hoja de ruta anterior cita Bold; visión posterior propone Wompi. | Procesador por canal, registro manual frente a confirmación y conciliación. |
| Facturación | Código presente; activación condicionada. | Prueba sandbox y elegibilidad del negocio con asesoría competente. |
| Tienda/licorería | Foco comercial inmediato. | Pilotos, rendimiento de POS, peso/presentaciones y pedidos/domicilios. |
| Gastronomía | Cuentas y datos parciales; visión exige cuentas individuales desde el inicio gastronómico. | Especificar división, cocina, ingredientes y cobro concurrente. |
| Offline | Pendiente; hoy se trabaja con internet. | Alcance seguro, pagos permitidos, cola e idempotencia. |
| VPS y cuentas | [[Inicio]] registra intención de PostgreSQL/autenticación propia. | Confirmar arquitectura y pruebas antes de actualizar promesas o migrar. |

## Preguntas para la conversación de producto

1. Si Nexi solo pudiera resolver **una** necesidad muy bien durante el primer mes de clientes, ¿sería enseñar a usar NEXA, responder con cifras del negocio o detectar oportunidades y alertas?
2. ¿Qué operación tendrá el primer piloto: mostrador, mesas, venta por peso, domicilios o una combinación? ¿Qué tres tareas repite su dueño cada día?
3. ¿Qué servicios quiere ofrecer **desde el lanzamiento** y cuáles mostrar como próximos? ¿Habrá instalación y soporte humano incluidos o por separado?
4. ¿Cuál es el plan/precio vigente para la primera oferta? Los documentos actuales contienen propuestas distintas.

Al resolver una pregunta, registrar fecha, decisión, motivo y fuente en esta nota; actualizar [[Qué es NEXA]], [[Tipos de negocio]], [[Servicios y estado]] o [[Nexi]] y enlazar la decisión. Si cambia una regla difícil de revertir, evaluar un ADR en `docs/`.
