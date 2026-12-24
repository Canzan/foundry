-- crates/foundry-store/migrations/0041_integration_discord.sql
-- discord-integration (ADR-EIP-008 d1): `discord` becomes a channel kind.
--
-- The three `kind IN (…)` checks of 0030_integrations.sql are the only schema
-- facts the new kind changes: a connection, a route and an audit record of kind
-- `discord` must be writable. Nothing else about the kind lives in the schema —
-- the kind column stays TEXT and the closed set stays the CHECK.
--
-- Each check is dropped and added back under the name PostgreSQL gave the
-- anonymous CHECK of 0030 (`<table>_kind_check`), so a reader that names the
-- constraint keeps naming the same thing. Widening a CHECK needs no table
-- rewrite and no backfill: every stored row already satisfies the wider set.
--
-- Reverting it (`'discord'` removed from each list again) refuses while a
-- `discord` row exists, which is the point: the rows would otherwise outlive
-- the kind.

ALTER TABLE integration_connections
    DROP CONSTRAINT integration_connections_kind_check;
ALTER TABLE integration_connections
    ADD CONSTRAINT integration_connections_kind_check
    CHECK (kind IN ('slack', 'matrix', 'discord'));

ALTER TABLE integration_routes
    DROP CONSTRAINT integration_routes_kind_check;
ALTER TABLE integration_routes
    ADD CONSTRAINT integration_routes_kind_check
    CHECK (kind IN ('slack', 'matrix', 'discord', 'webhook'));

ALTER TABLE integration_audit_events
    DROP CONSTRAINT integration_audit_events_kind_check;
ALTER TABLE integration_audit_events
    ADD CONSTRAINT integration_audit_events_kind_check
    CHECK (kind IN ('slack', 'matrix', 'discord', 'webhook', 'email'));
