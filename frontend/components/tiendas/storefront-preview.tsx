"use client";

import { useMemo, useRef, useState } from "react";
import { Check, Clock3, MapPin, Minus, Plus, Search, ShieldCheck, ShoppingBag, ShoppingCart, Trash2, Truck, X } from "lucide-react";

import { formatCOP } from "@/lib/format";

import styles from "./storefront-preview.module.css";

type StoreId = "mercado" | "licorera" | "restaurante" | "cafe";
type Product = { id: string; name: string; detail: string; category: string; price: number; icon: string; tint: string };
type Store = {
  id: StoreId;
  label: string;
  name: string;
  kind: string;
  subtitle: string;
  headline: string;
  description: string;
  action: string;
  hero: string;
  categories: string[];
  products: Product[];
};

const STORES: Store[] = [
  {
    id: "mercado", label: "Mercado", name: "Mercado del Barrio", kind: "TU MERCADO EN LÍNEA",
    subtitle: "De todo para tu casa, cerca de vos", headline: "Tu mercado de confianza, ahora también en línea",
    description: "Productos frescos y lo que necesitas cada día, sin salir de casa.", action: "Explorar productos", hero: "/storefront-preview/mercado.png",
    categories: ["Todo", "Abarrotes", "Frutas y verduras", "Bebidas", "Lácteos"],
    products: [
      { id: "huevos", name: "Huevos AA x30", detail: "Cubeta", category: "Abarrotes", price: 13990, icon: "🥚", tint: "#fff4de" },
      { id: "arroz", name: "Arroz Diana", detail: "Bolsa de 5 kg", category: "Abarrotes", price: 18900, icon: "🍚", tint: "#f6f2e8" },
      { id: "aceite", name: "Aceite familiar", detail: "Botella de 900 ml", category: "Abarrotes", price: 8900, icon: "🫒", tint: "#f7f5d9" },
      { id: "leche", name: "Leche entera", detail: "Bolsa de 1 L", category: "Lácteos", price: 4800, icon: "🥛", tint: "#e8f4ff" },
      { id: "banano", name: "Banano fresco", detail: "Por kg", category: "Frutas y verduras", price: 4200, icon: "🍌", tint: "#fff4d5" },
      { id: "jugo", name: "Jugo de naranja", detail: "Botella de 1 L", category: "Bebidas", price: 7200, icon: "🧃", tint: "#fff0dd" },
    ],
  },
  {
    id: "licorera", label: "Licorera", name: "Distrito Licorera", kind: "LICORES A DOMICILIO",
    subtitle: "Tu licorera, más cerca", headline: "Los mejores licores a domicilio",
    description: "Tus favoritos para compartir, con entrega en tu zona.", action: "Ver licores", hero: "/storefront-preview/licorera.png",
    categories: ["Todo", "Whisky", "Ron", "Aguardiente", "Cerveza", "Vino"],
    products: [
      { id: "aguardiente", name: "Aguardiente Antioqueño", detail: "Botella de 750 ml", category: "Aguardiente", price: 76000, icon: "🍾", tint: "#e9f4e9" },
      { id: "whisky", name: "Whisky Old Parr 12 años", detail: "Botella de 750 ml", category: "Whisky", price: 189900, icon: "🥃", tint: "#f5e7d0" },
      { id: "ron", name: "Ron Medellín 8 años", detail: "Botella de 750 ml", category: "Ron", price: 109000, icon: "🍾", tint: "#ecddce" },
      { id: "cerveza", name: "Combo cervecero", detail: "6 latas", category: "Cerveza", price: 70000, icon: "🍺", tint: "#fff0c9" },
      { id: "vino", name: "Vino tinto", detail: "Botella de 750 ml", category: "Vino", price: 58000, icon: "🍷", tint: "#f3dfe5" },
    ],
  },
  {
    id: "restaurante", label: "Restaurante", name: "Casa Brasa", kind: "RESTAURANTE",
    subtitle: "Hecho al fuego, servido con gusto", headline: "Parrilla, sabor y buena mesa",
    description: "Carnes, hamburguesas y platos típicos para disfrutar donde estés.", action: "Ver el menú", hero: "/storefront-preview/restaurante.png",
    categories: ["Todo", "Platos fuertes", "Hamburguesas", "Comidas rápidas", "Bebidas"],
    products: [
      { id: "parrillada", name: "Parrillada Casa Brasa", detail: "Para compartir", category: "Platos fuertes", price: 54900, icon: "🥩", tint: "#f8e9de" },
      { id: "hamburguesa", name: "Hamburguesa clásica", detail: "Con papas", category: "Hamburguesas", price: 24900, icon: "🍔", tint: "#fff0d6" },
      { id: "picada", name: "Picada tradicional", detail: "Para dos personas", category: "Platos fuertes", price: 68900, icon: "🍖", tint: "#f4e5d7" },
      { id: "costilla", name: "Costillas BBQ", detail: "Con acompañamiento", category: "Platos fuertes", price: 36900, icon: "🍗", tint: "#fae6da" },
      { id: "limonada", name: "Limonada natural", detail: "Vaso de 400 ml", category: "Bebidas", price: 7900, icon: "🍋", tint: "#eef5d8" },
    ],
  },
  {
    id: "cafe", label: "Café y panadería", name: "Miga & Café", kind: "PANADERÍA · CAFETERÍA",
    subtitle: "Un buen momento, recién hecho", headline: "Pan recién horneado y el mejor café",
    description: "Tradición y sabor en cada bocado.", action: "Pedir ahora", hero: "/storefront-preview/cafe.png",
    categories: ["Todo", "Panes", "Pasteles", "Tortas", "Cafés", "Bebidas"],
    products: [
      { id: "croissant", name: "Croissant de mantequilla", detail: "Recién horneado", category: "Panes", price: 5500, icon: "🥐", tint: "#fff0d9" },
      { id: "torta", name: "Torta de chocolate", detail: "Porción", category: "Tortas", price: 9900, icon: "🍰", tint: "#f4e2dc" },
      { id: "pan", name: "Pan campesino", detail: "Unidad", category: "Panes", price: 4900, icon: "🍞", tint: "#f9ebd9" },
      { id: "latte", name: "Café latte", detail: "12 oz", category: "Cafés", price: 7500, icon: "☕", tint: "#f1e6dc" },
      { id: "jugo", name: "Jugo natural", detail: "Vaso de 400 ml", category: "Bebidas", price: 6800, icon: "🧃", tint: "#f9e9d2" },
    ],
  },
];

