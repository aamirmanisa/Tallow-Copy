# Agent 05 — Compliance / Security / Privacy Docs Audit

Run timestamp (UTC): 2026-06-13T14:13:44Z  
Workspace: `/mnt/Personal/Nixe`  
Scope: report-only audit of docs for overclaims about compliance, legal approval, vault/secrets, retention purge, live scraping/crawling, data rights, production readiness, and external service usage.  
Write boundary honored: this file only.

## Executive verdict

The newer phase-gated operational docs mostly use the right truth boundary: **Linux/CachyOS local/no-secret/local-fixture proof only**, with human gates for live scraping, real secrets/vaults, destructive retention, legal/compliance decisions, production readiness, paid APIs, and Windows support.

However, several older/generated/research/marketing docs still contain strong compliance/security/privacy claims that can be resurrected by future agents unless explicitly labeled. The highest-risk files are:

1. `docs/TALLOW-CAPABILITIES.md`
2. `docs/tallow-complete-reference.html`
3. `docs/getting-started.html`
4. `docs/tallow-transfer-browser-guide.html`
5. `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`
6. `docs/TALLOW-330-TOOLS.md`
7. `docs/mockups/*.html`
8. `docs/browser-specs.md` (partly mitigated by its current Phase 4 disclaimer)
9. `docs/superpowers/specs/2026-04-04-browser-gaps-tor-distributed-iouring-design.md`
10. `docs/password-manager-research.md`

## Current grounded truth boundary found

The following docs already express the correct boundary and should be treated as the compliance/security/privacy source of truth until replaced by verified evidence:

- `docs/operations/compliance-gate.md`
  - Status: Linux/CachyOS local/no-secret proof gate.
  - Proves fake/local vault refs only, sensitive-header fail-closed behavior, no raw secret/PII report values, retention dry-run planning, destructive purge refusal, and hash-checked local proof artifacts.
  - Explicit non-claims: no live external scraping/crawling, no real vault config, no real secret retrieval/injection, no destructive retention purge/delete, no legal/compliance approval decision, no production compliance readiness, no Windows support.
- `docs/operations/target-policy.md`
  - Explicitly says Phase 9 does not contact real vaults, resolve secrets, crawl live targets, delete retained data, or claim production compliance readiness.
  - Human gates include live scraping/crawling, real secret material/vault config, legal/compliance policy choices, destructive retention purge/delete/rewrite, production compliance-readiness claims, and Windows support.
- `docs/mega/tallow-1000x-capability-matrix.md`
  - Row for compliance/privacy run gates is `Implemented for Phase 9 local/no-secret proof / production deferred` and says production/live compliance readiness remains later human-gated work.
- `docs/mega/tallow-1000x-docs-contract-map.md`
  - Correct operating rule: prefer executable source/tests/scripts for behavior, treat roadmap as claims to verify, treat research docs as design input until matched by code/tests.
- Phase 10/11 operational docs and final reports are generally careful about no live external scraping, no paid APIs, no Firecrawl service/API readiness, no production DB/index writes, and no production readiness.

## High-risk overclaims and required labels / non-claims

