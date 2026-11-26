# Matrix login for Smutje: the MAS migration

**Status: plan only. Nothing on piai has been changed.**

`smutje.sys-tem.org` ships with AT Protocol login. Matrix login needs an OIDC
issuer whose subject is a Matrix user, and piai has none: it runs Synapse
directly, and Synapse is not an OIDC provider for third-party applications.

## What is on piai today

| Fact | Value |
|---|---|
| Synapse | `1.166.0` (`matrixdotorg/synapse:develop`), `server_name: mtx.sys-tem.org` |
| Users | **12,787** rows in `synapse.users` |
| Auth | Synapse's own login (no `matrix_authentication_service`, no `msc3861`) |
| Bridges | mautrix signal/slack/telegram/whatsapp/discord, each with its own Postgres |
| Ingress | Traefik on :80/:443/:8448, `traefik_default`, ACME `default` + `inwx` resolvers |
| MAS | absent |

## Why this is not a deploy step

Adding Matrix login means making **MAS the authentication service** for that
homeserver (Synapse delegates login via MSC3861). That is not a sidecar:

- every Element / SchildiChat / other client logs in through MAS afterwards;
- the 12,787 existing accounts must be imported (`syn2mas`), because MAS has its
  own user store — an account that is not in MAS cannot sign in;
- password login on Synapse is disabled at the switch, so a half-migrated state
  locks users out;
- MAS needs its own database, secrets, and (for password reset and verification)
  SMTP.

Doing that inside a Smutje rollout would couple an app deployment to the
availability of a 12k-user homeserver. It belongs in a maintenance window with a
tested rollback.

## Staged plan

1. **Backup.** `pg_dump` of `synapse`, a copy of `~/workspace/matrix-synapse/data`
   (config, signing key, media), and a copy of the compose files. Signing keys are
   the one thing that must not be lost.
2. **Deploy MAS beside Synapse**, own database and secrets, not yet wired to
   Synapse. MAS is reachable only on the Traefik network at first.
3. **Register the Smutje client** in MAS (OAuth client, redirect
   `https://smutje.sys-tem.org/api/v1/auth/callback/oidc/matrix`, scopes `openid
   profile`), and add to `deploy/piai/auth.toml`:
   ```toml
   [oidc.matrix]
   id = "matrix"
   name = "Matrix"
   issuer = "https://auth.mtx.sys-tem.org/"
   client_id = "smutje"
   client_secret = "…"
   redirect_uri = "https://smutje.sys-tem.org/api/v1/auth/callback/oidc/matrix"
   kind = "matrix"
   ```
4. **Dry-run the user migration** (`syn2mas --dry-run`): confirm the count matches
   the 12,787 and that every user maps; reconcile any that do not.
5. **Window.** Run the real import, enable `msc3861`, restart Synapse, verify: a
   fresh client login, an existing client's next login, a bridge still posting, and
   federation.
6. **Rollback.** Disable `msc3861`, restore `homeserver.yaml`, restart. The import
   copies users into MAS; Synapse's own credentials remain, so the old login works
   again.

## What I need to proceed

- a maintenance window, and confirmation that Element clients may be asked to
  sign in again;
- the MAS hostname (for example `auth.mtx.sys-tem.org`) and its DNS record;
- SMTP details if password reset should work;
- the backup above taken and verified.

Until then, `smutje.sys-tem.org` signs people in with AT Protocol, and the
`LSP and MCP`/sidebar surfaces keep reporting what they know rather than a
Matrix identity that does not exist.
