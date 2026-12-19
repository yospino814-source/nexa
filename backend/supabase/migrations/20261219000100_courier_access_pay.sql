alter table public.delivery_couriers
 add column courier_kind text not null default 'OWN' check(courier_kind in ('OWN','EXTERNAL')),
 add column document_type text check(document_type in ('CC','CE','PPT','PAS')),
 add column document_cipher bytea,
 add column invite_digest bytea unique,
 add column invite_branch uuid,
 add column invite_until timestamptz;
alter table public.delivery_settings add column courier_pay jsonb not null default '{}';
alter table public.delivery_jobs add column courier_earnings numeric(14,2);

-- Preserve the rate agreed at delivery. Existing unsettled jobs retain legacy calculations.
create or replace function private.capture_courier_pay() returns trigger
language plpgsql set search_path='' as $$
declare
 rules jsonb;
 rule jsonb;
 kind text;
begin
 if new.status='DELIVERED' and old.status is distinct from 'DELIVERED' then
   select s.courier_pay,c.courier_kind into rules,kind
   from public.delivery_settings s join public.delivery_couriers c on c.tenant_id=s.tenant_id
   where s.branch_id=new.branch_id and c.id=new.assigned_courier_id;
   rule:=coalesce(rules->(new.assigned_courier_id::text),rules->kind);
   if rule is not null then
     new.courier_earnings:=round((rule->>'fixed')::numeric + new.delivery_fee*(rule->>'percent')::numeric/100,2);
   end if;
 end if;
 return new;
end;
$$;
create trigger capture_courier_pay before update of status on public.delivery_jobs
 for each row execute function private.capture_courier_pay();

-- One-use link, scoped to one branch and a fixed role. Never replace an existing membership.
create or replace function public.accept_courier_link(token uuid) returns uuid
language plpgsql security definer set search_path='' as $$
declare
 uid uuid:=auth.uid();
 c public.delivery_couriers%rowtype;
 rid integer;
 email_address text;
begin
 if uid is null then return null; end if;
 select * into c from public.delivery_couriers
 where invite_digest=pg_catalog.sha256(pg_catalog.uuid_send(token)) and active and user_id is null
 and invite_until>now() and (cardinality(allowed_branch_ids)=0 or invite_branch=any(allowed_branch_ids)) for update;
 if not found then return null; end if;
 select email into email_address from auth.users where id=uid;
 if email_address is null or exists(select 1 from public.memberships m where m.tenant_id=c.tenant_id and m.user_id=uid
 and (m.branch_id is null or m.branch_id=c.invite_branch)) or exists(select 1 from public.delivery_couriers d where d.tenant_id=c.tenant_id and d.user_id=uid)
 then return null; end if;
 select tima_id into strict rid from public.tbl_tipos_maestra where tima_codigo='DOMICILIARIO'
 and padre_id=(select tima_id from public.tbl_tipos_maestra where padre_id is null and tima_codigo='ROL');
 insert into public.users(id,full_name,email) values(uid,c.display_name,email_address) on conflict(id) do nothing;
 insert into public.memberships(user_id,tenant_id,branch_id,role_id,active) values(uid,c.tenant_id,c.invite_branch,rid,true);
 update public.delivery_couriers set user_id=uid,invite_digest=null,invite_until=null,invite_branch=null where id=c.id;
 return c.invite_branch;
end;
$$;
revoke all on function public.accept_courier_link(uuid) from public,anon;
grant execute on function public.accept_courier_link(uuid) to authenticated;