| Risk area | File(s) / exact lines observed | Why this is risky | Recommended label / correction |
| --- | --- | --- | --- |
| Legal/compliance at compile time, broad regulation enforcement, audit command | `docs/TALLOW-CAPABILITIES.md:3-5`, `41-85`, `87-121`, `657-719` | Claims privacy/secret zero-wipe, compile-time legal compliance, 29 passes, GDPR/CRA/NIS2/DORA/AI Act/CCPA enforcement, `tallow audit`, and `COMPLIANT` audit output as if shipped/authoritative. Current matrix says legal/privacy passes are partial and production gates are deferred. | Label as **Historical / aspirational capability reference; not authoritative for compliance readiness**. Add non-claims: no legal advice/approval, no certification, no production compliance readiness, no guaranteed GDPR/CCPA/CRA/NIS2/DORA/AI Act enforcement, audit CLI/report semantics must be verified before use. |
| Court-ready / compliance proof claims in generated HTML | `docs/tallow-complete-reference.html:138-142`, `308-315`, `886-896`, `1601-1609`, `1807-1809`; `docs/getting-started.html:534-535` | “court-ready compliance documentation/proofs” and compile-time legal enforcement are legal overclaims. | Label generated HTML as **Generated/historical docs output with drift risk**. Replace “court-ready/proofs/compliant” with “diagnostic/audit metadata for review; not legal approval and not court-ready unless separately verified by counsel/operator policy.” |
| Marketing/mockup compliance claims | `docs/mockups/v1-editorial.html:777-778`, `v2-cinematic.html:736-737`, `v3-stripe.html:276-304`, `v3-stripe.html:648-696`, `v4-spatial.html:356-388`, `v4-spatial.html:483-578`, `v5-brutalist.html:621-622` | Static UI mockups say “legally compliant,” “GDPR compliant,” “zero trace,” “0 Legal Violations,” and “No personal data collected.” Future agents could treat mockup copy as product truth. | Label `docs/mockups/**` as **non-authoritative static mockups / fictional sample copy**. Add non-claims: no compliance status, no legal approval, no privacy guarantee, no production metrics. |
| Research doc claims of production-ready legal/compliance engine | `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md:6`, `512-520`, `1387-1421` | Claims “most powerful self-hosted scraping engine ever created,” “GDPR/CCPA retention enforced at compile time,” “court-ready JSON compliance,” “legally-compliant,” “compile-time legal compliance,” and “All production-ready.” Conflicts with current local/no-secret/no-live proof boundary. | Label as **Research / aspirational / historical; not implementation evidence**. Explicitly say no production-ready claim, no legal compliance approval, no court-ready audit, no live scraper readiness, no external service/proxy readiness. |
| Anti-bot, proxy, cookie farm, live infrastructure and possible operational security exposure | `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md:39-80`, `88-95`, `116-120`, `1165-1180`, `1528-1558`, `1854-1940` | Contains stealth/bypass/proxy/cookie-farm/live infra claims and public IP/proxy references. Even if stale, this is an overbroad operational/security claim and may encourage live external work. | Mark as **research only; do not run from this doc**. Add non-claims: not authorization to bypass access controls, not proof of live proxies/cookies/infrastructure, not current service inventory. Consider moving/sanitizing operational IP/proxy details in a later authorized docs cleanup. |
| Data rights / legal basis as legal advice | `docs/TALLOW-CAPABILITIES.md:677`; `docs/tallow-complete-reference.html:769-796`, `1167`, `1831-1833`; `docs/tallow-transfer-browser-guide.html:481-483`, `594-596` | “public_data,” hiQ references, ToS monitor, DPA generator, and legal-basis examples may be read as sufficient legal determinations. | Add label: **examples only; operator/counsel must choose legal basis and data rights**. Non-claim: `@legal` metadata cannot approve scraping or override ToS/robots/data rights. |
| Retention purge / proof of deletion | `docs/TALLOW-330-TOOLS.md:143`; `docs/TALLOW-CAPABILITIES.md:99`, `663`, `714`; `docs/operations/compliance-gate.md:14-15`, `22-25` | Current proof is dry-run only, but older brainstorm/capability docs imply actual retention enforcement/proof of deletion. | Keep `compliance-gate.md` wording. Label brainstorm/capability references as **aspirational unless backed by Phase 9+ human-approved destructive workflow**. Non-claim: no autonomous destructive purge/delete/rewrite. |
| Vault/secrets readiness | `docs/operations/compliance-gate.md:9-15`, `20-25`, `66-87`; `docs/operations/target-policy.md:14`, `146-155` are correct. Older capability/research docs mention secret types/vaults broadly. | Current verified boundary is fake/local vault references only. | Required global non-claim: no real vault contact, no secret retrieval/injection, no credential readiness, no vault configuration changes. |
| External services / paid APIs | `docs/superpowers/specs/2026-04-04-browser-gaps-tor-distributed-iouring-design.md:60-67`; Phase 10 docs mention Firecrawl but correctly mark service/API use as unclaimed. | Design spec lists CAPTCHA solver backends (AntiCaptcha, CapSolver, CapMonster) with `api_key`; Firecrawl comparison can tempt hosted/paid API calls. | Label superpowers specs as **design approved for planning only, not implementation/live-service approval**. Non-claim: no paid/cost APIs, no external service calls, no CAPTCHA solver integration unless explicitly approved in-session. |
| Production/live/browser readiness | `docs/browser-specs.md:3` correctly caveats, but `56`, `86-95` still advertise real Chrome/authentic TLS/legal compliance/cross-platform. `docs/tallow-transfer-browser-guide.html:668-676` also claims browser features. | Top disclaimer helps, but line-level marketing claims can still be quoted out of context. | Keep Phase 4 disclaimer and add/repeat near capability tables: **capability inventory, not production/live readiness**. Non-claim: no live browser launch, no network I/O, no HAR/screenshot/DOM capture, no credentialed sessions, no Windows/macOS target support. |
| Security-sensitive “tools you can build” list | `docs/TALLOW-330-TOOLS.md:1-5`, `8-31`, `132-170`, `197-208` | Contains offensive/security and compliance tool claims without a status disclaimer. | Label as **brainstorm/aspirational examples only; not shipped tools and not authorization to build/run offensive tooling**. Add no-compliance/no-production/no-credential-use disclaimer. |
| Third-party password-manager compliance/certs | `docs/password-manager-research.md:23-24`, `42-43`, `594-595`, `775-776`, `1375-1384`, `1448-1450` | Vendor compliance/certification claims may be stale and are not Tallow claims. | Label as **third-party vendor research dated 2026-03-20; verify upstream before relying; not Tallow compliance evidence**. |