export function StorefrontPreview() {
  const [storeId, setStoreId] = useState<StoreId>("mercado");
  const [category, setCategory] = useState("Todo");
  const [query, setQuery] = useState("");
  const [cart, setCart] = useState<Record<string, number>>({});
  const [cartOpen, setCartOpen] = useState(false);
  const [ageConfirmed, setAgeConfirmed] = useState(false);
  const [notice, setNotice] = useState(false);
  const cartButtonRef = useRef<HTMLButtonElement>(null);
  const mobileCartRef = useRef<HTMLButtonElement>(null);
  const cartPanelRef = useRef<HTMLElement>(null);

  const store = STORES.find((item) => item.id === storeId) ?? STORES[0];
  const products = useMemo(() => store.products.filter((product) =>
    (category === "Todo" || product.category === category) && product.name.toLocaleLowerCase("es-CO").includes(query.trim().toLocaleLowerCase("es-CO")),
  ), [category, query, store]);
  const cartItems = store.products.filter((product) => (cart[product.id] ?? 0) > 0);
  const count = cartItems.reduce((sum, product) => sum + cart[product.id], 0);
  const total = cartItems.reduce((sum, product) => sum + product.price * cart[product.id], 0);

  function chooseStore(id: StoreId) {
    setStoreId(id);
    setCategory("Todo");
    setQuery("");
    setCart({});
    setCartOpen(false);
    setNotice(false);
  }

  function changeQuantity(id: string, delta: number) {
    setNotice(false);
    setCart((current) => ({ ...current, [id]: Math.max(0, (current[id] ?? 0) + delta) }));
  }

  function removeProduct(id: string) {
    setNotice(false);
    setCart((current) => {
      const next = { ...current };
      delete next[id];
      return next;
    });
  }

  function animateToCart(icon: string, source: HTMLElement) {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const target = cartOpen
      ? cartPanelRef.current
      : window.matchMedia("(max-width: 750px)").matches
        ? mobileCartRef.current
        : cartButtonRef.current;
    if (!target) return;

    const from = source.getBoundingClientRect();
    const to = target.getBoundingClientRect();
    const x = from.left + from.width / 2;
    const y = from.top + from.height / 2;
    const dx = to.left + to.width / 2 - x;
    const dy = to.top + Math.min(to.height / 2, 28) - y;
    const flying = document.createElement("span");
    flying.textContent = icon;
    flying.setAttribute("aria-hidden", "true");
    flying.className = styles.flyingProduct;
    flying.style.left = `${x}px`;
    flying.style.top = `${y}px`;
    document.body.appendChild(flying);
    const motion = flying.animate([
      { transform: "translate(-50%, -50%) scale(1)", opacity: 1 },
      { transform: `translate(calc(-50% + ${dx * .45}px), calc(-50% + ${dy * .45 - 65}px)) scale(.9)`, opacity: 1, offset: .5 },
      { transform: `translate(calc(-50% + ${dx}px), calc(-50% + ${dy}px)) scale(.25)`, opacity: .15 },
    ], { duration: 620, easing: "cubic-bezier(.22,.8,.3,1)" });
    void motion.finished.finally(() => flying.remove()).catch(() => flying.remove());
  }

  function addProduct(product: Product, source: HTMLElement) {
    changeQuantity(product.id, 1);
    animateToCart(product.icon, source);
  }

  return (
    <div className={styles.preview}>
      <div className={styles.previewBar}>
        <div><strong>Vista previa de tiendas</strong><span>Diseño de referencia · datos de ejemplo</span></div>
        <div className={styles.storePicker} aria-label="Elegir tipo de tienda">
          {STORES.map((item) => <button key={item.id} type="button" aria-pressed={item.id === storeId} onClick={() => chooseStore(item.id)}>{item.label}</button>)}
        </div>
      </div>

      <div className={`${styles.site} ${styles[storeId]}`}>
        <header className={styles.header}>
          <div className={styles.identity}><span className={styles.identityIcon}>{storeId === "mercado" ? "🛒" : storeId === "licorera" ? "♜" : storeId === "restaurante" ? "♨" : "✦"}</span><span><strong>{store.name}</strong><small>{store.kind}</small></span></div>
          <nav className={styles.headerNav} aria-label="Navegación de la tienda"><a href="#inicio" className={styles.activeLink}>Inicio</a><a href="#productos">Productos</a><a href="#entregas">Domicilios</a></nav>
          <button ref={cartButtonRef} type="button" className={styles.cartToggle} onClick={() => setCartOpen((open) => !open)} aria-expanded={cartOpen} aria-controls="storefront-cart" aria-label={`Ver pedido: ${count} productos`}><ShoppingCart size={19} /><span>{count}</span></button>
        </header>

        <div className={`${styles.content} ${cartOpen ? styles.contentCartOpen : ""}`} id="inicio">
          <main className={styles.main}>
            <section className={styles.hero} style={{ backgroundImage: `url(${store.hero})` }}>
              <div className={styles.heroCopy}><span>{store.subtitle}</span><h1>{store.headline}</h1><p>{store.description}</p><a href="#productos" className={styles.heroAction}>{store.action}</a></div>
            </section>
            <div className={styles.assurances} id="entregas"><span><Truck size={17} /> Domicilio en tu zona</span><span><ShieldCheck size={17} /> Compra de forma segura</span><span><Clock3 size={17} /> Atención cercana</span></div>
            <section className={styles.catalog} id="productos">
              <div className={styles.searchRow}><label className={styles.search}><Search size={18} /><span className="sr-only">Buscar productos</span><input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Busca productos..." /></label>{query && <button type="button" onClick={() => setQuery("")}>Limpiar</button>}</div>
              <div className={styles.categories} aria-label="Categorías">{store.categories.map((item) => <button type="button" key={item} aria-pressed={category === item} onClick={() => setCategory(item)}>{item}</button>)}</div>
              <div className={styles.sectionTitle}><div><small>Elegidos para vos</small><h2>{query ? "Resultados de búsqueda" : "Lo más pedido"}</h2></div><span>{products.length} productos</span></div>
              {products.length === 0 ? <div className={styles.empty}>No encontramos productos con esa búsqueda. Prueba otra palabra o categoría.</div> : <div className={styles.products}>{products.map((product) => <article key={product.id} className={styles.product}><button type="button" className={`${styles.productArt} ${(cart[product.id] ?? 0) > 0 ? styles.productArtAdded : ""}`} style={{ background: product.tint }} onClick={(event) => addProduct(product, event.currentTarget)} aria-label={`Agregar ${product.name} al pedido`}><span key={cart[product.id] ?? 0} aria-hidden="true">{product.icon}</span></button><div className={styles.productBody}><h3>{product.name}</h3><p>{product.detail}</p><div><strong>{formatCOP(product.price)}</strong><button type="button" onClick={(event) => addProduct(product, event.currentTarget)} aria-label={`Agregar ${product.name}`}><Plus size={17} /></button></div></div></article>)}</div>}
            </section>
          </main>
          <aside ref={cartPanelRef} id="storefront-cart" className={`${styles.cart} ${cartOpen ? styles.cartOpen : ""}`} aria-label="Mi pedido">
            <div className={styles.cartHeading}>
              <strong>Mi pedido ({count})</strong>
              <button type="button" className={styles.closeCart} onClick={() => setCartOpen(false)} aria-label="Cerrar pedido"><X size={19} /></button>
            </div>
            {cartItems.length === 0 ? (
              <div className={styles.cartEmpty}><ShoppingBag size={28} /><p>Tu pedido está vacío</p><span>Agrega productos para verlos aquí.</span></div>
            ) : (
              <div className={styles.cartItems}>{cartItems.map((product) => (
                <div className={styles.cartItem} key={product.id}>
                  <span className={styles.cartEmoji}>{product.icon}</span>
                  <div><strong>{product.name}</strong><small>{formatCOP(product.price)}</small></div>
                  <div className={styles.quantity}>
                    <button type="button" onClick={() => changeQuantity(product.id, -1)} aria-label={`Quitar uno de ${product.name}`}><Minus size={13} /></button>
                    <span>{cart[product.id]}</span>
                    <button type="button" onClick={() => changeQuantity(product.id, 1)} aria-label={`Agregar uno de ${product.name}`}><Plus size={13} /></button>
                  </div>
                  <button type="button" className={styles.removeItem} onClick={() => removeProduct(product.id)} aria-label={`Eliminar ${product.name} del pedido`} title="Eliminar producto"><Trash2 size={15} /></button>
                </div>
              ))}</div>
            )}
            <div className={styles.cartFooter}>
              <div><span>Subtotal</span><strong>{formatCOP(total)}</strong></div>
              <div><span>Domicilio</span><span>Por definir</span></div>
              <div className={styles.total}><strong>Total de productos</strong><strong>{formatCOP(total)}</strong></div>
              <button type="button" disabled={count === 0} onClick={() => setNotice(true)}>Ver pedido de ejemplo</button>
              {notice && <p role="status" className={styles.notice}><Check size={15} /> Esta vista es de prueba. Todavía no recibe pedidos reales.</p>}
            </div>
          </aside>
        </div>
        <footer className={styles.footer}><MapPin size={14} /> Tu tienda de confianza <span>Tecnología de NEXA POS</span></footer>
      </div>
      {storeId === "licorera" && !ageConfirmed && <div className={styles.ageOverlay}><div className={styles.ageDialog} role="dialog" aria-modal="true" aria-labelledby="age-title"><strong id="age-title">¿Sos mayor de edad?</strong><p>Para ver esta licorera, confirma que tienes 18 años o más.</p><button type="button" onClick={() => setAgeConfirmed(true)}>Sí, soy mayor de edad</button><button type="button" onClick={() => chooseStore("mercado")}>No, salir</button></div></div>}
      <button ref={mobileCartRef} type="button" className={styles.mobileCart} onClick={() => setCartOpen(true)} aria-expanded={cartOpen} aria-controls="storefront-cart"><ShoppingCart size={18} /> Ver pedido ({count})</button>
    </div>
  );
}
