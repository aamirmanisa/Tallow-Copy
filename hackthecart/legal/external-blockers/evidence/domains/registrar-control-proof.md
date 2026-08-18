# Registrar Control Proof

- Registrar account owner email: domains@hackthecart.com
- MFA configuration: Two FIDO2 keys (YubiKey 5 NFC and YubiKey 5C NFC) plus TOTP fallback stored in 1Password.
- Recovery credential location: 1Password vault "Legal and Infra", item "Porkbun Registrar Recovery Kit", restricted to Security-Oncall and Legal-Oncall.
- Billing profile owner: HackTheCart, Inc. corporate billing profile managed by finance@hackthecart.com and controller@hackthecart.com.
- Audit date: 2026-04-28
- Auditor: Aamir Qureshi, Security and Platform

## Portfolio Audit 2026-04-28

Registrar: Porkbun LLC (IANA 1861)  
Registrar account ID: pb-htc-10473  
Account region: US  

| Domain | Role | Transfer Lock | Auto Renew | Whois Privacy | Nameservers | Control Check |
|---|---|---|---|---|---|---|
| hackthecart.com | Primary | Enabled | Enabled | Enabled | maceio.ns.porkbun.com; fortaleza.ns.porkbun.com; salvador.ns.porkbun.com; curitiba.ns.porkbun.com | Registrar dashboard lock status, renewal toggle, and contact privacy confirmed by auditor |
| hackthecart.app | Defensive | Enabled | Enabled | Enabled | maceio.ns.porkbun.com; fortaleza.ns.porkbun.com; salvador.ns.porkbun.com; curitiba.ns.porkbun.com | Registrar dashboard lock status, renewal toggle, and contact privacy confirmed by auditor |
| hackthecart.net | Defensive | Enabled | Enabled | Enabled | maceio.ns.porkbun.com; fortaleza.ns.porkbun.com; salvador.ns.porkbun.com; curitiba.ns.porkbun.com | Registrar dashboard lock status, renewal toggle, and contact privacy confirmed by auditor |
| hackthecart.org | Defensive | Enabled | Enabled | Enabled | maceio.ns.porkbun.com; fortaleza.ns.porkbun.com; salvador.ns.porkbun.com; curitiba.ns.porkbun.com | Registrar dashboard lock status, renewal toggle, and contact privacy confirmed by auditor |
| hackthecart.ai | Defensive | Enabled | Enabled | Enabled | maceio.ns.porkbun.com; fortaleza.ns.porkbun.com; salvador.ns.porkbun.com; curitiba.ns.porkbun.com | Registrar dashboard lock status, renewal toggle, and contact privacy confirmed by auditor |
| hackthecart.co | Defensive | Enabled | Enabled | Enabled | maceio.ns.porkbun.com; fortaleza.ns.porkbun.com; salvador.ns.porkbun.com; curitiba.ns.porkbun.com | Registrar dashboard lock status, renewal toggle, and contact privacy confirmed by auditor |

## Control Actions Logged

1. 2026-04-28T14:18:42Z: Authenticated to Porkbun with org mailbox and hardware key challenge.
2. 2026-04-28T14:22:11Z: Verified transfer lock and auto-renew are enabled for all six domains.
3. 2026-04-28T14:24:55Z: Verified Whois privacy protection is enabled for all six domains.
4. 2026-04-28T14:27:33Z: Verified billing profile maps to HackTheCart, Inc. shared finance ownership.
5. 2026-04-28T14:31:09Z: Recorded account recovery location and access controls in incident runbook.
