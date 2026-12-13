-- Ejecutar solo en la base aislada de memoria del piloto.
CREATE TABLE IF NOT EXISTS nexa_wa_piloto (
    seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    sid uuid NOT NULL,
    mid text NOT NULL,
    entrada text NOT NULL,
    creado timestamptz NOT NULL DEFAULT now(),
    lote text,
    pregunta text,
    respuesta text,
    escalar boolean,
    fuentes jsonb,
    estado_http integer,
    enviada boolean NOT NULL DEFAULT false,
    UNIQUE (sid, mid)
);
CREATE INDEX IF NOT EXISTS nexa_wa_piloto_sesion ON nexa_wa_piloto(sid, seq DESC);
