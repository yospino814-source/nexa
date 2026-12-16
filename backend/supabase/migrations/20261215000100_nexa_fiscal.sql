-- Ejecutar con el worker anterior detenido. Conservar documentos y consecutivos.
alter table public.fiscal_settings drop constraint if exists fiscal_settings_provider_check;
alter table public.fiscal_settings alter column provider set default 'NEXA';
update public.fiscal_settings set provider='NEXA', enabled=false, provider_client_id=null;
alter table public.fiscal_settings add constraint fiscal_settings_provider_check
  check ((provider='NEXA' and not enabled) or provider='SIMULADO');
