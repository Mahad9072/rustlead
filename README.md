# RustLead 🦀

**Lead-data pipeline in Rust — ingest → clean → validate → dedupe → enrich → export. From scratch, zero dependencies, streaming + parallel.**

A lead list is only worth money if the emails land and nobody is in it twice.
RustLead takes the messy CSV/JSONL exports that scraping tools and CRMs produce
and turns them into a clean, deduplicated, scored list — with a reason code on
every record explaining exactly what was fixed, flagged, or dropped.

Built by [Mahad Imran](https://mahad9072.github.io/), final-year BS Artificial
Intelligence, SZABIST Hyderabad. Same lane as
[RustRAG](https://github.com/Mahad9072): Rust systems, from-scratch core,
honest benchmarks.

## What it does

| Stage | Details |
|---|---|
| **Ingest** | CSV (quoted fields) or JSONL, streamed in 8k-row chunks — the file is never loaded fully into memory. Column aliases auto-mapped (`Work Email`, `Job Title`, `First Name`+`Last Name`, …). |
| **Validate** | Rigorous email syntax (local/domain/TLD rules), role-based detection (`info@`, `support@`, 40+ locals), disposable-domain list (30+), free-provider classification, **typo-domain detection** (`gmial.com` → suggestion `gmail.com`, flagged, never silently rewritten). |
| **Normalize** | Name/company/title casing (acronyms like IBM/CEO preserved), company suffix stripping (`Pvt Ltd`, `Inc.`, `LLC`…), phone → E.164-ish with country detection (22 countries, trunk-0 and `00` handling; ambiguous numbers are dropped, never invented). |
| **Dedupe (fuzzy)** | Canonical email key (plus-tags stripped, Gmail dots removed, googlemail→gmail), name+company, name+domain, initial+last-name+company+title (`A. Khan` = `Ali Khan`), phone+first-name. |
| **Enrich** | Domain extraction, website/company guessed from business domain (flagged as guessed), email type, **completeness score** and **confidence score** per record with machine-readable reasons. |
| **Export** | Clean CSV + optional JSONL + stats report JSON (dashboard-ready). |

Processing is parallel across cores (`std::thread::scope`); dedupe/write stay
sequential so output order matches input order. Only dedupe keys live in memory.

## Accuracy (measured, not claimed)

`rustlead eval` runs a labeled synthetic ground-truth set: 160 people each with
a duplicate variant (plus-addressing, Gmail dots, initial-name, same-phone,
casing/suffix variants), 8 hard negatives (namesakes, similar names at one
company), and 25 should-drop records (bad syntax, role, disposable, typo).

```
Accuracy eval — labeled synthetic ground truth (353 records)
Validation drop decisions: precision 1.000  recall 1.000  F1 1.000  (TP 25 FP 0 FN 0 TN 328)
Dedupe pair decisions:     precision 1.000  recall 1.000  F1 1.000  (TP 160 FP 0 FN 0)
```

**Honest caveat:** this set is synthetic and constructed around the failure
modes the engine targets, so 1.000 here does **not** mean 100% on real-world
data. It is a regression guard: any change that breaks a known case fails the
test suite. Real lists will have cases it misses (nicknames, name typos,
company renames) — see Roadmap.

## Benchmarks (measured on the build VM, 4 cores, release build)

Synthetic messy data (`rustlead bench`, includes validation, fuzzy dedupe,
enrichment, CSV write):

| Rows | Time | Throughput | Kept | Duplicates removed |
|---|---|---|---|---|
| 100,000 | 0.90 s | **111,111 rows/sec** | 62,518 | 28,272 |
| 1,000,000 | 10.1 s | **99,059 rows/sec** | 152,208 | 755,461 |

Note: the synthetic generator reuses a small name/company pool, so the 1M run
is duplicate-heavy (real lists dedupe less). Generation time is excluded;
pipeline time only. Your laptop numbers will differ — run `rustlead bench`
to measure.

## Quick start

Requires Rust (`rustup`): https://rustup.rs

```bash
git clone <this-repo> && cd rustlead
cargo build --release

# See it work on synthetic messy data (no real data needed):
./target/release/rustlead demo --rows 5000
# -> demo-messy.csv, demo-clean.csv, demo-clean.jsonl, demo-report.json

# Clean your own list:
./target/release/rustlead clean leads.csv --out clean.csv --jsonl clean.jsonl --report report.json

# Try the tiny example:
./target/release/rustlead clean examples/messy-sample.csv --out clean.csv

# Accuracy + speed:
./target/release/rustlead eval
./target/release/rustlead bench --rows 1000000
```

On Windows the binary is `target\release\rustlead.exe`.

### Options

```
--keep-role         keep role-based emails (info@, support@, ...)
--keep-disposable   keep disposable-domain emails
--drop-typo         drop likely typo domains instead of flagging them
--no-fuzzy          dedupe by canonical email only
--threads <n>       worker threads (default: all cores)
```

### Output columns

`name,email,company,title,phone,website,domain,city,country,linkedin,email_type,completeness_score,confidence_score,reasons`

Example reasons: `plus_addressing`, `free_provider`,
`possible_typo_domain:gmail.com`, `company_guessed_from_domain`,
`phone_length_for_country`.

## Architecture

```
src/
  lead.rs       record type, CSV/JSONL parse+write, column-alias mapping
  validate.rs   email syntax, role/disposable/free lists, typo detection
  normalize.rs  names, companies, domains, E.164-ish phones + country table
  pipeline.rs   clean/enrich per record, fuzzy dedupe keys, streaming driver
  gen.rs        deterministic synthetic messy-lead generator
  eval.rs       labeled ground-truth accuracy evaluation
  main.rs       CLI: clean / demo / gen / bench / eval
tests/
  integration.rs  end-to-end CSV + JSONL + synthetic pipeline
```

Zero external crates — CSV/JSON parsing, Levenshtein, threading, everything
is `std` only. 20 tests (17 unit + 3 integration), all passing:
`cargo test --release`.

## Roadmap

- [ ] Dashboard (single HTML file, reads `report.json` + clean JSONL)
- [ ] Nickname/typo-tolerant name matching (blocking + edit distance)
- [ ] MX-record deliverability checks (DNS) as an opt-in stage
- [ ] Live scraping adapters (respecting site ToS/robots — not in v1)
- [ ] CRM exporters (HubSpot/Sheets-shaped CSV), enrichment API hooks
- [ ] Incremental dedupe against an existing master list

## License

MIT

## Dashboard screenshots

![RustLead dashboard](screenshots/dashboard-1.png)

![RustLead pipeline stages](screenshots/dashboard-2.png)

![RustLead results](screenshots/dashboard-3.png)
