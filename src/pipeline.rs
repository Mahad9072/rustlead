//! Pipeline core: clean -> validate -> enrich one record; streaming driver
//! with chunked parallel processing (std threads) and global dedupe.

use crate::lead::{lead_from_pairs, parse_csv_line, parse_json_object, Lead, OUTPUT_HEADER};
use crate::normalize::*;
use crate::validate::{check_email, EmailVerdict};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct Options {
    pub drop_role: bool,
    pub drop_disposable: bool,
    pub drop_typo_domain: bool,
    pub fuzzy_dedupe: bool,
    pub threads: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            drop_role: true,
            drop_disposable: true,
            drop_typo_domain: false, // flag + low confidence; seller decides
            fuzzy_dedupe: true,
            threads: 0, // 0 = available_parallelism
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Keep(Box<Lead>),
    Drop(&'static str),
}

const TITLE_ACRONYMS: &[&str] = &[
    "CEO", "CTO", "CFO", "COO", "CMO", "VP", "SVP", "EVP", "HR", "IT", "AI",
    "ML", "QA", "UX", "UI", "SEO", "CRM", "B2B", "B2C", "GM", "MD",
];

fn normalize_title(raw: &str) -> String {
    clean_ws(raw)
        .split(' ')
        .map(|w| {
            let up = w.to_uppercase();
            if TITLE_ACRONYMS.contains(&up.trim_matches(|c: char| !c.is_alphanumeric())) {
                up
            } else {
                let lower = w.to_lowercase();
                let mut ch = lower.chars();
                match ch.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Clean + validate + enrich a single raw lead. Pure function: parallel-safe.
pub fn process_record(raw: Lead, opts: &Options) -> Outcome {
    let mut lead = raw;
    let mut reasons: Vec<String> = Vec::new();

    // --- email: the identity field ---
    let email = check_email(&lead.email);
    if let Some(EmailVerdict::Invalid(code)) = email.verdict {
        return Outcome::Drop(code);
    }
    if email.is_role && opts.drop_role {
        return Outcome::Drop("role_based");
    }
    if email.is_disposable && opts.drop_disposable {
        return Outcome::Drop("disposable_domain");
    }
    if email.typo_suggestion.is_some() && opts.drop_typo_domain {
        return Outcome::Drop("possible_typo_domain");
    }
    lead.email = email.normalized.clone();
    lead.email_key = email.dedupe_key.clone();
    reasons.extend(email.reasons.iter().cloned());

    // --- name / company / title casing ---
    lead.name = normalize_name(&lead.name);
    lead.company = normalize_company(&lead.company);
    lead.title = normalize_title(&lead.title);
    lead.city = normalize_name(&lead.city);
    lead.country = clean_ws(&lead.country);
    lead.linkedin = lead.linkedin.trim().to_lowercase();

    // --- domain + company enrichment ---
    let website_domain = extract_domain(&lead.website);
    lead.domain = if !email.is_free_provider {
        email.domain.clone()
    } else if !website_domain.is_empty() {
        website_domain.clone()
    } else {
        email.domain.clone()
    };
    if lead.website.is_empty() && !email.is_free_provider && email.typo_suggestion.is_none() {
        lead.website = email.domain.clone();
        reasons.push("website_from_email_domain".into());
    } else if !website_domain.is_empty() {
        lead.website = website_domain;
    }
    if lead.company.is_empty() && !email.is_free_provider && email.typo_suggestion.is_none() {
        lead.company = company_from_domain(&email.domain);
        if !lead.company.is_empty() {
            reasons.push("company_guessed_from_domain".into());
        }
    }

    lead.email_type = if email.is_disposable {
        "disposable".into()
    } else if email.is_role {
        "role".into()
    } else if email.is_free_provider {
        "free".into()
    } else {
        "business".into()
    };

    // --- phone ---
    let hint = country_hint(&lead.country);
    let phone = normalize_phone(&lead.phone, hint);
    if phone.valid {
        lead.phone = phone.e164.clone();
        if lead.country.is_empty() {
            if let Some(iso) = phone.country {
                lead.country = iso.to_string();
                reasons.push("country_from_phone".into());
            }
        }
    } else if !lead.phone.trim().is_empty() {
        reasons.extend(phone.reasons.iter().cloned());
        lead.phone = String::new(); // never ship a broken phone as if real
    }

    // --- completeness (how much do we know) ---
    let mut completeness = 0u32;
    if !lead.name.is_empty() { completeness += 20; }
    if !lead.email.is_empty() { completeness += 25; }
    if !lead.company.is_empty() { completeness += 20; }
    if !lead.title.is_empty() { completeness += 10; }
    if !lead.phone.is_empty() { completeness += 15; }
    if !lead.linkedin.is_empty() { completeness += 5; }
    if !lead.city.is_empty() || !lead.country.is_empty() { completeness += 5; }
    lead.completeness = completeness.min(100) as u8;

    // --- confidence (how much do we trust it) ---
    let mut conf = email.confidence as f32 * 0.55;
    conf += if !lead.name.is_empty() { 15.0 } else { 0.0 };
    conf += if !lead.company.is_empty() {
        if reasons.iter().any(|r| r == "company_guessed_from_domain") { 6.0 } else { 15.0 }
    } else {
        0.0
    };
    conf += if phone.valid { phone.confidence as f32 * 0.15 } else { 0.0 };
    lead.confidence = conf.round().clamp(0.0, 100.0) as u8;
    lead.reasons = reasons;

    Outcome::Keep(Box::new(lead))
}

/// All dedupe keys for a kept lead. Any key collision = duplicate.
/// 1. canonical email (plus-tag / gmail dots / googlemail)
/// 2. normalized name + company key        (fuzzy: casing/suffix variants)
/// 3. normalized name + email domain       (fuzzy: company missing/renamed)
/// 4. first-initial + last name + company + title (fuzzy: "A. Khan" vs "Ali Khan",
///    title required so Ahmed Khan != Ali Khan at the same company)
/// 5. phone + first name                   (same person, different email)
pub fn dedupe_keys(lead: &Lead, fuzzy: bool) -> Vec<String> {
    let key = if lead.email_key.is_empty() {
        check_email(&lead.email).dedupe_key
    } else {
        lead.email_key.clone()
    };
    let mut keys = vec![format!("e:{}", key)];
    if !fuzzy {
        return keys;
    }
    let name_key = lead.name.to_lowercase();
    let comp_key = company_key(&lead.company);
    if !name_key.is_empty() && !comp_key.is_empty() {
        keys.push(format!("nc:{}|{}", name_key, comp_key));
    }
    if !name_key.is_empty() && !lead.domain.is_empty() && lead.email_type == "business" {
        keys.push(format!("nd:{}|{}", name_key, lead.domain));
    }
    let parts: Vec<&str> = name_key.split_whitespace().collect();
    if parts.len() >= 2 && !comp_key.is_empty() && !lead.title.is_empty() {
        let initial = parts[0].chars().next().unwrap_or('?');
        let last = parts[parts.len() - 1];
        keys.push(format!(
            "init:{}.{}|{}|{}",
            initial,
            last,
            comp_key,
            lead.title.to_lowercase()
        ));
    }
    if !lead.phone.is_empty() && !parts.is_empty() {
        keys.push(format!("ph:{}|{}", lead.phone, parts[0]));
    }
    keys
}

#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub input_rows: u64,
    pub kept: u64,
    pub duplicates: u64,
    pub dropped_invalid_email: u64,
    pub dropped_role: u64,
    pub dropped_disposable: u64,
    pub dropped_typo: u64,
    pub dropped_other: u64,
    pub business_emails: u64,
    pub free_emails: u64,
    pub with_phone: u64,
    pub avg_completeness: f64,
    pub avg_confidence: f64,
    pub elapsed_ms: u128,
}

impl Stats {
    pub fn rows_per_sec(&self) -> f64 {
        if self.elapsed_ms == 0 {
            return 0.0;
        }
        self.input_rows as f64 / (self.elapsed_ms as f64 / 1000.0)
    }
    pub fn to_json(&self) -> String {
        format!(
            "{{\n  \"input_rows\": {},\n  \"kept\": {},\n  \"duplicates_removed\": {},\n  \"dropped\": {{\"invalid_email\": {}, \"role_based\": {}, \"disposable\": {}, \"typo_domain\": {}, \"other\": {}}},\n  \"business_emails\": {},\n  \"free_emails\": {},\n  \"with_phone\": {},\n  \"avg_completeness\": {:.1},\n  \"avg_confidence\": {:.1},\n  \"elapsed_ms\": {},\n  \"rows_per_sec\": {:.0}\n}}",
            self.input_rows, self.kept, self.duplicates,
            self.dropped_invalid_email, self.dropped_role, self.dropped_disposable,
            self.dropped_typo, self.dropped_other,
            self.business_emails, self.free_emails, self.with_phone,
            self.avg_completeness, self.avg_confidence,
            self.elapsed_ms, self.rows_per_sec()
        )
    }
}

const CHUNK: usize = 8192;

/// Stream `input` (CSV with header, or JSONL) -> clean CSV (+ optional JSONL).
/// Records are cleaned/enriched in parallel per chunk; dedupe + write stay
/// sequential to preserve input order. Only dedupe keys live in memory.
pub fn run_pipeline(
    input: &str,
    out_csv: Option<&str>,
    out_jsonl: Option<&str>,
    opts: &Options,
) -> Result<Stats, String> {
    let start = Instant::now();
    let file = File::open(input).map_err(|e| format!("cannot open {}: {}", input, e))?;
    let mut reader = BufReader::with_capacity(1 << 16, file);
    let is_jsonl = input.to_lowercase().ends_with(".jsonl")
        || input.to_lowercase().ends_with(".ndjson");

    let mut csv_out = match out_csv {
        Some(p) => {
            let mut w = BufWriter::with_capacity(1 << 16,
                File::create(p).map_err(|e| format!("cannot create {}: {}", p, e))?);
            writeln!(w, "{}", OUTPUT_HEADER).map_err(|e| e.to_string())?;
            Some(w)
        }
        None => None,
    };
    let mut jsonl_out = match out_jsonl {
        Some(p) => Some(BufWriter::with_capacity(1 << 16,
            File::create(p).map_err(|e| format!("cannot create {}: {}", p, e))?)),
        None => None,
    };

    let threads = if opts.threads > 0 {
        opts.threads
    } else {
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
    };

    let mut stats = Stats::default();
    let mut seen: HashSet<String> = HashSet::new();
    let mut sum_completeness = 0u64;
    let mut sum_confidence = 0u64;

    let mut header: Vec<String> = Vec::new();
    let mut line = String::new();
    if !is_jsonl {
        if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            return Err("empty input".into());
        }
        header = parse_csv_line(line.trim_end());
    }

    loop {
        // --- read one chunk of raw leads (streaming) ---
        let mut chunk: Vec<Lead> = Vec::with_capacity(CHUNK);
        while chunk.len() < CHUNK {
            line.clear();
            let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lead = if is_jsonl {
                lead_from_pairs(&parse_json_object(trimmed))
            } else {
                let fields = parse_csv_line(trimmed);
                let pairs: Vec<(String, String)> = header
                    .iter()
                    .cloned()
                    .zip(fields.into_iter().chain(std::iter::repeat(String::new())))
                    .collect();
                lead_from_pairs(&pairs)
            };
            chunk.push(lead);
        }
        if chunk.is_empty() {
            break;
        }
        stats.input_rows += chunk.len() as u64;

        // --- parallel clean/enrich ---
        let outcomes: Vec<Outcome> = if threads <= 1 || chunk.len() < 1024 {
            chunk.into_iter().map(|l| process_record(l, opts)).collect()
        } else {
            let per = chunk.len().div_ceil(threads);
            let mut slices: Vec<Vec<Lead>> = Vec::new();
            let mut rest = chunk;
            while !rest.is_empty() {
                let take = per.min(rest.len());
                slices.push(rest.drain(..take).collect());
            }
            std::thread::scope(|scope| {
                let handles: Vec<_> = slices
                    .into_iter()
                    .map(|slice| {
                        scope.spawn(move || {
                            slice.into_iter().map(|l| process_record(l, opts)).collect::<Vec<_>>()
                        })
                    })
                    .collect();
                let mut all = Vec::new();
                for h in handles {
                    all.extend(h.join().expect("worker thread panicked"));
                }
                all
            })
        };

        // --- sequential dedupe + write (stable order) ---
        for outcome in outcomes {
            match outcome {
                Outcome::Drop(code) => match code {
                    "role_based" => stats.dropped_role += 1,
                    "disposable_domain" => stats.dropped_disposable += 1,
                    "possible_typo_domain" => stats.dropped_typo += 1,
                    c if c.starts_with("email_") => stats.dropped_invalid_email += 1,
                    _ => stats.dropped_other += 1,
                },
                Outcome::Keep(lead) => {
                    let keys = dedupe_keys(&lead, opts.fuzzy_dedupe);
                    if keys.iter().any(|k| seen.contains(k)) {
                        stats.duplicates += 1;
                        continue;
                    }
                    for k in keys {
                        seen.insert(k);
                    }
                    stats.kept += 1;
                    if lead.email_type == "business" {
                        stats.business_emails += 1;
                    } else if lead.email_type == "free" {
                        stats.free_emails += 1;
                    }
                    if !lead.phone.is_empty() {
                        stats.with_phone += 1;
                    }
                    sum_completeness += lead.completeness as u64;
                    sum_confidence += lead.confidence as u64;
                    if let Some(w) = csv_out.as_mut() {
                        writeln!(w, "{}", lead.to_csv_row()).map_err(|e| e.to_string())?;
                    }
                    if let Some(w) = jsonl_out.as_mut() {
                        writeln!(w, "{}", lead.to_json_line()).map_err(|e| e.to_string())?;
                    }
                }
            }
        }
    }

    if let Some(w) = csv_out.as_mut() {
        w.flush().map_err(|e| e.to_string())?;
    }
    if let Some(w) = jsonl_out.as_mut() {
        w.flush().map_err(|e| e.to_string())?;
    }
    if stats.kept > 0 {
        stats.avg_completeness = sum_completeness as f64 / stats.kept as f64;
        stats.avg_confidence = sum_confidence as f64 / stats.kept as f64;
    }
    stats.elapsed_ms = start.elapsed().as_millis();
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lead(name: &str, email: &str, company: &str) -> Lead {
        Lead {
            name: name.into(),
            email: email.into(),
            company: company.into(),
            ..Default::default()
        }
    }

    #[test]
    fn keeps_and_enriches_business_lead() {
        let out = process_record(
            Lead {
                name: "  ALI KHAN ".into(),
                email: "Ali.Khan@ACME.com".into(),
                phone: "0332-3171831".into(),
                country: "Pakistan".into(),
                title: "chief executive officer".into(),
                ..Default::default()
            },
            &Options::default(),
        );
        match out {
            Outcome::Keep(l) => {
                assert_eq!(l.name, "Ali Khan");
                assert_eq!(l.email, "ali.khan@acme.com");
                assert_eq!(l.company, "Acme"); // guessed from domain
                assert_eq!(l.phone, "+923323171831");
                assert_eq!(l.email_type, "business");
                assert!(l.confidence > 70);
            }
            Outcome::Drop(c) => panic!("dropped: {}", c),
        }
    }

    #[test]
    fn drops_role_disposable_invalid() {
        let o = Options::default();
        assert_eq!(process_record(lead("X", "info@acme.com", "Acme"), &o), Outcome::Drop("role_based"));
        assert_eq!(process_record(lead("X", "x@mailinator.com", ""), &o), Outcome::Drop("disposable_domain"));
        assert!(matches!(process_record(lead("X", "not-an-email", ""), &o), Outcome::Drop(_)));
    }

    #[test]
    fn fuzzy_keys_catch_variants() {
        let a = match process_record(lead("Ali Khan", "ali@acme.com", "Acme Technologies Pvt Ltd"), &Options::default()) {
            Outcome::Keep(l) => *l,
            _ => panic!(),
        };
        let b = match process_record(lead("ALI KHAN", "a.khan@acme.com", "ACME TECHNOLOGIES"), &Options::default()) {
            Outcome::Keep(l) => *l,
            _ => panic!(),
        };
        let ka: HashSet<_> = dedupe_keys(&a, true).into_iter().collect();
        assert!(dedupe_keys(&b, true).iter().any(|k| ka.contains(k)));
    }
}
