# Tienda web y pedidos sin Nexi — plan de implementación

**Objetivo:** convertir la vista de modelos en una página pública de cada negocio, con catálogo real y pedidos que lleguen a NEXA y al WhatsApp del equipo, tenga o no Nexi.

**Decisión del dueño (6 de diciembre de 2026):** en los planes sin Nexi, cada pedido web llega a **ambos lugares**. La bandeja de NEXA es el registro principal; WhatsApp es una notificación adicional. Si el aviso falla, el pedido sigue visible y el sistema reintenta sin duplicarlo.

**Estado actual:** `/vista-tiendas` presenta Mercado, Licorera, Restaurante y Café con datos de ejemplo. Su carrito solo simula productos; «Ver pedido de ejemplo» no envía nada. Al tocar la imagen del producto ya se agrega al carrito y se anima el agregado. La bandeja actual (`/pedidos`) usa `whatsapp_orders` con canales `WHATSAPP` y `POS`; la pantalla explica que Nexi toma los pedidos. No hay un canal público `WEB` ni un endpoint para crear pedidos desde el sitio.

## Contrato de producto

1. Cada negocio publica **su propia página**, con identidad, sede, horarios, modalidades (domicilio/recogida), catálogo y precios del negocio. El tipo de negocio elegido determina el diseño inicial; el comprador no puede cambiar el tipo. Los cuatro modelos siguen en la demo para comparar diseños.
2. La imagen y el botón «+» agregan una unidad. El carrito muestra cantidad y total, y la animación respeta `prefers-reduced-motion`. No se cobra ni se confirma una compra al tocar la imagen.
3. El comprador revisa productos, modalidad, datos mínimos de contacto y dirección solo si pide domicilio; confirma el pedido una vez. Ve un código y el estado «Recibido, pendiente de confirmación». La página no promete entrega ni pago completado antes de que el negocio lo acepte.
4. El pedido se guarda de forma atómica en la bandeja con `channel=WEB`, identificador de negocio/sede y clave de idempotencia. El servidor vuelve a calcular precios, disponibilidad, total y zona; nunca confía en el total del navegador.
5. Una alerta de nuevo pedido se envía al WhatsApp de **notificaciones del equipo**, configurado por sede. Esto no requiere Nexi ni abre una conversación automatizada con el comprador. El aviso lleva código, resumen y enlace a la bandeja; omite datos personales innecesarios. Un fallo se registra y reintenta con límite; no crea otro pedido.
6. En la bandeja se distinguen `WEB`, `WHATSAPP` y `POS`. El negocio acepta, rechaza, prepara, despacha y entrega según modalidad. El cliente consulta el estado mediante un enlace opaco de un solo pedido, sin exponer el listado ni datos de otros compradores.
7. Si la sede está cerrada, no tiene capacidad de entrega o no configuró WhatsApp del equipo, la página lo indica antes de confirmar. Una falla del aviso posterior al guardado aparece al personal como «Notificación pendiente», sin hacer repetir el pedido al cliente.

## Entregas ordenadas

### 1. Catálogo público por negocio

- Crear una ruta pública por identificador no secuencial o slug validado, con API de lectura que exponga solo productos publicables, precios, disponibilidad, identidad, horarios y modalidades. No exponer costos, proveedores, datos internos ni productos de otro negocio.
- Reutilizar los modelos visuales de `frontend/components/tiendas/storefront-preview.tsx` como plantillas; separar datos de ejemplo de datos reales. Seleccionar por `business_type` y configuración de marca, conservando el selector solo en demo.
- Probar aislamiento entre dos negocios, productos ocultos, precios y vista móvil. La lectura pública no utiliza permisos de cajero.

### 2. Creación de pedido web

- Crear migración nueva para canal `WEB`, configuración de página y tabla/cola de notificaciones. No editar migraciones existentes ni aplicarlas a Supabase remoto.
- Añadir endpoint público con validación de negocio/sede, rate limit, desafío anti abuso existente, límite de cantidades e idempotencia. Recalcular todo del lado del servidor y guardar pedido e ítems en una transacción.
- Añadir tipos y acceso en `frontend/lib/api/types.ts` e `index.ts`, con mock que reproduzca validaciones y confirmación. Sustituir «Ver pedido de ejemplo» en la página real por un cierre de pedido honesto; conservar el texto de simulación en la demo.
- Probar reintento, doble clic, precio alterado en el navegador, producto sin stock, sede cerrada y aislamiento entre negocios.

### 3. Bandeja y notificación doble

- Extender la bandeja y sus permisos para mostrar origen WEB, permitir aceptación y estados con las reglas actuales de preparación y entrega. La UI no debe depender de Nexi para gestionar pedidos web.
- Registrar el evento de notificación en la misma transacción del pedido. Un trabajador independiente de Nexi envía el aviso al WhatsApp del equipo y guarda intentos, éxito o fallo. Configurar número de destino por sede y comprobarlo antes de publicar la tienda.
- Probar que un aviso fallido deja el pedido visible, que el reintento no duplica pedidos ni avisos confirmados y que dos cajeros no procesan el mismo cambio de estado dos veces.

### 4. Publicación y prueba integral

- En «Página web y promociones», ofrecer «Mi página web» para editar marca, portada, horario, productos visibles, modalidades y WhatsApp del equipo; mostrar vista previa y URL pública. Solo el dueño publica o despublica.
- Probar tienda, licorera, mercado y restaurante en escritorio y móvil; pedido de domicilio y recogida; con Nexi y sin Nexi; entrega en bandeja y WhatsApp; respuesta a duplicados, fallos y cierre del negocio.
- Verificar seguridad pública y multi negocio en base local aislada antes de habilitar la publicación real. No usar datos o credenciales de producción en la demo.

## Archivos guía

- Vista actual: `frontend/components/tiendas/storefront-preview.tsx` y `storefront-preview.module.css`.
- Bandeja: `frontend/components/pedidos/whatsapp-orders-screen.tsx`, `frontend/lib/api/index.ts`, `backend/src/whatsapp/mod.rs`.
- Restricción actual de canales: `backend/supabase/migrations/20261204000100_pos_transferencia_notas_domicilio.sql`.
- Reglas de sucursal: `backend/src/settings.rs`; rutas y permisos: `frontend/lib/design-nav.ts` y `frontend/lib/route-permissions.ts`.
