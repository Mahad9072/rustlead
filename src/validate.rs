//! Rigorous email validation, std only.
//! Syntax (practical RFC 5322 subset), role-based, disposable, free-provider,
//! and typo-domain detection with a suggestion (never silently rewritten).

#[derive(Debug, Clone, PartialEq)]
pub enum EmailVerdict {
    Valid,
    Invalid(&'static str), // reason code
}

#[derive(Debug, Clone, Default)]
pub struct EmailCheck {
    pub verdict: Option<EmailVerdict>,
    pub normalized: String,       // lowercased, trimmed
    pub dedupe_key: String,       // plus-tag stripped; gmail dots removed
    pub local: String,
    pub domain: String,
    pub is_role: bool,
    pub is_disposable: bool,
    pub is_free_provider: bool,
    pub typo_suggestion: Option<String>, // e.g. gmial.com -> gmail.com
    pub confidence: u8,                  // 0..=100 for the email field alone
    pub reasons: Vec<String>,
}

const ROLE_LOCALS: &[&str] = &[
    "info", "support", "sales", "admin", "contact", "hello", "team", "office",
    "help", "service", "services", "enquiries", "inquiries", "marketing",
    "hr", "jobs", "careers", "billing", "accounts", "finance", "legal",
    "privacy", "security", "abuse", "postmaster", "webmaster", "noreply",
    "no-reply", "donotreply", "newsletter", "subscribe", "unsubscribe",
    "feedback", "press", "media", "orders", "booking", "bookings",
    "reservations", "reception", "general", "mail", "email", "enquiry",
    "inquiry", "customerservice", "customer.service", "customercare",
];

const DISPOSABLE_DOMAINS: &[&str] = &[
    "mailinator.com", "guerrillamail.com", "guerrillamail.net", "10minutemail.com",
    "tempmail.com", "temp-mail.org", "throwawaymail.com", "yopmail.com",
    "sharklasers.com", "getnada.com", "nada.email", "maildrop.cc",
    "dispostable.com", "fakeinbox.com", "trashmail.com", "mailnesia.com",
    "mintemail.com", "mohmal.com", "emailondeck.com", "burnermail.io",
    "tempinbox.com", "spamgourmet.com", "mytemp.email", "tempmailo.com",
    "inboxkitten.com", "mail.tm", "1secmail.com", "1secmail.org",
    "vddaz.com", "dropmail.me", "harakirimail.com", "mailcatch.com",
];

const FREE_PROVIDERS: &[&str] = &[
    "gmail.com", "googlemail.com", "yahoo.com", "yahoo.co.uk", "ymail.com",
    "hotmail.com", "hotmail.co.uk", "outlook.com", "live.com", "msn.com",
    "icloud.com", "me.com", "aol.com", "protonmail.com", "proton.me",
    "gmx.com", "mail.com", "yandex.com", "zoho.com", "rediffmail.com",
];

/// Well-known domains used for typo detection (edit distance 1, or 2 for long names).
const KNOWN_DOMAINS: &[&str] = &[
    "gmail.com", "googlemail.com", "yahoo.com", "hotmail.com", "outlook.com",
    "icloud.com", "protonmail.com", "aol.com", "live.com", "msn.com",
    "zoho.com", "gmx.com", "mail.com", "yandex.com",
];

pub fn check_email(raw: &str) -> EmailCheck {
    let mut c = EmailCheck::default();
    let email = raw.trim().trim_matches(|ch| ch == '<' || ch == '>' || ch == '"')
        .trim().to_lowercase();
    c.normalized = email.clone();

    let invalid = |c: &mut EmailCheck, code: &'static str| {
        c.verdict = Some(EmailVerdict::Invalid(code));
        c.confidence = 0;
        c.reasons.push(code.to_string());
    };

