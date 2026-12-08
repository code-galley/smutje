-- SPDX-License-Identifier: AGPL-3.0-or-later

-- A user's AT Protocol (PDS) OAuth session: the rotating refresh token and the
-- DPoP key (both in the encrypted `secret_ciphertext` blob) plus the routing
-- fields a refresh needs. One session per user (the latest login wins).
CREATE TABLE atproto_sessions (
    user_id uuid PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    secret_ciphertext bytea NOT NULL,
    token_endpoint text NOT NULL,
    client_id text NOT NULL,
    pds_url text,
    scope text NOT NULL,
    expires_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
