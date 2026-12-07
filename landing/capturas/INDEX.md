# Capturas de Nexa POS (modo demo, datos mock)

Origen: app real en `localhost:3200` (modo demo), Chrome headless. Escritorio 1440x900 a 2x (2880x1800); móvil 390x844 a 3x. Sede Centro, dueño demo. Fecha de la demo: domingo 6 de diciembre.
Negocio de demostración usado por defecto: Licorería (las pantallas de la tabla son de Licorería salvo que el nombre diga otro).

## Flujo de venta completa (la app en uso)

| Archivo | Qué muestra | Para vender | Estado |
|---|---|---|---|
| flujo-venta-01-abrir-caja.png | Caja abierta: efectivo en gaveta, movimientos, arqueo | Caja en tiempo real, un vistazo | completa (la caja ya viene abierta; no hay pantalla de "abrir" capturable) |
| flujo-venta-02-buscar-producto.png | POS venta directa, buscador filtrando "ron" | Búsqueda rápida | completa |
| flujo-venta-03-agregar-al-carrito.png | Carrito con 4 productos, IVA y total $63.857 | Cobro con impuestos sumados | completa (el botón Cobrar queda bajo el borde de la pantalla) |
| flujo-venta-04-cobrar.png | Diálogo "Cobrar venta" con resumen | Cobro claro, factura electrónica opcional | con detalle: el resumen lista 3 de 4 productos (falta el hielo) |
| flujo-venta-05-medio-de-pago.png | Medio de pago: efectivo, datáfono, Nequi, transferencia, mixto, billete recibido | Medios de pago colombianos | completa |
| flujo-venta-06-venta-cobrada.png | "Venta registrada con éxito", cambio $6.143, tiquete POS-000001 | Tiquete e inventario al instante | completa (mejor imagen del flujo) |
| flujo-venta-07-cierre-de-caja.png | Arqueo y cierre: billetes contados, sobrante, nota, turnos anteriores | Control de caja | completa; el cierre no se pudo confirmar (ver fallas) |
| caja-con-venta-del-turno.png | Caja tras la venta: $163.857 esperado, venta en movimientos | Caja cuadra con ventas | completa |

## Inicio y POS por tipo de negocio

| Archivo | Qué muestra | Para vender | Estado |
|---|---|---|---|
| inicio-tienda / inicio-licoreria / inicio-mercado / inicio-restaurante.png | Panel Inicio: ventas del día, mesas, pedidos, existencias bajas, requiere atención | Panorama del día | completa, pero el contenido es idéntico entre negocios (solo cambian el nombre y "Salón y mesas") |
| pos-tienda / pos-licoreria / pos-mercado / pos-restaurante.png | POS en venta directa por negocio | Mostrador rápido | completa; el catálogo es el mismo de licorería en los 4 |
| movil-inicio.png | Inicio en celular | Funciona en el celular | completa |
| movil-pos-mesas.png | POS móvil, mapa de mesas | Mesas en el celular | completa |
| movil-pos-catalogo.png | POS móvil, catálogo | Cobrar desde el celular | completa |
| movil-pos-con-carrito.png | POS móvil con 3 productos y barra "Ver pedido $59.857" | Venta en el celular | completa |
| 00-selector-sede.png | Elegir sucursal con fondo animado de productos | Marca/ambiente (buena para portada o video) | completa |

## Inventario y compras

| Archivo | Qué muestra | Para vender | Estado |
|---|---|---|---|
| inventario-existencias.png | Catálogo de productos con código, existencias, costo y precio | Catálogo ordenado | completa |
| inventario-existencias-stock-bajo.png | Pestaña Existencias: valorizado, stock bajo, agotados | Control de stock | con incoherencia: "Con stock bajo 0" mientras Inicio dice 4 |
| inventario-reportes.png | Pestaña Reportes de inventario | Reportes | por revisar (no la abrí a mano) |
| inventario-vencimientos.png | Lotes y vencimientos | Control de vencimientos | pobre: casi vacía (537 caracteres de texto) |
| inventario-ajustes.png | Pérdidas y sobrantes por aprobar | Control de mermas | completa |
| inventario-kardex.png | Movimientos de inventario | Trazabilidad | completa |
| inventario-importar.png | Importar productos por CSV | Arranque rápido | pobre: formulario casi vacío |
| inventario-etiquetas.png | Etiquetas con código de barras | Etiquetas de góndola | pobre |
| conteo-celular.png | Conteo de inventario con el celular | Conteo físico | completa |
| compras.png | Compras y recepciones | Compras | completa; trae franja de Nexi |
| compras-captura-factura.png | Recibir con factura: tomar foto o subir PDF/XML/ZIP | Captura de facturas con foto | pobre: solo los dos botones, sin ejemplo de factura leída |
| compras-por-pagar.png | Cuentas por pagar | Deudas con proveedores | completa |
| compras-proveedores.png | Directorio de proveedores | Proveedores | completa |

## Pedidos, clientes y cuentas

