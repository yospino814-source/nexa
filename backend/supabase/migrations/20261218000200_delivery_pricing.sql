ALTER TABLE public.delivery_settings
 ADD COLUMN fee_mode text NOT NULL DEFAULT 'ZONE' CHECK (fee_mode IN ('ZONE','FIXED','DISTANCE','MANUAL')),
 ADD COLUMN fee_per_km numeric(12,2) NOT NULL DEFAULT 0 CHECK (fee_per_km >= 0),
 ADD CONSTRAINT delivery_distance_rate CHECK (fee_mode <> 'DISTANCE' OR fee_per_km > 0);
ALTER TABLE public.delivery_jobs ADD COLUMN distance_km numeric(8,2);
