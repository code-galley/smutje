-- SPDX-License-Identifier: AGPL-3.0-or-later
--
-- Local/OpenAI-compatible providers may be configured with a base URL and no
-- API key (Ollama, LM Studio, vLLM, gateways that authenticate elsewhere).
ALTER TABLE provider_credentials
    ALTER COLUMN secret_ciphertext DROP NOT NULL;
