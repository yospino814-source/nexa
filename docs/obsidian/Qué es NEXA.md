# Qué es NEXA

Actualizado: 2026-12-07 · Estado: definición de producto en evolución.

**NEXA POS** es una plataforma colombiana para vender y administrar negocios con una o varias sedes. Su núcleo actual une punto de venta, caja, productos, inventario, compras, clientes y reportes. La meta inmediata documentada es que tiendas de barrio y licorerías puedan usarla todos los días. Se añadió a la visión el perfil de barberías y salones de belleza, basado en servicios, profesionales, disponibilidad y portafolio; requiere desarrollo. La expansión gastronómica y digital también requiere entregas adicionales.

## Problema que resuelve

El dueño necesita saber qué vendió, qué tiene, qué debe comprar, cuánto dinero entró y quién hizo cada operación. El personal necesita cobrar rápido con permisos acordes a su trabajo. NEXA debe mantener una sola historia coherente de venta, pago, stock y caja por negocio y sede.

## Conceptos

| Término | Significado en estas notas |
|---|---|
| Negocio | Comercio que administra sus datos y usuarios; en el código, `tenant`. |
| Sede | Local físico u operación diferenciada dentro del negocio; en el código, `branch`. |
| Canal | Lugar donde nace el pedido o venta: mostrador, WhatsApp o, a futuro, web. |
| Módulo | Capacidad que el negocio puede usar según disponibilidad, configuración y permisos. |
| Tipo de negocio | Perfil inicial de lenguaje, accesos y sugerencias; no restringe por sí mismo cómo puede vender el comercio. |
| Capacidad | Forma de operar que se configura cuando existe: mesas, fiado, venta por peso, cocina o domicilios, entre otras. |
| Sección del surtido | Grupo de productos que vende un comercio, como abarrotes, fruver o carnicería; varios grupos pueden convivir en una sede. |
| Profesional | Persona que presta servicios en una sede, como barbero o estilista; puede tener agenda y trabajos publicados. |
| Servicio | Valor ofrecido al comercio, que puede combinar varios módulos y trabajo humano. |
| Nexi | Identidad de la asistente de NEXA; hoy aparece en varias experiencias con alcances distintos. |

Una sucursal no es otro negocio. Compartir usuario entre negocios tampoco autoriza compartir sus datos. La operación vigente depende de internet; el POS sin conexión sigue en la hoja de ruta.

**Modelo acordado:** NEXA parte de un núcleo común y se adapta por surtido y capacidades. “Tienda”, “minimercado”, “fruver”, “carnicería”, “licorería” y “bar” son descripciones iniciales, no compartimentos cerrados. Un minimercado puede vender abarrotes, frutas y carnes en la misma caja; una licorería puede activar mesas y operar como bar. El tipo de negocio no debe bloquear una capacidad compatible. Activar una opción depende de que la función exista y esté verificada.

## Cómo leer el producto

[[Tipos de negocio]] describe flujos concretos. [[Servicios y estado]] distingue lo construido de lo propuesto. [[Nexi]] define cómo acompaña a cada usuario. [[Brechas y decisiones]] recoge lo que falta decidir o mejorar.

## Fuentes principales

Ver [[Fuentes y actualización]]. Resumen del repositorio: `../../README.md` y `../../CLAUDE.md`. Visión posterior: `../nexa-redisenio/PRODUCTO.md`. La visión posterior expresa alcance deseado, no certificación de funcionamiento.
