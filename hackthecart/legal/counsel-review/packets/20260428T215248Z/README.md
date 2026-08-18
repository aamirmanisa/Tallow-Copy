# Counsel Review Draft Packet: 20260428T215248Z

This packet is pre-populated with current legal document SHA256 hashes, but it is **not signed**.

Promote to final launch evidence only after external counsel replaces TBD/UNSIGNED fields and approves all three files:
- terms_of_service.review.json
- privacy_policy.review.json
- scraping_legal_basis.review.json

Final signed files must be copied to:
- hackthecart/legal/counsel-review/artifacts/

Strict validation command:
powershell -ExecutionPolicy Bypass -File .\hackthecart\infra\compliance\verify_counsel_review_signoffs_strict.ps1 -Root . -ReportPath .\hackthecart\legal\launch-evidence\generated\counsel-review\latest_counsel_review_strict.json