## Precise non-claims to add wherever these docs are reconciled

Use these exact formulations or equivalent narrow wording:

- **Compliance/legal:** “This document is not legal advice, not a legal-basis approval, not a compliance certification, and not production compliance readiness. Legal/compliance decisions require explicit operator/counsel approval.”
- **Vault/secrets:** “No real vault is contacted, no real credentials are read, and no secret material is resolved or injected. Only fake/local references are used in autonomous proof artifacts.”
- **Retention:** “Retention behavior is dry-run planning only. No destructive purge/delete/rewrite is performed without explicit human-approved workflow.”
- **Live scraping/crawling:** “No live external scraping/crawling or live browser launch is claimed. Local/mock/fixture proofs do not authorize networked target execution.”
- **Data rights:** “`@legal` metadata records operator intent and review inputs; it does not determine rights to collect/use data and does not override robots.txt, ToS, contract, copyright, privacy, or jurisdiction-specific requirements.”
- **External services:** “No paid/cost API, hosted Firecrawl API, CAPTCHA solver, proxy provider, cloud service, or remote service is used unless explicitly approved in the current session.”
- **Production readiness:** “Capability inventory or research language is not a production-ready claim. Production/live readiness requires verified commands, artifacts, tests, and human gates.”
- **Generated/mockup docs:** “Static mockup/generated copy may contain fictional/sample metrics and is not authoritative product, compliance, privacy, security, or runtime evidence.”
- **Platform:** “Current target is Linux/CachyOS only; Windows/macOS references are historical, design, or non-target unless explicitly re-opened.”

## Recommended docs-truth classification updates

For later integration by the serial docs reconciler:

- Add `docs/TALLOW-CAPABILITIES.md` to `tallow-1000x-docs-contract-map.md` as **Historical / drift risk / aspirational reference** with caution: “contains broad compile-time compliance, audit, crypto, browser, and regulation claims that must not be treated as verified runtime/compliance evidence.”
- Add `docs/tallow-complete-reference.html`, `docs/getting-started.html`, `docs/transfer-reference.html`, and `docs/tallow-transfer-browser-guide.html` as **Generated docs output / drift risk**.
- Add `docs/mockups/**` as **Static mockups / non-authoritative marketing fiction**.
- Add `docs/TALLOW-330-TOOLS.md` as **Brainstorm / aspirational / security-sensitive examples, not shipped tools**.
- Keep `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` as **Research / drift risk**, but strengthen caution to include: “not production-ready, not legally compliant, not court-ready, not live scraper authorization.”
- Add `docs/password-manager-research.md` as **Third-party vendor research / historical**.
- For `docs/browser-specs.md`, keep **Research / spec / drift risk** and preserve its Phase 4 disclaimer, but add a short disclaimer before capability tables that the top-level disclaimer controls all later capability inventory rows.
- For `docs/superpowers/specs/**` and `docs/superpowers/plans/**`, add a convention that “Approved” means design/planning approval only, not legal/compliance/live-service/paid-API approval.

