-- NEXI Assistant 1.0:
-- Motor de conversaciones persistentes, memoria resumida, identidades de canal
-- (WhatsApp administrativo separado de clientes) y auditoría de ejecución de herramientas.
--
-- Aislamiento estricto:
-- 1. Multiempresa (`tenant_id = public.current_tenant_id()`).
-- 2. Por usuario (`user_id = private.current_user_id()`): ningún usuario lee
--    conversaciones ni memorias de otro usuario.
-- 3. Por sucursal (`branch_id is null or public.in_scope(tenant_id, branch_id)`).

-- ------------------------------------------------------------------ 1. Permisos NEXI

insert into public.permissions (code, module, description) values
  ('nexi:use',     'assistant', 'Consultar a NEXI Assistant con datos reales del negocio'),
  ('nexi:history', 'assistant', 'Guardar y consultar historial de conversaciones con NEXI'),
  ('nexi:admin',   'assistant', 'Vincular canales administrativos y consultar métricas de uso de NEXI')
on conflict (code) do update
  set description = excluded.description,
      module      = excluded.module;

with rol as (
  select tima_id, tima_codigo
    from public.tbl_tipos_maestra
   where padre_id = (
     select tima_id from public.tbl_tipos_maestra
      where padre_id is null and tima_codigo = 'ROL'
   )
)
insert into public.role_permissions (role_id, permission_code)
select rol.tima_id, v.code
  from rol
  join (values
    ('ADMIN_CAJA', 'nexi:use'),
    ('ADMIN_CAJA', 'nexi:history'),
    ('ADMIN_CAJA', 'nexi:admin'),
    ('SUPERVISOR', 'nexi:use'),
    ('SUPERVISOR', 'nexi:history')
  ) v(rol, code) on v.rol = rol.tima_codigo
on conflict do nothing;

-- ------------------------------------------------------------------ 2. Conversaciones

create table public.nexi_conversations (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  branch_id uuid,
  user_id uuid not null references public.users(id) on delete cascade,
  channel text not null default 'POS'
    check (channel in ('POS', 'WEB', 'WHATSAPP')),
  title text not null default 'Nueva consulta'
    check (length(trim(title)) between 1 and 140),
  status text not null default 'ACTIVE'
    check (status in ('ACTIVE', 'ARCHIVED')),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  last_message_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete set null (branch_id)
);
create index nexi_conversations_user_list_idx
  on public.nexi_conversations (tenant_id, user_id, status, last_message_at desc);

-- ------------------------------------------------------------------ 3. Mensajes

create table public.nexi_messages (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  conversation_id uuid not null,
  role text not null check (role in ('user', 'assistant', 'system')),
  content text not null check (length(content) between 1 and 16000),
  provider text,
  model text,
  token_usage jsonb not null default '{}'::jsonb,
  prompt_tokens integer not null default 0 check (prompt_tokens >= 0),
  completion_tokens integer not null default 0 check (completion_tokens >= 0),
  latency_ms integer check (latency_ms is null or latency_ms >= 0),
  idempotency_key text,
  external_message_id text,
  created_at timestamptz not null default now(),
  unique (tenant_id, id),
  foreign key (tenant_id, conversation_id)
    references public.nexi_conversations (tenant_id, id) on delete cascade
);
create index nexi_messages_conv_created_idx
  on public.nexi_messages (conversation_id, created_at asc);
create unique index nexi_messages_idem_uq
  on public.nexi_messages (conversation_id, idempotency_key)
  where idempotency_key is not null;
create unique index nexi_messages_ext_uq
  on public.nexi_messages (tenant_id, external_message_id)
  where external_message_id is not null;

-- ------------------------------------------------------------------ 4. Memoria resumida

create table public.nexi_memory_summaries (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  user_id uuid not null references public.users(id) on delete cascade,
  branch_id uuid,
  conversation_id uuid,
  summary text not null check (length(trim(summary)) between 1 and 4000),
  source_message_id uuid,
  updated_at timestamptz not null default now(),
  unique (tenant_id, user_id, conversation_id),
  foreign key (tenant_id, branch_id) references public.branches (tenant_id, id) on delete set null (branch_id),
  foreign key (tenant_id, conversation_id) references public.nexi_conversations (tenant_id, id) on delete cascade,
  foreign key (tenant_id, source_message_id) references public.nexi_messages (tenant_id, id) on delete set null (source_message_id)
);
create index nexi_memory_summaries_user_idx
  on public.nexi_memory_summaries (tenant_id, user_id, updated_at desc);

-- ------------------------------------------------------------------ 5. Identidades de canal (WhatsApp admin)

