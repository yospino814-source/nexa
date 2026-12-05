// Preparación de archivos de la factura en el navegador: las fotos se reducen
// (lado largo de 1.800 px, JPEG 80 %) antes de subirlas, como pide el diseño.

export const MAX_FILES = 6;
export const MAX_FILE_BYTES = 8 * 1024 * 1024;
export const MAX_TOTAL_BYTES = 20 * 1024 * 1024;
const LONG_SIDE = 1800;
const JPEG_QUALITY = 0.8;

export type PreparedFile = {
  /** Clave local para la lista de miniaturas. */
  key: string;
  name: string;
  mime: string;
  data_base64: string;
  bytes: number;
  /** URL local para la miniatura (solo imágenes). */
  previewUrl: string | null;
};

/** Tipo MIME que espera el backend; el navegador a veces lo deja vacío o raro. */
export function normalizeMime(file: File): string | null {
  const name = file.name.toLowerCase();
  if (file.type.startsWith("image/")) return file.type;
  if (name.endsWith(".pdf") || file.type === "application/pdf") return "application/pdf";
  if (name.endsWith(".xml") || file.type.includes("xml")) return "application/xml";
  if (name.endsWith(".zip") || file.type.includes("zip")) return "application/zip";
  if (/\.(jpe?g|png|webp|heic)$/.test(name)) return "image/jpeg";
  return null;
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const result = String(reader.result);
      resolve(result.slice(result.indexOf(",") + 1));
    };
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

/** Reduce una foto respetando la orientación EXIF. Si el navegador no puede, sube el original. */
async function shrinkImage(file: File): Promise<Blob> {
  try {
    const bitmap = await createImageBitmap(file, { imageOrientation: "from-image" });
    const scale = Math.min(1, LONG_SIDE / Math.max(bitmap.width, bitmap.height));
    const width = Math.round(bitmap.width * scale);
    const height = Math.round(bitmap.height * scale);
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("sin canvas");
    ctx.fillStyle = "#fff";
    ctx.fillRect(0, 0, width, height);
    ctx.drawImage(bitmap, 0, 0, width, height);
    bitmap.close();
    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/jpeg", JPEG_QUALITY));
    if (!blob) throw new Error("sin blob");
    return blob;
  } catch {
    return file;
  }
}

export async function prepareFile(file: File): Promise<PreparedFile | { error: string }> {
  const mime = normalizeMime(file);
  if (!mime) return { error: `«${file.name}» no es foto, PDF, XML ni ZIP.` };
  const isImage = mime.startsWith("image/");
  const blob = isImage ? await shrinkImage(file) : file;
  const finalMime = isImage ? blob.type || "image/jpeg" : mime;
  if (blob.size > MAX_FILE_BYTES) return { error: `«${file.name}» pesa más de 8 MB.` };
  return {
    key: crypto.randomUUID(),
    name: isImage ? file.name.replace(/\.[^.]+$/, "") + ".jpg" : file.name,
    mime: finalMime,
    data_base64: await blobToBase64(blob),
    bytes: blob.size,
    previewUrl: isImage ? URL.createObjectURL(blob) : null,
  };
}
