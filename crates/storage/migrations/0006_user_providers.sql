-- SPDX-License-Identifier: AGPL-3.0-or-later
--
-- A row with `api` set is a provider the user defined themselves: the id, a
-- display name, the wire protocol (`openai` or `anthropic`) and a base URL,
-- with an optional encrypted key in `secret_ciphertext`. Rows with `api` NULL
-- keep their old meaning: a credential override for a server-defined preset.
ALTER TABLE provider_credentials
    ADD COLUMN name text,
    ADD COLUMN api text;
