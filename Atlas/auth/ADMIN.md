# Atlas administration

Panel: `https://atlas.manisahome.com/admin` · requires a session with role `owner` or `admin`.

## Permissions

| Action | owner | admin | viewer |
|---|---|---|---|
| View panel, stats, user list | yes | yes | no (403) |
| Create user | yes | yes | no |
| Disable / enable user | yes | yes | no |
| Revoke a user's sessions | yes | yes | no |
| Delete user | yes | yes | no |
| Delete or disable an `owner` | own account only | no | no |
| Grant `owner` role | never from the panel | never | never |
| Generate invite code | yes | yes | no |

`owner` is set only by `promote_owner.py` run on the server, once, because the `one_owner`
partial unique index permits exactly one.

## Actions

- **Create user** — email, name, temporary password (12+ chars), role (`viewer`|`admin`). The
  account is active immediately; hand the password over out of band and have it changed.
- **Disable** — sets `disabled_at`, revokes every live session in the same transaction, and makes
  login return the standard `invalid_credentials` (a disabled account is indistinguishable from a
  wrong password). Re-enable reverses it.
- **Revoke sessions** — signs the user out everywhere without touching their password or role.
- **Delete** — revokes sessions, then removes the account and its session rows. Irreversible.
- **Stats** — user counts by role, disabled count, live sessions, open invites, 24 h logins and
  failures.
- **Invites** — generate a 25-character Crockford-base32 code (no I/L/O/U). Shown once; only its
  SHA-256 is stored. Single use.

## Safety rules enforced in code

- Every admin route re-checks the role server-side; nothing depends on the UI hiding a button.
- All admin POSTs require the `X-CSRF-Token` header matching the `atlas_csrf` cookie.
- The `Origin` header must equal `ATLAS_ORIGIN`; a cross-origin POST is refused before any work.
- An admin cannot disable or delete their own account (no self-lockout), and cannot delete an owner.
- Anonymous admin requests return 401; authenticated non-admins get 403.
- Rate limiting covers only `/auth/login` and `/auth/register`; admin actions after login are not
  throttled by it.

## Auditing

`auth_audit` records event, user id, hashed IP and a bounded detail code. It never contains a
password, token or email address.
