-- SPDX-License-Identifier: AGPL-3.0-or-later
--
-- A session that has never run a turn is idle. `Active` means "a turn is in
-- flight" for every reader (the client's send/queue decision, its flush
-- gate, the composer chip, the sidebar row, `devcli`'s completion wait), and
-- the initial value is now written explicitly by
-- `PgStore::create_session`. This migration repairs the default for any
-- writer that omits the column.
ALTER TABLE sessions
    ALTER COLUMN status SET DEFAULT 'idle';

-- Sessions left mid-turn by a process that died are unreachable: the
-- server's `active_sessions` set and the permission broker's pending map
-- are in memory and start empty, so a server-executed turn cannot be in
-- flight when this runs (migrations run at startup, before the server serves
-- a request). Device-assigned rows are deliberately excluded — their
-- executor owns the status and repairs them through
-- `handoff::reclaim_sessions`. The same predicate runs again on every boot
-- in `PgStore::reset_orphaned_sessions` (`04-13-PLAN.md`), so a crash after
-- this migration still heals.
UPDATE sessions
   SET status = 'idle'
 WHERE status IN ('active', 'waiting_for_permission', 'migrating')
   AND executor_device_id IS NULL;