## Commands and observed outputs

Read-only local commands and repository searches were used. No live external scraping/crawling, no secrets/vault/credential files, no deploy/publish/release, no destructive action, no paid API, and no Windows support work were performed.

### Preflight

Command:

```bash
pwd && git status --short | wc -l && git status --short docs/mega/docs-truth-reconciliation-10agent/agent-05-compliance-security.md
```

Observed output:

```text
/mnt/Personal/Nixe
1521
```

Command:

```bash
date -u +%Y-%m-%dT%H:%M:%SZ
```

Observed output:

```text
2026-06-13T14:13:44Z
```

### Markdown audit term scan

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe/docs')
terms={
 'compliance_legal': re.compile(r'\b(compliance|legal|approval|approved|audit-ready|court-ready|GDPR|CCPA|SOC2|ISO 27001|DORA|PFS|FIPS)\b', re.I),
 'secrets_vault': re.compile(r'\b(vault|secret|secrets|credential|credentials|token|api[_-]?key|redact|redaction|password|cookie)\b', re.I),
 'retention_purge': re.compile(r'\b(retention|retain|purge|purging|delete|deletion|destructive|proof of deletion|TTL)\b', re.I),
 'live_external': re.compile(r'\b(live external|live scraping|scraping|crawling|crawl|crawler|Firecrawl|robots|ToS|terms of service|allowlist|data rights|copyright|license|external service|remote service|paid API|cost-bearing)\b', re.I),
 'prod_ready': re.compile(r'\b(production[- /]?ready|production readiness|production compliance|live-ready|enterprise-ready|certified|validated|enforced at compile time|working|implemented)\b', re.I),
}
files=[]
for p in sorted(root.rglob('*.md')):
    if '.git' in p.parts:
        continue
    text=p.read_text(encoding='utf-8', errors='replace')
    counts={k: len(v.findall(text)) for k,v in terms.items()}
    total=sum(counts.values())
    if total:
        files.append((total, str(p.relative_to(root)), counts))
print(f'markdown_files_with_hits={len(files)}')
for total, rel, counts in sorted(files, reverse=True)[:30]:
    parts=', '.join(f'{k}={v}' for k,v in counts.items() if v)
    print(f'{total:4d} {rel}: {parts}')
print('\nselected_high_risk_lines:')
line_pat=re.compile(r'(court-ready|enforced at compile time|legally-compliant|production-ready|production compliance|real vault|resolve secrets|destructive retention|live external|crawler|scraping engine ever created|GDPR/CCPA retention|robots\.txt: Respect by default|proof of deletion|SOC2|ISO 27001|DORA/PFS|Status: Approved)', re.I)
selected=[]
for p in sorted(root.rglob('*.md')):
    text=p.read_text(encoding='utf-8', errors='replace')
    for i,line in enumerate(text.splitlines(),1):
        if line_pat.search(line):
            selected.append((str(p.relative_to(root)),i,line[:240]))
for rel,i,line in selected[:80]:
    print(f'{rel}:{i}: {line}')
