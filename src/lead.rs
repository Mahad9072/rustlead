//! Core lead record + CSV / JSONL (de)serialization, std only.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lead {
    pub name: String,
    pub email: String,
    pub company: String,
    pub title: String,
    pub phone: String,
    pub website: String,
    pub city: String,
    pub country: String,
    pub linkedin: String,
    // enriched
    pub domain: String,
    pub email_type: String,
    pub completeness: u8, // 0..=100
    pub confidence: u8,   // 0..=100, trust in this record
    pub reasons: Vec<String>, // machine-readable quality notes
    pub email_key: String,    // canonical dedupe key (internal)
}

pub const OUTPUT_HEADER: &str =
    "name,email,company,title,phone,website,domain,city,country,linkedin,email_type,completeness_score,confidence_score,reasons";

impl Lead {
    pub fn to_csv_row(&self) -> String {
        let fields = [
            self.name.as_str(),
            self.email.as_str(),
            self.company.as_str(),
            self.title.as_str(),
            self.phone.as_str(),
            self.website.as_str(),
            self.domain.as_str(),
            self.city.as_str(),
            self.country.as_str(),
            self.linkedin.as_str(),
            self.email_type.as_str(),
        ];
        let mut out = String::with_capacity(160);
        for (i, f) in fields.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&csv_escape(f));
        }
        out.push(',');
        out.push_str(&self.completeness.to_string());
        out.push(',');
        out.push_str(&self.confidence.to_string());
        out.push(',');
        out.push_str(&csv_escape(&self.reasons.join(";")));
        out
    }

    pub fn to_json_line(&self) -> String {
        format!(
            "{{\"name\":{},\"email\":{},\"company\":{},\"title\":{},\"phone\":{},\"website\":{},\"domain\":{},\"city\":{},\"country\":{},\"linkedin\":{},\"email_type\":{},\"completeness_score\":{},\"confidence_score\":{},\"reasons\":[{}]}}",
            json_str(&self.name),
            json_str(&self.email),
            json_str(&self.company),
            json_str(&self.title),
            json_str(&self.phone),
            json_str(&self.website),
            json_str(&self.domain),
            json_str(&self.city),
            json_str(&self.country),
            json_str(&self.linkedin),
            json_str(&self.email_type),
            self.completeness,
            self.confidence,
            self.reasons.iter().map(|r| json_str(r)).collect::<Vec<_>>().join(",")
        )
    }
}

pub fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Parse one CSV line (RFC-4180-ish: quoted fields, doubled quotes).
/// Embedded newlines inside quotes are not supported (lead exports don't do that).
pub fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else {
            match c {
                '"' if cur.is_empty() => in_quotes = true,
                ',' => {
                    fields.push(std::mem::take(&mut cur));
                }
                '\r' => {}
                _ => cur.push(c),
            }
        }
    }
    fields.push(cur);
    fields
}

pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Minimal flat-object JSON parser for JSONL input: {"k":"v", ...}.
/// Non-string values are captured as their raw text. Nested objects are skipped.
pub fn parse_json_object(line: &str) -> Vec<(String, String)> {
    let b: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    let mut pairs = Vec::new();
    let skip_ws = |i: &mut usize| {
        while *i < b.len() && b[*i].is_whitespace() {
            *i += 1;
        }
    };
    let parse_string = |i: &mut usize| -> Option<String> {
        if *i >= b.len() || b[*i] != '"' {
            return None;
        }
        *i += 1;
        let mut s = String::new();
        while *i < b.len() {
            match b[*i] {
                '"' => {
                    *i += 1;
                    return Some(s);
                }
                '\\' if *i + 1 < b.len() => {
                    *i += 1;
                    match b[*i] {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        'u' if *i + 4 < b.len() => {
                            let hex: String = b[*i + 1..=*i + 4].iter().collect();
                            if let Some(c) =
                                u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                            {
                                s.push(c);
                            }
                            *i += 4;
                        }
                        c => s.push(c),
                    }
                    *i += 1;
                }
                c => {
                    s.push(c);
                    *i += 1;
                }
            }
        }
        None
    };
    skip_ws(&mut i);
    if i >= b.len() || b[i] != '{' {
        return pairs;
    }
    i += 1;
    loop {
        skip_ws(&mut i);
        if i >= b.len() || b[i] == '}' {
            break;
        }
        let key = match parse_string(&mut i) {
            Some(k) => k,
            None => break,
        };
        skip_ws(&mut i);
        if i < b.len() && b[i] == ':' {
            i += 1;
        }
        skip_ws(&mut i);
        let value = if i < b.len() && b[i] == '"' {
            parse_string(&mut i).unwrap_or_default()
        } else {
            // raw scalar until , or }
            let start = i;
            let mut depth = 0i32;
            while i < b.len() {
                match b[i] {
                    '{' | '[' => depth += 1,
                    '}' | ']' => {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                    }
                    ',' if depth == 0 => break,
                    _ => {}
                }
                i += 1;
            }
            let raw: String = b[start..i].iter().collect();
            let raw = raw.trim().to_string();
            if raw == "null" {
                String::new()
            } else {
                raw
            }
        };
        pairs.push((key, value));
        skip_ws(&mut i);
        if i < b.len() && b[i] == ',' {
            i += 1;
        }
    }
    pairs
}

