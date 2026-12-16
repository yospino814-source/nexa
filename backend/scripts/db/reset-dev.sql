\set ON_ERROR_STOP on
\if :{?confirmar}
\else
  \set confirmar ''
\endif
BEGIN;
SET LOCAL search_path = pg_catalog;
SET LOCAL lock_timeout = '3s';
SET LOCAL statement_timeout = '30s';

DO $guard$
BEGIN
  IF current_database() NOT IN ('nexa_dev','nexi_dev')
     OR inet_server_addr() IS DISTINCT FROM '127.0.0.1'::inet
     OR inet_client_addr() IS DISTINCT FROM '127.0.0.1'::inet
     OR NOT EXISTS (
       SELECT FROM pg_database
       WHERE datname = current_database()
         AND shobj_description(oid, 'pg_database') = 'NEXA_DESARROLLO_DESECHABLE'
     ) THEN
    RAISE EXCEPTION 'Solo se admite una base local de desarrollo marcada como desechable';
  END IF;
END
$guard$;

SELECT current_database() AS destino,
       current_database() = 'nexa_dev' AS es_pos,
       :'confirmar' = 'BORRAR_' || current_database() AS aplicar
\gset
\echo Destino verificado :destino
\if :es_pos
  SELECT (SELECT count(*) FROM public.tenants) AS negocios,
         (SELECT count(*) FROM auth.users) AS usuarios,
         (SELECT count(*) FROM public.audit_log) AS eventos,
         (SELECT count(*) FROM public.nexi_messages) AS mensajes;
\else
  SELECT (SELECT count(*) FROM public.nexi_conversations) AS conversaciones,
         (SELECT count(*) FROM public.nexi_messages) AS mensajes;
\endif
\if :aplicar
  DO $exclusive$
  BEGIN
    IF EXISTS (SELECT FROM pg_stat_activity WHERE datname=current_database()
               AND pid<>pg_backend_pid() AND backend_type='client backend') THEN
      RAISE EXCEPTION 'Cierre las demás conexiones antes de reiniciar';
    END IF;
  END
  $exclusive$;
  \if :es_pos
    -- Lista explícita. Mantiene los catálogos globales y el historial de migraciones.
    TRUNCATE TABLE
      ONLY private.auth_tokens,
      ONLY private.refresh_tokens,
      ONLY private.user_credentials,
      ONLY public.audit_log,
      ONLY public.branch_products,
      ONLY public.branch_settings,
      ONLY public.branches,
      ONLY public.cash_movements,
      ONLY public.cash_registers,
      ONLY public.cash_sessions,
      ONLY public.cost_layers,
      ONLY public.coupon_redemptions,
      ONLY public.coupon_targets,
      ONLY public.coupons,
      ONLY public.customer_wallets,
      ONLY public.customers,
      ONLY public.delivery_assignments,
      ONLY public.delivery_cash_movements,
      ONLY public.delivery_courier_shifts,
      ONLY public.delivery_couriers,
      ONLY public.delivery_jobs,
      ONLY public.delivery_proofs,
      ONLY public.delivery_settings,
      ONLY public.delivery_settlements,
      ONLY public.delivery_status_events,
      ONLY public.delivery_zones,
      ONLY public.document_sequences,
      ONLY public.expense_categories,
      ONLY public.expenses,
      ONLY public.fiscal_documents,
      ONLY public.fiscal_settings,
      ONLY public.import_sessions,
      ONLY public.inventory_adjustments,
      ONLY public.inventory_movements,
      ONLY public.invitations,
      ONLY public.kds_stations,
      ONLY public.layaway_installments,
      ONLY public.layaway_payments,
      ONLY public.layaways,
      ONLY public.locations,
      ONLY public.login_attempts,
      ONLY public.lots,
      ONLY public.memberships,
      ONLY public.nexi_business_graphs,
      ONLY public.nexi_channel_identities,
      ONLY public.nexi_conversations,
      ONLY public.nexi_memory_summaries,
      ONLY public.nexi_messages,
      ONLY public.nexi_tool_runs,
      ONLY public.open_account_lines,
      ONLY public.open_accounts,
      ONLY public.option_groups,
      ONLY public.options,
      ONLY public.order_item_lots,
      ONLY public.order_item_options,
      ONLY public.order_items,
      ONLY public.orders,
      ONLY public.outbox,
      ONLY public.payable_payments,
      ONLY public.payables,
      ONLY public.payments,
      ONLY public.pin_authorizations,
      ONLY public.pin_failures,
      ONLY public.price_tiers,
      ONLY public.product_categories,
      ONLY public.product_images,
      ONLY public.product_option_groups,
      ONLY public.product_tier_prices,
      ONLY public.products,
      ONLY public.promotion_redemptions,
      ONLY public.promotion_targets,
      ONLY public.promotions,
      ONLY public.purchase_receipt_items,
      ONLY public.purchase_receipts,
      ONLY public.purchase_reception_items,
      ONLY public.purchase_receptions,
      ONLY public.quotes,
      ONLY public.receivable_installments,
      ONLY public.receivable_payments,
      ONLY public.receivables,
      ONLY public.recipe_items,
      ONLY public.recipes,
      ONLY public.refund_items,
      ONLY public.refunds,
      ONLY public.restaurant_tables,
      ONLY public.salon_zones,
      ONLY public.stock,
      ONLY public.stock_alerts,
      ONLY public.stock_reservations,
      ONLY public.supplier_document_files,
      ONLY public.supplier_document_lines,
      ONLY public.supplier_documents,
      ONLY public.supplier_products,
      ONLY public.suppliers,
      ONLY public.tenant_counters,
      ONLY public.tenant_role_overrides,
      ONLY public.tenants,
      ONLY public.user_active_context,
      ONLY public.user_pins,
      ONLY public.users,
      ONLY public.wallet_movements,
      ONLY public.whatsapp_bots,
      ONLY public.whatsapp_conversations,
      ONLY public.whatsapp_delivery_zones,
      ONLY public.whatsapp_messages,
      ONLY public.whatsapp_orders,
      ONLY auth.users
    RESTART IDENTITY RESTRICT;
    DO $verify$
    BEGIN
      IF NOT EXISTS (SELECT FROM public.permissions)
         OR NOT EXISTS (SELECT FROM public.role_permissions)
         OR NOT EXISTS (SELECT FROM public.tbl_tipos_maestra) THEN
        RAISE EXCEPTION 'Catálogos iniciales incompletos';
      END IF;
    END
    $verify$;
  \else
    -- Conserva proyectos, configuración y definiciones de herramientas.
    TRUNCATE TABLE ONLY public.nexi_scopes, ONLY public.nexi_conversations,
      ONLY public.nexi_messages, ONLY public.nexi_graphs,
      ONLY public.nexi_tool_runs, ONLY public.nexi_usage
    RESTART IDENTITY RESTRICT;
  \endif
  COMMIT;
  \echo Reinicio completado
\else
  ROLLBACK;
  \echo Vista previa sin cambios. La confirmación debe coincidir con BORRAR_ seguido del nombre de la base.
\endif