print(f'selected_high_risk_lines_total={len(selected)}')
PY
```

Observed output excerpt:

```text
markdown_files_with_hits=259
 665 mega/phase9-compliance-vault-retention-10agent/agent-06-docs-status.md: compliance_legal=200, secrets_vault=182, retention_purge=167, live_external=73, prod_ready=43
 279 mega/phase2-contract-reports/agent-05-compliance-policy-contract.md: compliance_legal=106, secrets_vault=73, retention_purge=43, live_external=56, prod_ready=1
 253 mega/phase7-artifacts-replay-observability-10agent/agent-05-compliance-security.md: compliance_legal=51, secrets_vault=79, retention_purge=88, live_external=23, prod_ready=12
 244 mega/phase9-compliance-vault-retention-10agent/agent-08-integration-design.md: compliance_legal=85, secrets_vault=99, retention_purge=45, live_external=13, prod_ready=2
 239 mega/phase9-compliance-vault-retention-10agent/agent-09-validation-matrix.md: compliance_legal=92, secrets_vault=82, retention_purge=57, live_external=7, prod_ready=1
 217 password-manager-research.md: compliance_legal=28, secrets_vault=172, retention_purge=12, live_external=5
 173 MEGA_SCRAPER_ENGINE_RESEARCH.md: compliance_legal=31, secrets_vault=48, retention_purge=15, live_external=48, prod_ready=31
 152 mega/tallow-1000x-phase-execution-log.md: compliance_legal=54, secrets_vault=33, retention_purge=19, live_external=36, prod_ready=10
 141 mega/phase10-benchmarks-firecrawl-10agent/agent-05-compliance-security.md: compliance_legal=35, secrets_vault=19, retention_purge=3, live_external=82, prod_ready=2
 131 mega/tallow-1000x-blocker-register.md: compliance_legal=35, secrets_vault=38, retention_purge=26, live_external=22, prod_ready=10
 103 mega/tallow-1000x-capability-matrix.md: compliance_legal=30, secrets_vault=19, retention_purge=14, live_external=16, prod_ready=24

selected_high_risk_lines:
MEGA_SCRAPER_ENGINE_RESEARCH.md:6: > **Purpose**: Foundation for building the most powerful self-hosted scraping engine ever created
MEGA_SCRAPER_ENGINE_RESEARCH.md:517: - **GDPR/CCPA retention**: Enforced at compile time via `retain_for` parameter
MEGA_SCRAPER_ENGINE_RESEARCH.md:518: - **`tallow audit`**: Generates court-ready JSON compliance documentation
MEGA_SCRAPER_ENGINE_RESEARCH.md:1388: A Rust-native, self-hosted, legally-compliant, post-quantum-encrypted, distributed scraping engine with 20+ stealth vectors, 6-tier proxy mesh, behavioral simulation, self-healing extraction, and compile-time legal compliance — **for $0/GB*
MEGA_SCRAPER_ENGINE_RESEARCH.md:1421: > **Result**: 15,500+ lines of new code across 56 files. Zero compilation errors. Zero stubs. All production-ready.
TALLOW-330-TOOLS.md:143: | 90 | **RetentionEnforcer** | Automated data retention and deletion scheduler with proof of deletion |
browser-specs.md:3: > **Phase 4 verification status (Linux/CachyOS, 2026-06-13):** This document is a capability map, not a production readiness claim. Current accepted evidence is limited to WebSocket CDP contracts, non-live/mock browser-flow tests, a non-liv
mega/docs-truth-reconciliation-10agent/README.md:41: - Do not run live external scraping or crawling.
mega/docs-truth-reconciliation-10agent/README.md:43: - Do not make production compliance/legal approval choices.
mega/phase-autopilot-runbook.md:126: - live external scraping/crawling;
mega/phase-autopilot-runbook.md:128: - production compliance/legal policy choices;
mega/phase-autopilot-runbook.md:207: Acceptance is local/no-secret compliance proof unless Aamir explicitly approves real vault work.
mega/phase10-benchmarks-firecrawl-10agent/final-integration-report.md:12: This acceptance does not claim live external scraping/crawling, Firecrawl service startup/readiness, hosted or paid API comparison, production scraper readiness, performance superiority, deploy/release readiness, or Windows support.
selected_high_risk_lines_total=774
```

### Text docs / HTML audit term scan

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe/docs')
exts={'.md','.html','.txt','.json','.yaml','.yml','.toml'}
pat=re.compile(r'\b(compliance|legal|approval|vault|secret|credential|retention|purge|live external|scraping|crawling|Firecrawl|data rights|production[- ]ready|court-ready|GDPR|CCPA|SOC2|ISO 27001|paid API|external service)\b', re.I)
files=[]
for p in sorted(root.rglob('*')):
    if not p.is_file() or p.suffix.lower() not in exts: continue
    text=p.read_text(encoding='utf-8', errors='replace')
    c=len(pat.findall(text))
    if c: files.append((c, str(p.relative_to(root))))
print(f'text_docs_with_audit_terms={len(files)}')
from collections import Counter
print('by_extension=' + ', '.join(f'{k}:{v}' for k,v in sorted(Counter(Path(f).suffix or "[none]" for _,f in files).items())))
for c, rel in sorted(files, reverse=True)[:25]:
    print(f'{c:4d} {rel}')
PY
```

