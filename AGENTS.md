# AGENTS.md

Project: Taiwan Construction Network — CPM schedules engineers can audit (`taiwan-construction-network`), public MIT, creator HHHuang.

## For AI agents
- Read README.md, ARCHITECTURE.md, SKILL.md (if present) before changing code.
- Bilingual zh-TW/English UI and docs; never fabricate data — label gaps `cannot_judge` (無法判讀 ≠ safe).
- No secrets/personal data in repo or chat; keys only in local env files (mode 600).
- Local-first build/test on Omarchy; run `cargo test` (Rust) and RustSec `cargo audit` on every revision.
- Confirm before commit/push, deletion, or service changes. Preserve rollback/backups.
