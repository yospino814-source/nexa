-- Diagnóstico de solo lectura. Cada reserva se representa por su último mensaje.
-- La ausencia de confirmación no demuestra que el destinatario no recibió nada.
SELECT cabecera.seq,
       CASE
         WHEN cabecera.lote IS NULL THEN 'pendiente'
         WHEN cabecera.respuesta IS NULL THEN 'reservado_sin_respuesta'
         ELSE 'conciliar_entrega'
       END AS estado,
       count(*) AS mensajes
FROM nexa_wa_piloto AS cabecera
JOIN nexa_wa_piloto AS miembro
  ON miembro.sid = cabecera.sid
 AND (miembro.seq = cabecera.seq OR miembro.lote = cabecera.mid)
WHERE NOT cabecera.enviada
  AND (cabecera.lote IS NULL OR cabecera.lote = cabecera.mid)
GROUP BY cabecera.seq
ORDER BY cabecera.seq;
