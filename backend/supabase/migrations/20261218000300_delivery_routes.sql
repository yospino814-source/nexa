ALTER TABLE public.delivery_settings
 ADD COLUMN maps_origin text NOT NULL DEFAULT '',
 ADD COLUMN maps_daily_limit integer NOT NULL DEFAULT 0 CHECK (maps_daily_limit BETWEEN 0 AND 1000),
 ADD COLUMN maps_day date,
 ADD COLUMN maps_calls integer NOT NULL DEFAULT 0;
