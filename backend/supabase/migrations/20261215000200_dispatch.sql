alter table public.delivery_couriers add column document_last4 text check (document_last4 ~ '^[0-9]{4}$');
alter table public.invitations add column access_code uuid not null default gen_random_uuid() unique;

create or replace function public.redeem_invitation(p_id uuid)
returns table (out_invitation_id uuid, out_tenant_id uuid, out_branch_id uuid, out_role_code text)
language plpgsql
security definer
set search_path = ''
as $$
#variable_conflict use_column
declare
  v_uid uuid := auth.uid();
  v_email text;
  v_confirmed timestamptz;
  v_inv public.invitations%rowtype;
begin
  if v_uid is null then
    raise exception 'ONBOARDING_NO_SESSION';
  end if;

  select u.email, u.email_confirmed_at into v_email, v_confirmed
    from auth.users u where u.id = v_uid;

  select * into v_inv from public.invitations i where i.access_code = p_id for update;

  -- El mismo error si no existe o es de otro correo: no se revela que existe.
  if not found or v_email is null or v_inv.created_at < now() - interval '7 days' or lower(v_inv.email) <> lower(v_email) then
    raise exception 'INVITATION_NOT_FOUND';
  end if;
  if v_inv.status <> 'PENDIENTE' then
    raise exception 'INVITATION_NOT_PENDING';
  end if;

  insert into public.users (id, full_name, email)
  values (v_uid, v_inv.full_name, v_email)
  on conflict (id) do nothing;

  insert into public.memberships (user_id, tenant_id, branch_id, role_id, active)
  values (v_uid, v_inv.tenant_id, v_inv.branch_id, v_inv.role_id, true)
  on conflict (user_id, tenant_id, branch_id)
  do update set role_id = excluded.role_id, active = true;

  update public.invitations set status = 'ACEPTADA', accepted_at = now() where id = v_inv.id;

  return query
    select v_inv.id, v_inv.tenant_id, v_inv.branch_id, r.tima_codigo::text
      from public.tbl_tipos_maestra r where r.tima_id = v_inv.role_id;
end;
$$;
revoke all on function public.redeem_invitation(uuid) from public, anon;
grant execute on function public.redeem_invitation(uuid) to authenticated;

