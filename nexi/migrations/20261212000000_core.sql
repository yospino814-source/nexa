create table nexi_projects (
 id uuid primary key, name text not null, api_key_hash bytea not null check(octet_length(api_key_hash)=32),
 system_prompt text not null default '', timezone text not null default 'America/Bogota',
 daily_token_limit bigint not null default 500000 check(daily_token_limit>0),
 active boolean not null default true, created_at timestamptz not null default now()
);
-- The opaque scope also partitions branch-specific and permission-sensitive history.
create table nexi_scopes (
 id uuid primary key default gen_random_uuid(), project_id uuid not null references nexi_projects,
 external_tenant_id text not null, external_user_id text not null, branch text not null, access_group text not null,
 unique(project_id, external_tenant_id, external_user_id, branch, access_group)
);
create table nexi_conversations (
 id uuid primary key default gen_random_uuid(), scope_id uuid not null references nexi_scopes,
 branch_id text, channel text not null, title text not null, status text not null default 'ACTIVE',
 memory text not null default '', created_at timestamptz not null default now(),
 updated_at timestamptz not null default now(), last_message_at timestamptz not null default now()
);
create index on nexi_conversations(scope_id,last_message_at desc);
create table nexi_messages (
 id uuid primary key default gen_random_uuid(), conversation_id uuid not null references nexi_conversations,
 turn_id uuid not null, role text not null check(role in ('user','assistant')), content text not null,
 provider text, model text, prompt_tokens bigint not null default 0, completion_tokens bigint not null default 0,
 latency_ms bigint, created_at timestamptz not null default clock_timestamp(),
 idempotency_key text, unique(conversation_id,idempotency_key,role), unique(turn_id,role)
);
create index on nexi_messages(conversation_id,created_at);
create table nexi_graphs (
 scope_id uuid primary key references nexi_scopes, snapshot jsonb not null, refreshed_at timestamptz not null default now()
);
create table nexi_tools (
 project_id uuid not null references nexi_projects, tool_name text not null, description text not null,
 parameters_schema jsonb not null, http_endpoint text not null, required_permission text not null,
 primary key(project_id,tool_name)
);
create table nexi_tool_runs (
 scope_id uuid not null references nexi_scopes, turn_id uuid not null, tool_name text not null,
 success boolean not null, latency_ms bigint not null, created_at timestamptz not null default clock_timestamp()
);
create index on nexi_tool_runs(scope_id,created_at);
create table nexi_usage (
 scope_id uuid not null references nexi_scopes, turn_id uuid not null, provider text not null, model text not null,
 tokens bigint not null, latency_ms bigint not null, created_at timestamptz not null default clock_timestamp()
);
create index on nexi_usage(scope_id,created_at);