/// Map arbitrary input columns (header names) onto Lead fields.
pub fn lead_from_pairs(pairs: &[(String, String)]) -> Lead {
    let mut lead = Lead::default();
    let mut first = String::new();
    let mut last = String::new();
    for (k, v) in pairs {
        let key = k.trim().to_lowercase().replace([' ', '-'], "_");
        let val = v.trim().to_string();
        match key.as_str() {
            "name" | "full_name" | "contact" | "contact_name" => lead.name = val,
            "first_name" | "firstname" => first = val,
            "last_name" | "lastname" => last = val,
            "email" | "email_address" | "work_email" | "business_email" => lead.email = val,
            "company" | "company_name" | "organization" | "organisation" | "account" => {
                lead.company = val
            }
            "title" | "job_title" | "position" | "role" => lead.title = val,
            "phone" | "phone_number" | "mobile" | "telephone" | "contact_number" => {
                lead.phone = val
            }
            "website" | "url" | "company_website" | "domain" | "web" => lead.website = val,
            "city" => lead.city = val,
            "country" => lead.country = val,
            "linkedin" | "linkedin_url" | "profile" => lead.linkedin = val,
            _ => {}
        }
    }
    if lead.name.is_empty() && (!first.is_empty() || !last.is_empty()) {
        lead.name = format!("{} {}", first, last).trim().to_string();
    }
    lead
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quoted_fields() {
        let f = parse_csv_line(r#"Ali Khan,"ali@acme.com","Acme, Inc.","He said ""hi"""#);
        assert_eq!(f, vec!["Ali Khan", "ali@acme.com", "Acme, Inc.", "He said \"hi\""]);
    }

    #[test]
    fn csv_roundtrip_escape() {
        let row = Lead {
            name: "Khan, Ali".into(),
            email: "a@b.com".into(),
            ..Default::default()
        }
        .to_csv_row();
        let back = parse_csv_line(&row);
        assert_eq!(back[0], "Khan, Ali");
        assert_eq!(back[1], "a@b.com");
    }

    #[test]
    fn jsonl_parse() {
        let pairs = parse_json_object(
            r#"{"name":"Ali \"A\" Khan","email":"ali@acme.com","score":42,"note":null}"#,
        );
        let lead = lead_from_pairs(&pairs);
        assert_eq!(lead.name, "Ali \"A\" Khan");
        assert_eq!(lead.email, "ali@acme.com");
    }

    #[test]
    fn header_aliases_and_name_join() {
        let pairs = vec![
            ("First Name".into(), "Ali".into()),
            ("Last-Name".into(), "Khan".into()),
            ("Work Email".into(), "ali@acme.com".into()),
            ("Job Title".into(), "CEO".into()),
        ];
        let lead = lead_from_pairs(&pairs);
        assert_eq!(lead.name, "Ali Khan");
        assert_eq!(lead.title, "CEO");
    }
}
