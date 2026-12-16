const dishes: [RegExp, string][] = [
  [/^(hamburguesas?|burgers?)\b/, "hamburguesa"],
  [/^pizzas?\b/, "pizza"],
  [/^limonadas?\b/, "limonada"],
  [/^(papas (a la francesa|fritas)|porcion de papas fritas)\b/, "papas"],
  [/^(perros? calientes?|hot ?dogs?)\b/, "perro"],
  [/^(pollo asado|pollo al horno|cuarto de pollo)\b/, "pollo"],
  [/^brownies?\b/, "brownie"],
  [/^(cafes?( americano| negro)?|tinto|espresso)$/, "cafe"],
  [/^(agua( mineral| natural| sin gas| con gas)?|vaso de agua)$/, "agua"],
];

export function menuPhoto(name: string, category: string | null) {
  for (const value of [name, category]) {
    if (!value) continue;
    const key = value.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase()
      .replace(/\s*\(prueba\)\s*$/, "").trim();
    const match = dishes.find(([pattern]) => pattern.test(key));
    if (match) return "/menu/" + match[1] + ".webp";
  }
  return null;
}
