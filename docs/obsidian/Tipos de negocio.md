# Tipos de negocio

Actualizado: 2026-12-07 · Modelo acordado: **perfil inicial + capacidades configurables**.

El nombre del negocio orienta el inicio y el vocabulario. No determina todo lo que puede hacer. Una misma sede puede combinar abarrotes, fruver y carnicería; también mostrador, productos por peso, mesas y domicilios si esas capacidades están implementadas y habilitadas. Otra sede del mismo negocio puede operar distinto. Ver [[Qué es NEXA]] y [[Servicios y estado]].

## Núcleo común

Todos necesitan, según permisos, ventas o servicios, pagos, caja, clientes, personal y reportes. Los comercios que venden bienes agregan catálogo físico, inventario y compras; los que prestan servicios agregan agenda, duración y disponibilidad. Un mismo negocio puede hacer ambas cosas. Las diferencias principales son **qué ofrece, cómo se atiende y cómo se entrega**.

| Dimensión | Opciones que debemos modelar | Ejemplo |
|---|---|---|
| Surtido o secciones | Abarrotes, frutas y verduras, carnes, bebidas u otras categorías en un mismo catálogo. | Un minimercado vende arroz, tomates y carne en la misma caja. |
| Oferta de servicios | Servicio, duración y profesional que puede prestarlo. | Un salón ofrece corte y color con profesionales distintos. |
| Forma de venta del producto | Unidad, peso, presentación, receta o combinación. | La tienda vende arroz empacado y queso por gramos. |
| Atención | Mostrador, mesa, cuenta abierta o pedido a distancia. | La licorería vende botellas en caja y sirve bebidas en mesas. |
| Preparación | Producto listo o preparación con insumos y cocina/barra. | El bar prepara cocteles; una tienda puede preparar café. |
| Entrega | Inmediata, recogida o domicilio. | El restaurante atiende mesas y también envía pedidos. |
| Relación comercial | Pago inmediato, fiado autorizado, promociones. | La tienda activa fiado; el bar puede dejarlo apagado. |
| Organización | Una o varias sedes, bodegas, cajas y roles. | Dos locales comparten el negocio, pero cada uno controla su caja. |
| Agenda y presencia pública | Horarios de profesionales y trabajos publicados. | Nexi informa por WhatsApp cuándo hay barberos disponibles; la página muestra sus cortes. |

Las secciones del surtido se expresan en el catálogo; la unidad de venta y reglas de inventario corresponden a cada producto. Las formas de atención y organización se configuran por sede cuando corresponda. Esto es un modelo de **producto**, no una afirmación de que todos los interruptores existan hoy en la interfaz. El código actual ya guarda un `business_type` y opciones como `uses_tables`, `uses_credit`, `uses_warehouses` y `uses_alcohol` por sede; la venta por peso de extremo a extremo y otras capacidades necesitan validación o desarrollo.

## Perfiles iniciales, combinables

| Perfil elegido al empezar | Sugerencia inicial | Combinaciones válidas |
|---|---|---|
| Comercio de productos | Mostrador, catálogo y reposición. Puede comenzar como tienda, minimercado, fruver o carnicería. | En el mismo local puede tener abarrotes, fruver y carnicería; vender por unidad y peso; activar fiado, domicilios o mesas si corresponde. |
| Licorería/bar | Bebidas, mostrador, pedidos y control de existencias. | Con mesas activas atiende salón; sin mesas funciona como licorería de mostrador. Puede activar preparación de bebidas o cocina si corresponde. |
| Restaurante/comidas rápidas/cafetería | Preparación y pedidos; mesas según operación real. | Puede trabajar solo por mostrador, solo con mesas o con ambos. |
| Barbería/salón de belleza | Servicios, profesionales y atención por cita o llegada. | Nexi informa disponibilidad por WhatsApp; la página muestra trabajos por profesional. Puede vender productos además de servicios. Ver [[Barbería y belleza]]. |
| Otro | Núcleo común y preguntas de configuración. | Se compone con las capacidades que necesite, sin forzarlo a una categoría. |

**Ejemplo decisivo:** dos locales venden cerveza. A atiende solo en mostrador; B también sirve en mesas. El catálogo puede parecerse, pero B necesita cuentas por mesa y quizá comandas. Cambiar la opción de mesas modifica el flujo de atención; no convierte al negocio en otro tipo ni altera ventas históricas.

**Otro ejemplo:** un minimercado registra arroz por paquete, tomate por kilogramo y carne por kilogramo en una sola venta y una sola caja. Fruver y carnicería son secciones de su surtido. También podrían existir como comercios independientes con el mismo núcleo y solo las secciones que usan.

## Configuración guiada por Nexi

Nexi debería preguntar por operaciones concretas, no asumirlas por la etiqueta del negocio: “¿Qué productos o servicios ofrecés?”, “¿Cuáles productos vendés por peso?”, “¿Atendés mesas?”, “¿Trabajás con citas y profesionales?”, “¿Hacés domicilios?”, “¿Fiás?”, “¿Tenés más sedes?”. Con las respuestas, explica opciones disponibles y deja al dueño confirmar. Una función no implementada no debe aparecer como activable. Ver [[Nexi]] y [[Brechas y decisiones]].

## Preguntas aún abiertas

- ¿La opción de mesas se define por sede, y qué pasa con cuentas abiertas al apagarla?
- ¿La venta por peso se configura por producto, con equipos opcionales como báscula, o requiere además un ajuste general de la sede?
- ¿Qué combinaciones requieren cocina/comandas y cuáles solo una cuenta abierta?

Fuentes del estado actual: `../../backend/src/settings.rs`, `../../backend/src/accounts.rs`, `../../frontend/lib/business-xp.ts`, `../../frontend/components/configuracion/settings-screen.tsx`. El diseño posterior está en `../nexa-redisenio/PRODUCTO.md`.