    if email.is_empty() {
        invalid(&mut c, "email_missing");
        return c;
    }
    if email.len() > 254 {
        invalid(&mut c, "email_too_long");
        return c;
    }
    if email.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        invalid(&mut c, "email_whitespace");
        return c;
    }
    let parts: Vec<&str> = email.split('@').collect();
    if parts.len() != 2 {
        invalid(&mut c, "email_at_count");
        return c;
    }
    let (local, domain) = (parts[0], parts[1]);
    c.local = local.to_string();
    c.domain = domain.to_string();

    // --- local part rules ---
    if local.is_empty() || local.len() > 64 {
        invalid(&mut c, "email_local_length");
        return c;
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        invalid(&mut c, "email_local_dots");
        return c;
    }
    if !local.chars().all(|ch| {
        ch.is_ascii_alphanumeric()
            || matches!(ch, '.' | '_' | '-' | '+' | '%' | '!' | '#' | '$' | '\'' | '*' | '/' | '=' | '?' | '^' | '`' | '{' | '|' | '}' | '~')
    }) {
        invalid(&mut c, "email_local_chars");
        return c;
    }

    // --- domain rules ---
    if domain.is_empty() || domain.len() > 253 || !domain.contains('.') {
        invalid(&mut c, "email_domain_no_dot");
        return c;
    }
    if domain.starts_with('.') || domain.ends_with('.') || domain.contains("..") {
        invalid(&mut c, "email_domain_dots");
        return c;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    for label in &labels {
        if label.is_empty() || label.len() > 63 {
            invalid(&mut c, "email_domain_label_length");
            return c;
        }
        if label.starts_with('-') || label.ends_with('-') {
            invalid(&mut c, "email_domain_hyphen_edge");
            return c;
        }
        if !label.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-') {
            invalid(&mut c, "email_domain_chars");
            return c;
        }
    }
    let tld = labels[labels.len() - 1];
    if tld.len() < 2 || !tld.chars().all(|ch| ch.is_ascii_alphabetic()) {
        invalid(&mut c, "email_tld_invalid");
        return c;
    }
    // all-numeric domain = IP-ish / junk
    if domain.chars().all(|ch| ch.is_ascii_digit() || ch == '.') {
        invalid(&mut c, "email_domain_numeric");
        return c;
    }

    c.verdict = Some(EmailVerdict::Valid);

    // --- classification ---
    let local_base = local.split('+').next().unwrap_or(local);
    c.is_role = ROLE_LOCALS.contains(&local_base);
    c.is_disposable = DISPOSABLE_DOMAINS.contains(&domain);
    c.is_free_provider = FREE_PROVIDERS.contains(&domain);
    if c.is_role {
        c.reasons.push("role_based".into());
    }
    if c.is_disposable {
        c.reasons.push("disposable_domain".into());
    }
    if c.is_free_provider {
        c.reasons.push("free_provider".into());
    }
    if local.contains('+') {
        c.reasons.push("plus_addressing".into());
    }

    // --- typo detection: only flag, never rewrite ---
    if !KNOWN_DOMAINS.contains(&domain) {
        let mut best: Option<(&str, usize)> = None;
        for known in KNOWN_DOMAINS {
            // cheap pre-filter: typo domains share first letter + near length
            if domain.as_bytes()[0] != known.as_bytes()[0]
                || domain.len().abs_diff(known.len()) > 2 {
                continue;
            }
            let d = levenshtein(domain, known);
            let threshold = if known.len() >= 10 { 2 } else { 1 };
            if d > 0 && d <= threshold && best.map_or(true, |(_, bd)| d < bd) {
                best = Some((known, d));
            }
        }
        // transposition (gmial) is distance 2 in plain Levenshtein but 1 swap
        if best.is_none() {
            for known in KNOWN_DOMAINS {
                if domain.len() == known.len() && is_transposition(domain, known) {
                    best = Some((known, 1));
                    break;
                }
            }
        }
        if let Some((known, _)) = best {
            c.typo_suggestion = Some(known.to_string());
            c.reasons.push(format!("possible_typo_domain:{}", known));
        }
    }

    // --- dedupe key: same mailbox, different spelling ---
    let canon_domain = if domain == "googlemail.com" { "gmail.com" } else { domain };
    let mut canon_local = local_base.to_string();
    if canon_domain == "gmail.com" {
        canon_local = canon_local.replace('.', "");
    }
    c.dedupe_key = format!("{}@{}", canon_local, canon_domain);

    // --- field confidence ---
    let mut conf: i32 = 100;
    if c.is_role {
        conf -= 45;
    }
    if c.is_disposable {
        conf -= 70;
    }
    if c.typo_suggestion.is_some() {
        conf -= 55;
    }
    if c.is_free_provider {
        conf -= 10; // fine for B2C, weaker for B2B
    }
    if local.len() <= 2 {
        conf -= 10;
    }
    if local.chars().filter(|ch| ch.is_ascii_digit()).count() >= 5 {
        conf -= 15;
        c.reasons.push("many_digits_in_local".into());
    }
    c.confidence = conf.clamp(0, 100) as u8;
    c
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

fn is_transposition(a: &str, b: &str) -> bool {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len() != b.len() {
        return false;
    }
    let diff: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
    diff.len() == 2
        && diff[1] == diff[0] + 1
        && a[diff[0]] == b[diff[1]]
        && a[diff[1]] == b[diff[0]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid(e: &str) -> bool {
        check_email(e).verdict == Some(EmailVerdict::Valid)
    }

    #[test]
    fn syntax_rules() {
        assert!(valid("ali.khan+work@acme-corp.com"));
        assert!(!valid("ali@acme"));            // no dot in domain
        assert!(!valid("ali@@acme.com"));
        assert!(!valid(".ali@acme.com"));
        assert!(!valid("ali..khan@acme.com"));
        assert!(!valid("ali@acme..com"));
        assert!(!valid("ali@-acme.com"));
        assert!(!valid("ali@acme.c"));          // tld too short
        assert!(!valid("ali@acme.123"));        // numeric tld
        assert!(!valid("ali khan@acme.com"));   // space
        assert!(!valid(""));
        assert!(!valid("ali@192.168.1.1"));
    }

    #[test]
    fn role_disposable_free() {
        assert!(check_email("info@acme.com").is_role);
        assert!(check_email("support+pk@acme.com").is_role);
        assert!(!check_email("ali@acme.com").is_role);
        assert!(check_email("x@mailinator.com").is_disposable);
        assert!(check_email("ali@gmail.com").is_free_provider);
    }

    #[test]
    fn typo_detection() {
        assert_eq!(check_email("ali@gmial.com").typo_suggestion.as_deref(), Some("gmail.com"));
        assert_eq!(check_email("ali@gmal.com").typo_suggestion.as_deref(), Some("gmail.com"));
        assert_eq!(check_email("ali@hotmial.com").typo_suggestion.as_deref(), Some("hotmail.com"));
        assert_eq!(check_email("ali@gmail.com").typo_suggestion, None);
        assert_eq!(check_email("ali@acme.com").typo_suggestion, None);
    }

    #[test]
    fn dedupe_key_normalization() {
        assert_eq!(check_email("Ali.Khan+news@Gmail.com").dedupe_key, "alikhan@gmail.com");
        assert_eq!(check_email("alikhan@googlemail.com").dedupe_key, "alikhan@gmail.com");
        assert_eq!(check_email("ali+tag@acme.com").dedupe_key, "ali@acme.com");
        // dots matter outside gmail
        assert_ne!(check_email("ali.khan@acme.com").dedupe_key, "alikhan@acme.com");
    }
}
