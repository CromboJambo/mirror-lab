# Google Takeout Ingestion Plan

Status: PLAN — no execution until human approves scope decisions (§6).
Source pattern: `~/projects/reference/chatgpt-export/ingest_chatgpt_export.py`
(conversation-tree parser → per-doc event files → `add-file -s <source>` → batch provenance).
Skill: `mirror-log-ingestion`.

## 1. Goal

Make personal Google source material (Takeout exports) queryable from mirror-log
with immutable provenance, so the "personal source material → derived research"
loop covers Google alongside ChatGPT and the repo corpus.

## 2. Takeout shape (what we're parsing)

Export requested at takeout.google.com arrives as one or more zips
(`takeout-<id>.zip`, possibly `...-part1.zip`...). Inside, per-service folders:

| Service | Format | Parse cost | Signal density |
|---|---|---|---|
| Mail (Gmail) | mbox files, chunked (~1MB each), subfolder per label/category | medium (stdlib `mailbox`) | HIGH but noisy; contains secrets |
| Keep | `Notes and Keep.json` + attachments dir | low (single JSON) | HIGH — curated notes |
| Contacts | `contacts.csv` | trivial | low-medium (structured, not prose) |
| Drive | raw files (+ `.gdoc`/`.gsheet` conversions) | high (mixed formats) | varies; binary-heavy |
| Photos/Videos | proprietary JSON + binaries | out of scope | n/a for text log |

## 3. Scope tiers (decision required — §6.1)

- **Tier 1 (recommended first batch): Keep only.** Single JSON, curated, low
  secret-risk, proves the pipeline end-to-end at small volume.
- **Tier 2: Mail, selective.** mbox parse per message; filter by label allowlist
  and/or date range BEFORE ingestion (see §4 volume control). Not full mailbox.
- **Tier 3: Drive text docs.** Only after Tiers 1–2 prove out; needs per-format
  extractors (md/txt direct, pdf via text layer, office docs deferred).
- **Skip:** Photos, Videos, Contacts-as-events (contacts belong in a structured
  store, not an event log; revisit if a use case appears).

## 4. Pipeline design

Drop dir: `~/projects/reference/takeout-export/` (zips land here; never committed).

`ingest_takeout_export.py <zip|dir> --service <keep|mail|drive> [--dry-run]`:

1. Extract zip(s) to a scratch subdir; locate service folder.
2. Per-service parser emits one markdown event file per unit
   (Keep: per note; Mail: per message; Drive: per doc) into `events/<service>/`.
   Event header carries stable ids: Keep `note id + revision`, Mail `Message-ID`,
   Drive file id/path — these are the dedup keys.
3. **Pre-ingest scrub pass** (§5) runs over every event file; failures are
   quarantined to `events/<service>/_quarantine/`, never ingested silently.
4. Ingest via `cargo run -q -p mirror-log -- add-file <path> -s takeout-<service>
   -m '<json meta: service, unit id, ingest_batch>'` — direct path for scrubbed
   Tier-1 content; **staging path (`add` → `review`/`approve`) for Mail** until
   the scrub regexes earn trust (§5).
5. One provenance entry per batch: `takeout-<service>:<stamp>`, kind=baseline,
   source=ingest script. Re-runs create NEW entries; nothing mutates old ones.
6. Always `--dry-run` first (writes event files, never touches mirror.db);
   inspect a sample; clean fixtures out of the live events dir (append-only log —
   no test data, per skill pitfall).

### Volume control (Mail specifically)

A full mailbox is 10⁴–10⁶ messages; mirror-log holds 7,232 events today.
Ingesting raw mail would drown search and chunking cost. Mitigations, in order:
label allowlist → date-range window → per-thread digest mode (one event per
thread summary, generated locally, marked `derived` in meta so provenance stays
honest about it being interpreted data — which then requires challenge before
any execution-gate consumption, per AGENTS.md).

## 5. Secrets & PII policy (non-negotiable)

mirror-log is append-only: ingested content is permanent and searchable forever.
AGENTS.md scope: "without leaking secrets or sensitive data." Mail in particular
carries password-reset links, 2FA backup codes, OAuth tokens in URLs, private
keys in attachments.

- Scrub regexes (minimum): `-----BEGIN .*PRIVATE KEY-----`, common API-key
  shapes (`sk-`, `ghp_`, `AKIA`, `xox[bap]-`), `token=`/`code=` query params in
  URLs, TOTP secrets, bearer literals. Quarantine-and-report on match; the
  quarantine dir is reviewed by a human, not auto-fixed.
- Scrubbing is detection, not authorization: Mail goes through mirror-log's
  staging/approval gate until scrub confidence is demonstrated on real exports.
- Everything stays local (`~/projects/reference/` + `~/.mirror-lab/mirror.db`).
  No Takeout content ever reaches a public remote; `events/` dirs are gitignored
  wherever they sit.

## 6. Open decisions (human)

1. **Tier order**: Keep-first (recommended) vs Mail-selective first?
2. **Mail filter**: which labels / what date window, if Tier 2 is approved?
3. **Digest mode**: acceptable for old mail (>N years), or raw-only?
4. **Drive**: in scope at all, or permanently out?

## 7. Relationship to the repo-consolidation swarm

Separate workstream — the swarm organizes repos; this ingests source material.
If approved, ingestion becomes its own board/card set (parser worker → scrub
verifier → ingest+provenance), reusing the same verify-before-state-change
contract: a parser's "ingested N events" is a claim until `mirror-log stats`
and a provenance readback confirm it.

## What this plan does NOT do

- No automatic Takeout requests (export creation stays a human action in-browser).
- No Photos/Videos/Contacts ingestion.
- No cloud sync of any kind — local-first, per lab convention.