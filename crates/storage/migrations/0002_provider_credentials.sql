-- SPDX-License-Identifier: AGPL-3.0-or-later

CREATE TABLE provider_credentials (
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    provider_id text NOT NULL,
    secret_ciphertext bytea NOT NULL,
    base_url text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, provider_id)
);