create table public.nexi_channel_identities (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  user_id uuid not null references public.users(id) on delete cascade,
  channel text not null check (channel in ('WHATSAPP')),
  external_identity text not null check (external_identity ~ '^[0-9]{8,15}$'),
  verified_at timestamptz,
  revoked_at timestamptz,
  created_at timestamptz not null default now()
);
create unique index nexi_channel_identities_active_uq
  on public.nexi_channel_identities (tenant_id, channel, external_identity)
  where revoked_at is null;
create index nexi_channel_identities_user_idx
  on public.nexi_channel_identities (tenant_id, user_id);

-- ------------------------------------------------------------------ 6. Ejecuciones de herramientas y observabilidad

create table public.nexi_tool_runs (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references public.tenants(id) on delete cascade,
  conversation_id uuid,
  user_id uuid not null references public.users(id) on delete cascade,
  tool_name text not null,
  specialist text not null default 'core',
  status text not null check (status in ('OK', 'FORBIDDEN', 'VALIDATION_ERROR', 'ERROR')),
  duration_ms integer not null default 0 check (duration_ms >= 0),
  error_code text,
  created_at timestamptz not null default now(),
  foreign key (tenant_id, conversation_id)
    references public.nexi_conversations (tenant_id, id) on delete set null (conversation_id)
);
create index nexi_tool_runs_tenant_created_idx
  on public.nexi_tool_runs (tenant_id, created_at desc);
create index nexi_tool_runs_conv_idx
  on public.nexi_tool_runs (conversation_id, created_at asc);

-- ------------------------------------------------------------------ 7. RLS estricto por tenant + usuario + sede

alter table public.nexi_conversations enable row level security;
alter table public.nexi_messages enable row level security;
alter table public.nexi_memory_summaries enable row level security;
alter table public.nexi_channel_identities enable row level security;
alter table public.nexi_tool_runs enable row level security;

create policy nexi_conversations_isolation on public.nexi_conversations
  for all to authenticated
  using (
    tenant_id = public.current_tenant_id()
    and user_id = private.current_user_id()
    and (branch_id is null or public.in_scope(tenant_id, branch_id))
  )
  with check (
    tenant_id = public.current_tenant_id()
    and user_id = private.current_user_id()
    and (branch_id is null or public.in_scope(tenant_id, branch_id))
  );

create policy nexi_messages_isolation on public.nexi_messages
  for all to authenticated
  using (
    tenant_id = public.current_tenant_id()
    and exists (
      select 1 from public.nexi_conversations c
       where c.id = nexi_messages.conversation_id
         and c.tenant_id = nexi_messages.tenant_id
         and c.user_id = private.current_user_id()
    )
  )
  with check (
    tenant_id = public.current_tenant_id()
    and exists (
      select 1 from public.nexi_conversations c
       where c.id = nexi_messages.conversation_id
         and c.tenant_id = nexi_messages.tenant_id
         and c.user_id = private.current_user_id()
    )
  );

create policy nexi_memory_summaries_isolation on public.nexi_memory_summaries
  for all to authenticated
  using (
    tenant_id = public.current_tenant_id()
    and user_id = private.current_user_id()
  )
  with check (
    tenant_id = public.current_tenant_id()
    and user_id = private.current_user_id()
  );

create policy nexi_channel_identities_isolation on public.nexi_channel_identities
  for all to authenticated
  using (
    tenant_id = public.current_tenant_id()
    and user_id = private.current_user_id()
  )
  with check (
    tenant_id = public.current_tenant_id()
    and user_id = private.current_user_id()
  );

create policy nexi_tool_runs_isolation on public.nexi_tool_runs
  for all to authenticated
  using (
    tenant_id = public.current_tenant_id()
    and user_id = private.current_user_id()
  )
  with check (
    tenant_id = public.current_tenant_id()
    and user_id = private.current_user_id()
  );

grant select, insert, update, delete on
  public.nexi_conversations,
  public.nexi_messages,
  public.nexi_memory_summaries,
  public.nexi_channel_identities,
  public.nexi_tool_runs
to authenticated;

-- ------------------------------------------------------------------ 8. Resolución segura de WhatsApp administrativo

-- Resuelve si un número entrante de WhatsApp pertenece a un usuario administrativo
-- verificado y activo de ese tenant. No expone datos de otros negocios.
create or replace function private.nexi_whatsapp_admin_user(p_tenant_id uuid, p_phone text)
returns uuid
language sql
stable
security definer
set search_path = ''
as $$
  select ci.user_id
    from public.nexi_channel_identities ci
   where ci.tenant_id = p_tenant_id
     and ci.channel = 'WHATSAPP'
     and ci.external_identity = p_phone
     and ci.verified_at is not null
     and ci.revoked_at is null
   limit 1
$$;

revoke all on function private.nexi_whatsapp_admin_user(uuid, text) from public, anon;
grant execute on function private.nexi_whatsapp_admin_user(uuid, text) to authenticated;
