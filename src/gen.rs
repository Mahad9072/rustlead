//! Deterministic synthetic messy-lead generator (demo + benchmarks).
//! No real people, no real companies, no scraping.

use std::fs::File;
use std::io::{BufWriter, Write};

pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
}

const FIRST: &[&str] = &[
    "Ali", "Ahmed", "Fatima", "Ayesha", "Hassan", "Hussain", "Maryam", "Zainab",
    "Usman", "Bilal", "Hamza", "Iqra", "Mahnoor", "Shahid", "Nadia", "Imran",
    "Sarah", "John", "Emily", "Michael", "David", "Anna", "James", "Laura",
    "Omar", "Yusuf", "Khadija", "Tariq", "Sana", "Farhan", "Hira", "Kamran",
];
const LAST: &[&str] = &[
    "Khan", "Ahmed", "Malik", "Sheikh", "Qureshi", "Ansari", "Chaudhry", "Raza",
    "Smith", "Johnson", "Brown", "Taylor", "Wilson", "Davies", "Evans", "Thomas",
    "Iqbal", "Aslam", "Rashid", "Mahmood", "Siddiqui", "Farooq", "Aziz", "Shah",
];
const COMPANY_A: &[&str] = &[
    "Acme", "Globex", "Nexora", "Vertex", "Quantum", "BluePeak", "NorthStar",
    "Silverline", "DataForge", "CloudNine", "BrightPath", "TechNova", "Zentrix",
    "Orbital", "PrimeSoft", "AlphaWorks", "NovaEdge", "SwiftLogic", "CoreStack",
    "HyperLoop",
];
const COMPANY_B: &[&str] = &[
    "Technologies", "Solutions", "Systems", "Labs", "Digital", "Software",
    "Consulting", "Networks", "Industries", "Ventures",
];
const TITLES: &[&str] = &[
    "CEO", "CTO", "Founder", "Marketing Manager", "Sales Director",
    "Operations Manager", "HR Manager", "Product Manager", "Owner",
    "Business Development Manager", "General Manager", "Director",
];
const CITIES: &[(&str, &str)] = &[
    ("Hyderabad", "Pakistan"), ("Karachi", "Pakistan"), ("Lahore", "Pakistan"),
    ("Islamabad", "Pakistan"), ("Dubai", "UAE"), ("London", "UK"),
    ("New York", "USA"), ("Toronto", "Canada"), ("Mumbai", "India"),
];

fn messy_case(rng: &mut Rng, s: &str) -> String {
    match rng.below(4) {
        0 => s.to_uppercase(),
        1 => s.to_lowercase(),
        2 => format!("  {} ", s),
        _ => s.to_string(),
    }
}

/// Write `rows` synthetic messy leads to a CSV. Returns rows written.
pub fn generate_csv(path: &str, rows: usize, seed: u64) -> Result<usize, String> {
    let mut rng = Rng(seed.max(1));
    let mut w = BufWriter::with_capacity(1 << 16,
        File::create(path).map_err(|e| format!("cannot create {}: {}", path, e))?);
    writeln!(w, "name,email,company,title,phone,city,country,website")
        .map_err(|e| e.to_string())?;

    // pool of earlier identities for realistic duplicates
    let mut pool: Vec<(String, String, String)> = Vec::new();

    for i in 0..rows {
        // ~8% duplicates of an earlier person, spelled differently
        if i > 50 && rng.chance(8) && !pool.is_empty() {
            let (name, email, company) = pool[rng.below(pool.len())].clone();
            let variant_email = if email.contains('@') {
                let (l, d) = email.split_once('@').unwrap();
                match rng.below(3) {
                    0 => format!("{}+news@{}", l, d),
                    1 => email.to_uppercase(),
                    _ => email.clone(),
                }
            } else {
                email.clone()
            };
            writeln!(
                w, "{},{},{},{},,,{},",
                messy_case(&mut rng, &name),
                variant_email,
                messy_case(&mut rng, &company),
                TITLES[rng.below(TITLES.len())],
                "Pakistan"
            )
            .map_err(|e| e.to_string())?;
            continue;
        }

        let first = FIRST[rng.below(FIRST.len())];
        let last = LAST[rng.below(LAST.len())];
        let name = format!("{} {}", first, last);
        let comp_a = COMPANY_A[rng.below(COMPANY_A.len())];
        let comp_b = COMPANY_B[rng.below(COMPANY_B.len())];
        let suffix = ["", " Pvt Ltd", " (Pvt) Ltd.", " Inc.", " LLC", " Limited"][rng.below(6)];
        let company = format!("{} {}{}", comp_a, comp_b, suffix);
        let domain = format!("{}{}.com", comp_a.to_lowercase(), comp_b.to_lowercase());
        let (city, country) = CITIES[rng.below(CITIES.len())];
        let title = TITLES[rng.below(TITLES.len())];

        let roll = rng.below(100);
        let email = if roll < 5 {
            // invalid syntax
            [
                format!("{}@{}", first.to_lowercase(), comp_a.to_lowercase()),
                format!("{}..{}@{}", first.to_lowercase(), last.to_lowercase(), domain),
                format!("{}@{}", first.to_lowercase(), "nodot"),
                format!("{} {}@{}", first.to_lowercase(), last.to_lowercase(), domain),
                String::new(),
            ][rng.below(5)]
            .clone()
        } else if roll < 9 {
            // role-based
            format!("{}@{}", ["info", "support", "sales", "contact", "hello"][rng.below(5)], domain)
        } else if roll < 10 {
            format!("{}.{}@mailinator.com", first.to_lowercase(), last.to_lowercase())
        } else if roll < 11 {
            format!("{}.{}@gmial.com", first.to_lowercase(), last.to_lowercase()) // typo
        } else if roll < 21 {
            format!("{}.{}{}@gmail.com", first.to_lowercase(), last.to_lowercase(), rng.below(900) + 10)
        } else {
            format!("{}.{}@{}", first.to_lowercase(), last.to_lowercase(), domain)
        };

        let phone = if rng.chance(55) {
            match rng.below(3) {
                0 => format!("03{}-{:07}", rng.below(50) + 10, rng.below(9_999_999)),
                1 => format!("+92 3{} {:07}", rng.below(50) + 10, rng.below(9_999_999)),
                _ => format!("+1 415 555 {:04}", rng.below(10_000)),
            }
        } else {
            String::new()
        };
        let website = if rng.chance(40) {
            format!("https://www.{}", domain)
        } else {
            String::new()
        };

        if pool.len() < 5000 && email.contains('@') && roll >= 11 {
            pool.push((name.clone(), email.clone(), company.clone()));
        }
        writeln!(
            w, "{},{},{},{},{},{},{},{}",
            messy_case(&mut rng, &name),
            messy_case(&mut rng, &email),
            messy_case(&mut rng, &company),
            title,
            phone,
            city,
            country,
            website
        )
        .map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    Ok(rows)
}
