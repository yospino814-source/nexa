"use client";

import type { ReactNode } from "react";

/**
 * Renderizador seguro de respuestas de NEXI (sin HTML crudo):
 * convierte únicamente `**negrita**` y listas con `- ` o `• ` en nodos React
 * (`<strong>`, `<ul>`, `<li>`, `<div>`), bloqueando cualquier etiqueta HTML.
 */
function renderInlineBold(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  let cursor = 0;
  let key = 0;

  while (cursor < text.length) {
    const start = text.indexOf("**", cursor);
    if (start === -1) {
      out.push(text.slice(cursor));
      break;
    }
    const end = text.indexOf("**", start + 2);
    if (end === -1) {
      // Marca sin cerrar: se quitan los asteriscos sin comerse el texto.
      if (start > cursor) out.push(text.slice(cursor, start));
      out.push(text.slice(start + 2));
      break;
    }
    if (start > cursor) out.push(text.slice(cursor, start));
    const boldText = text.slice(start + 2, end);
    if (boldText.length > 0) {
      out.push(
        <strong key={key++} className="font-semibold">
          {boldText}
        </strong>,
      );
    }
    cursor = end + 2;
  }

  return out;
}

export function NexiMessageContent({ content }: { content: string }) {
  const lines = content
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);

  if (lines.length === 0) return null;

  const blocks: ReactNode[] = [];
  let listItems: string[] = [];
  let key = 0;

  const flushList = () => {
    if (listItems.length === 0) return;
    blocks.push(
      <ul key={key++} className="my-1 list-disc space-y-1 pl-4">
        {listItems.map((item, idx) => (
          <li key={idx}>{renderInlineBold(item)}</li>
        ))}
      </ul>,
    );
    listItems = [];
  };

  for (const line of lines) {
    if (/^([•\-*])\s+/.test(line)) {
      listItems.push(line.replace(/^([•\-*])\s+/, ""));
    } else {
      flushList();
      blocks.push(
        <div key={key++} className="leading-relaxed">
          {renderInlineBold(line)}
        </div>,
      );
    }
  }
  flushList();

  return <div className="space-y-1.5">{blocks}</div>;
}
