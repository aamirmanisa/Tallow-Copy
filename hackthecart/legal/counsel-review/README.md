# Counsel Review Evidence Workflow

This folder gates launch on signed legal-counsel review for:
- `hackthecart/legal/TERMS_OF_SERVICE.md`
- `hackthecart/legal/PRIVACY_POLICY.md`
- `hackthecart/legal/SCRAPING_LEGAL_BASIS.md`

## Required signed artifacts

Place these files under `hackthecart/legal/counsel-review/artifacts/`:
- `terms_of_service.review.json`
- `privacy_policy.review.json`
- `scraping_legal_basis.review.json`

Copy each file from the matching template in `templates/`, then fill all fields.

## Signing + hash steps

1. Compute document hash (PowerShell):

```powershell
(Get-FileHash -Algorithm SHA256 .\hackthecart\legal\TERMS_OF_SERVICE.md).Hash.ToLower()
```

2. Set `target_document.sha256` to that value.
3. Set `signature.signature_text` to the signed value from counsel.
4. Compute signature text hash:

```powershell
$sig = "Counsel Signed Value"
$bytes = [System.Text.Encoding]::UTF8.GetBytes($sig)
$hash = [System.Security.Cryptography.SHA256]::Create().ComputeHash($bytes)
([BitConverter]::ToString($hash)).Replace("-", "").ToLower()
```

5. Set `signature.signature_hash_sha256` to that value.
6. Set `review.status` to `approved`, `review.open_issues` to `false`, and `attestation.accepted` to `true`.

## Validation command (strict)

```powershell
powershell -ExecutionPolicy Bypass -File .\hackthecart\infra\compliance\verify_counsel_review_signoffs_strict.ps1 -Root .
```

Validation fails unless all required signed artifacts exist, are fully populated, and match the current legal document hashes.

## Optional draft bootstrap (not launch-valid)

Use this to generate a draft packet with current document hashes before sending to external counsel:

```powershell
powershell -ExecutionPolicy Bypass -File .\hackthecart\legal\counsel-review\scripts\bootstrap_counsel_review_drafts.ps1 -Root .
```

The generated files are intentionally marked `TBD` / `UNSIGNED` and will fail strict validation until counsel signs.

## Machine-readable strict report

Write strict gate output to launch evidence:

```powershell
powershell -ExecutionPolicy Bypass -File .\hackthecart\infra\compliance\verify_counsel_review_signoffs_strict.ps1 -Root . -ReportPath .\hackthecart\legal\launch-evidence\generated\counsel-review\latest_counsel_review_strict.json
```