| Archivo | Qué muestra | Para vender | Estado |
|---|---|---|---|
| pedidos-whatsapp.png | Tablero de pedidos por WhatsApp (Nuevos, Preparando, En camino, Entregados) con Nexi | Mejor pantalla de WhatsApp: pedidos tomados por el bot | completa |
| whatsapp-qr.png | QR de WhatsApp de la tienda | Cómo te escriben tus clientes | completa; franja de Nexi |
| cuentas-abiertas.png | Cuentas abiertas (Mesa 2, Don Pedro) | Mesas y cuentas | pobre: solo dos tarjetas |
| devoluciones.png | Devoluciones | Control de devoluciones | pobre: casi vacía |

## Reportes, finanzas y configuración

| Archivo | Qué muestra | Para vender | Estado |
|---|---|---|---|
| reportes-ventas.png | Resumen de ventas por día, cajero y método | Reportes | completa |
| reportes-indicadores.png | Indicadores del negocio vs. periodo anterior | Números del dueño | completa |
| reportes-por-producto.png | Rentabilidad por producto | Qué deja plata | completa |
| ordenes.png | Órdenes: historial de ventas y pedidos | Historial | completa (el texto trae la palabra "error"; revisar a ojo) |
| gastos.png | Gastos operativos | Control de gastos | completa |
| dian-facturacion.png | Facturación electrónica: proveedor, resolución POS, pasos | Facturación DIAN | con campos vacíos y en modo "Simulado"; sirve como configuración, no como resultado |
| promociones.png | Promociones | Descuentos automáticos | completa |
| cupones.png | Cupones | Cupones | pobre: vacía |
| config-cajas.png, config-usuarios.png, config-negocio.png, config-tarifas.png, auditoria.png | Configuración: cajas, usuarios y roles, negocio, tarifas, auditoría | Control y permisos | completas salvo tarifas (pobre) |
| vista-tiendas.png | Vista previa de la tienda en línea (catálogo público) | Página web propia | completa, es diseño de referencia con datos de ejemplo |

## Lo que NO se pudo capturar o se ve pobre

- **Cartera / fiado (/cartera): rota en el demo.** Muestra "No tenés permiso para ver esta pantalla" aunque se entre como Dueño en Tienda, Licorería y Mercado. En el código la ruta exige que `usesCredit` sea verdadero y el demo no lo activa; el menú de Tienda la anuncia como "Cartera (fiado)". No hay captura, y es un gancho de venta para tiendas.
- **Pantalla de abrir caja:** el demo arranca con la caja ya abierta y no hay forma de cerrarla (ver siguiente punto), así que no existe captura del "abrir turno".
- **Cierre de caja:** con la caja contada, "Confirmar cierre" falla con "Hubo movimientos nuevos mientras contabas. Volvé a contar." y reinicia el conteo. Además hay 2 cuentas abiertas de mesas que bloquean el cierre. No hay captura de cierre confirmado.
- **Mesas:** solo el mapa de mesas dentro del POS (y /cuentas). /mesas, /comanda y /cocina son diseño de referencia, no se probaron.
- **Franja o aviso de Nexi:** aparece en el tablero de pedidos de WhatsApp (se ve el bot), en Compras, en WhatsApp QR y en Facturación; no hay una franja de Nexi en Inicio ni en el POS.
- **Alertas de stock bajo:** solo la tarjeta amarilla "Existencias bajas" y la lista "Requiere atención" en Inicio. La pantalla de Existencias dice 0 con stock bajo.
- **Tipo de negocio:** el selector cambia el menú, no el contenido. Inicio y POS son casi iguales en los 4 negocios y el catálogo siempre es de licorería (incluso en Restaurante y Mercado). No sirve mostrar capturas distintas por negocio salvo el menú lateral.
- **Pantallas pobres para marketing:** vencimientos, importar, etiquetas, cuentas abiertas, devoluciones, cupones, tarifas, captura de factura (sin factura de ejemplo).
- **/modulos:** la captura se agotó por tiempo; no se incluyó.
- Capturas de escritorio incluyen el menú lateral con la leyenda "Modo demo · Datos ficticios" abajo a la izquierda y el selector "Negocio de demostración"; hay que recortarlas si se quiere una imagen limpia.

## Hallazgos de bugs visibles (para arreglar antes de grabar video)

1. Inicio: "Últimas ventas: Sin ventas todavía" junto a "Ventas de hoy $5.456.000, 185 ventas".
2. Inicio: "Existencias bajas 4" (Ron Medellín: quedan 6) contra el catálogo y el POS (Ron Medellín: 19 und) y Existencias "stock bajo 0".
3. Cartera bloqueada por permiso en demo.
4. Cierre de caja no se puede confirmar en el demo.
5. Diálogo de cobro: el resumen omite un producto (hielo, 4 unidades en total pero 3 renglones).
6. En Tienda el POS arranca en mapa de mesas con el interruptor "Mesas" encendido, no tiene sentido para una tienda.
7. Con la caja abierta el panel dice "Hay 2 cuentas abiertas" aun en negocios sin mesas.
