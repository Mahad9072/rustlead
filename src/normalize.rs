//! Normalization: names, companies, phones (E.164-ish), websites/domains.

/// Collapse whitespace, trim punctuation edges.
pub fn clean_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Title-case a person name, preserving known particles and Mc/Mac-ish names
/// only lightly (accuracy > cleverness: never mangle ALL-CAPS acronyms in titles).
pub fn normalize_name(raw: &str) -> String {
    let s = clean_ws(raw.trim_matches(|c| c == '"' || c == '\''));
    s.split(' ')
        .map(|w| {
            let lower = w.to_lowercase();
            if matches!(lower.as_str(), "bin" | "bint" | "al" | "de" | "van" | "von" | "der") {
                return lower;
            }
            // hyphenated / apostrophe names: title-case each part
            lower
                .split(['-', '\''])
                .map(|part| {
                    let mut ch = part.chars();
                    match ch.next() {
                        Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

const COMPANY_SUFFIXES: &[&str] = &[
    "inc", "inc.", "incorporated", "ltd", "ltd.", "limited", "llc", "llp",
    "pvt", "pvt.", "private", "plc", "gmbh", "s.a.", "sa", "bv", "b.v.",
    "co", "co.", "company", "corp", "corp.", "corporation", "pte", "sdn",
    "bhd", "fz", "fzc", "fz-llc", "dmcc", "(pvt)", "(private)", "l.l.c",
];

/// Company display name: suffixes stripped, casing fixed, acronyms kept.
/// "ACME TECHNOLOGIES (PVT) LTD." -> "Acme Technologies"
/// "IBM Pakistan" stays "IBM Pakistan" (short all-caps token = acronym).
pub fn normalize_company(raw: &str) -> String {
    let s = clean_ws(raw.trim_matches(|c| c == '"' || c == ','));
    let mut words: Vec<&str> = s.split(' ').collect();
    // strip trailing suffixes repeatedly ("Pvt Ltd", "Private Limited")
    loop {
        match words.last() {
            Some(w) if COMPANY_SUFFIXES.contains(&w.to_lowercase().as_str()) && words.len() > 1 => {
                words.pop();
            }
            _ => break,
        }
    }
    words
        .iter()
        .map(|w| {
            let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
            if bare.len() <= 3
                && bare.len() >= 2
                && bare.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            {
                return w.to_string(); // acronym: IBM, TCS, PSO
            }
            if w.chars().any(|c| c.is_ascii_digit()) {
                return w.to_string();
            }
            let lower = w.to_lowercase();
            let mut ch = lower.chars();
            match ch.next() {
                Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Lowercase key form of a company for fuzzy matching.
pub fn company_key(raw: &str) -> String {
    normalize_company(raw)
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Extract registrable-ish domain from website/email-ish input.
/// "https://www.Acme.com/about?x=1" -> "acme.com"
pub fn extract_domain(raw: &str) -> String {
    let mut s = raw.trim().to_lowercase();
    if let Some(pos) = s.find("://") {
        s = s[pos + 3..].to_string();
    }
    if let Some(pos) = s.find('@') {
        s = s[pos + 1..].to_string();
    }
    let host = s.split(['/', '?', '#', ':']).next().unwrap_or("").trim();
    let host = host.strip_prefix("www.").unwrap_or(host);
    host.trim_matches('.').to_string()
}

/// Guess company display name from domain: "acme-tech.com" -> "Acme Tech"
pub fn company_from_domain(domain: &str) -> String {
    let stem = domain.split('.').next().unwrap_or("");
    if stem.is_empty() {
        return String::new();
    }
    normalize_company(&stem.replace(['-', '_'], " "))
}

#[derive(Debug, Clone, Default)]
pub struct PhoneCheck {
    pub e164: String,        // +<country><number> or empty
    pub country: Option<&'static str>,
    pub valid: bool,
    pub confidence: u8,
    pub reasons: Vec<String>,
}

/// (calling code, ISO, national significant number length range)
const COUNTRIES: &[(&str, &str, usize, usize)] = &[
    ("92", "PK", 10, 10),
    ("91", "IN", 10, 10),
    ("880", "BD", 10, 10),
    ("971", "AE", 9, 9),
    ("966", "SA", 9, 9),
    ("974", "QA", 8, 8),
    ("965", "KW", 8, 8),
    ("44", "GB", 10, 10),
    ("49", "DE", 10, 11),
    ("33", "FR", 9, 9),
    ("61", "AU", 9, 9),
    ("65", "SG", 8, 8),
    ("60", "MY", 9, 10),
    ("62", "ID", 9, 12),
    ("86", "CN", 11, 11),
    ("81", "JP", 10, 10),
    ("82", "KR", 10, 10),
    ("27", "ZA", 9, 9),
    ("234", "NG", 10, 10),
    ("254", "KE", 9, 9),
    ("90", "TR", 10, 10),
    ("1", "US", 10, 10),
];

/// Normalize a phone to E.164-ish. `hint_country` (ISO, e.g. "PK") disambiguates
/// local formats like 0332-3171831. Never invents digits: ambiguous = invalid.
pub fn normalize_phone(raw: &str, hint_country: Option<&str>) -> PhoneCheck {
    let mut out = PhoneCheck::default();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        out.reasons.push("phone_missing".into());
        return out;
    }
    // strip extension
    let main = trimmed
        .split(|c| c == 'x' || c == 'X')
        .next()
        .unwrap_or(trimmed);
    let has_plus = main.trim_start().starts_with('+');
    let digits: String = main.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 7 || digits.len() > 15 {
        out.reasons.push("phone_length_invalid".into());
        return out;
    }
    // repeated-digit junk: 0000000000, 1111111111
    if digits.chars().all(|c| c == digits.chars().next().unwrap()) {
        out.reasons.push("phone_repeated_digits".into());
        return out;
    }

    let intl_digits: String = if has_plus {
        digits.clone()
    } else if let Some(rest) = digits.strip_prefix("00") {
        rest.to_string()
    } else if let Some(hint) = hint_country {
        // local format with trunk 0, or bare national number
        match COUNTRIES.iter().find(|(_, iso, _, _)| *iso == hint) {
            Some((code, _, min, max)) => {
                let national = digits.strip_prefix('0').unwrap_or(&digits);
                if national.len() >= *min && national.len() <= *max {
                    format!("{}{}", code, national)
                } else if digits.starts_with(code)
                    && digits.len() - code.len() >= *min
                    && digits.len() - code.len() <= *max
                {
                    digits.clone()
                } else {
                    out.reasons.push("phone_length_for_country".into());
                    return out;
                }
            }
            None => {
                out.reasons.push("phone_no_country_hint".into());
                return out;
            }
        }
    } else {
        out.reasons.push("phone_no_country_hint".into());
        return out;
    };

    // match longest calling code first
    let mut codes: Vec<_> = COUNTRIES.iter().collect();
    codes.sort_by_key(|(code, _, _, _)| std::cmp::Reverse(code.len()));
    for (code, iso, min, max) in codes {
        if let Some(national) = intl_digits.strip_prefix(code) {
            if national.len() >= *min && national.len() <= *max {
                out.e164 = format!("+{}", intl_digits);
                out.country = Some(iso);
                out.valid = true;
                out.confidence = if has_plus { 95 } else { 85 };
                return out;
            }
        }
    }
    out.reasons.push("phone_unknown_country_or_length".into());
    out
}

pub fn country_hint(country_field: &str) -> Option<&'static str> {
    let c = country_field.trim().to_lowercase();
    let iso = match c.as_str() {
        "pakistan" | "pk" => "PK",
        "india" | "in" => "IN",
        "bangladesh" | "bd" => "BD",
        "uae" | "united arab emirates" | "ae" => "AE",
        "saudi arabia" | "sa" => "SA",
        "qatar" | "qa" => "QA",
        "kuwait" | "kw" => "KW",
        "uk" | "united kingdom" | "gb" | "england" => "GB",
        "germany" | "de" => "DE",
        "france" | "fr" => "FR",
        "australia" | "au" => "AU",
        "singapore" | "sg" => "SG",
        "malaysia" | "my" => "MY",
        "indonesia" | "id" => "ID",
        "china" | "cn" => "CN",
        "japan" | "jp" => "JP",
        "south korea" | "korea" | "kr" => "KR",
        "south africa" | "za" => "ZA",
        "nigeria" | "ng" => "NG",
        "kenya" | "ke" => "KE",
        "turkey" | "turkiye" | "tr" => "TR",
        "usa" | "us" | "united states" | "united states of america" | "canada" | "ca" => "US",
        _ => return None,
    };
    COUNTRIES.iter().find(|(_, i, _, _)| *i == iso).map(|(_, i, _, _)| *i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(normalize_name("  ALI   KHAN "), "Ali Khan");
        assert_eq!(normalize_name("maryam bint ahmed"), "Maryam bint Ahmed");
        assert_eq!(normalize_name("ABDUL-REHMAN"), "Abdul-Rehman");
    }

    #[test]
    fn companies() {
        assert_eq!(normalize_company("ACME TECHNOLOGIES (PVT) LTD."), "Acme Technologies");
        assert_eq!(normalize_company("Globex Inc."), "Globex");
        assert_eq!(normalize_company("IBM Pakistan"), "IBM Pakistan");
        assert_eq!(company_key("Acme Technologies Pvt Ltd"), "acme technologies");
        assert_eq!(company_key("ACME TECHNOLOGIES"), "acme technologies");
    }

    #[test]
    fn domains() {
        assert_eq!(extract_domain("https://www.Acme.com/about?x=1"), "acme.com");
        assert_eq!(extract_domain("acme.com"), "acme.com");
        assert_eq!(company_from_domain("acme-tech.com"), "Acme Tech");
    }

    #[test]
    fn phones_pk() {
        let p = normalize_phone("0332-3171831", Some("PK"));
        assert!(p.valid);
        assert_eq!(p.e164, "+923323171831");
        assert_eq!(p.country, Some("PK"));
        assert_eq!(normalize_phone("+92 332 3171831", None).e164, "+923323171831");
        assert_eq!(normalize_phone("00923323171831", None).e164, "+923323171831");
        assert_eq!(normalize_phone("923323171831", Some("PK")).e164, "+923323171831");
    }

    #[test]
    fn phones_intl_and_invalid() {
        assert_eq!(normalize_phone("+1 (415) 555-0132", None).country, Some("US"));
        assert_eq!(normalize_phone("+44 20 7946 0958", None).country, Some("GB"));
        assert!(!normalize_phone("12345", Some("PK")).valid);
        assert!(!normalize_phone("0000000000", Some("PK")).valid);
        assert!(!normalize_phone("03323171831", None).valid); // no hint, no plus
        assert!(!normalize_phone("", Some("PK")).valid);
    }
}