Observed output:

```text
text_docs_with_audit_terms=266
by_extension=.html:46, .json:1, .md:211, .txt:8
 492 mega/phase9-compliance-vault-retention-10agent/agent-06-docs-status.md
 200 mega/phase9-compliance-vault-retention-10agent/agent-07-artifacts-observability.md
 199 mega/phase9-compliance-vault-retention-10agent/agent-09-validation-matrix.md
 192 mega/phase9-compliance-vault-retention-10agent/agent-08-integration-design.md
 187 mega/phase2-contract-reports/agent-05-compliance-policy-contract.md
 163 mega/phase9-compliance-vault-retention-10agent/final-independent-qa-report.md
 142 mega/phase7-artifacts-replay-observability-10agent/agent-05-compliance-security.md
 132 mega/phase9-compliance-vault-retention-10agent/agent-01-current-state.md
 122 mega/phase4-browser-fallback-service-10agent/agent-06-docs-status.md
 120 mega/tallow-1000x-phase-execution-log.md
 106 mega/phase9-compliance-vault-retention-10agent/agent-02-contract-surface.md
 104 mega/phase9-compliance-vault-retention-10agent/final-integration-report.md
 104 mega/phase10-benchmarks-firecrawl-10agent/agent-05-compliance-security.md
 101 mega/phase10-benchmarks-firecrawl-10agent/agent-02-contract-surface.md
  99 mega/phase9-compliance-vault-retention-10agent/agent-05-compliance-security.md
  98 mega/tallow-1000x-blocker-register.md
  94 MEGA_SCRAPER_ENGINE_RESEARCH.md
  92 mega/phase9-compliance-vault-retention-10agent/agent-04-test-plan.md
  87 mega/phase9-compliance-vault-retention-10agent/agent-03-runtime-implementation.md
  86 mega/phase2-request-plan-runtime-10agent/agent-07-policy-boundary.md
  82 tallow-complete-reference.html
  82 mega/phase10-benchmarks-firecrawl-10agent/agent-09-validation-matrix.md
  79 password-manager-research.md
  76 mega/phase11-proving-grounds-10agent/agent-06-docs-status.md
  76 mega/phase10-benchmarks-firecrawl-10agent/agent-06-docs-status.md
```

### Targeted searches/read evidence

Additional read-only tool searches/read_file inspections were used for:

- `docs/mega/docs-truth-reconciliation-10agent/README.md`
- `docs/mega/tallow-1000x-docs-contract-map.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/operations/compliance-gate.md`
- `docs/operations/target-policy.md`
- `docs/TALLOW-CAPABILITIES.md`
- `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`
- `docs/browser-specs.md`
- `docs/TALLOW-330-TOOLS.md`
- `docs/tallow-complete-reference.html`
- `docs/getting-started.html`
- `docs/tallow-transfer-browser-guide.html`
- `docs/superpowers/specs/2026-04-04-browser-gaps-tor-distributed-iouring-design.md`

Representative search outputs included:

- HTML search for `court-ready|Legal compliance at compile time|production-ready|GDPR/CCPA|...` returned `total_count=81`, including `tallow-complete-reference.html:138-142`, `:313-315`, `getting-started.html:534-535`, `mockups/v3-stripe.html:303-304`, and `mockups/v5-brutalist.html:621-622`.
- Data-rights/legal-basis search for `hiQ|LinkedIn|public_data|legal basis|...` returned `total_count=190`, including `TALLOW-CAPABILITIES.md:677`, `tallow-complete-reference.html:769-796`, and `tallow-transfer-browser-guide.html:481-483`, `594-596`.

## Issues encountered

No blockers. The worktree is intentionally very dirty (`1521` status lines), so I did not attempt to normalize or revert anything. I wrote only this assigned report file.
