//! Accuracy evaluation on a labeled synthetic ground-truth set.
//! Measures (a) validation drop decisions and (b) dedupe pair decisions.
//! Numbers are measured, never claimed — run `rustlead eval` to reproduce.

use crate::lead::Lead;
use crate::pipeline::{dedupe_keys, process_record, Options, Outcome};
use std::collections::{HashMap, HashSet};

struct Labeled {
    lead: Lead,
    cluster: i64,     // same cluster = same real person; -1 = should be dropped
    should_drop: bool,
}

fn lead(name: &str, email: &str, company: &str, title: &str, phone: &str, country: &str) -> Lead {
    Lead {
        name: name.into(),
        email: email.into(),
        company: company.into(),
        title: title.into(),
        phone: phone.into(),
        country: country.into(),
        ..Default::default()
    }
}

fn build_dataset() -> Vec<Labeled> {
    let mut data: Vec<Labeled> = Vec::new();
    let firsts = ["Ali", "Ahmed", "Fatima", "Hassan", "Maryam", "Usman", "Bilal",
                  "Iqra", "Shahid", "Nadia", "Sarah", "John", "Emily", "Omar",
                  "Tariq", "Sana", "Farhan", "Hira", "Kamran", "Zainab"];
    let lasts = ["Khan", "Malik", "Sheikh", "Raza", "Iqbal", "Aslam", "Shah",
                 "Smith", "Brown", "Wilson", "Aziz", "Farooq", "Ansari", "Qureshi"];
    let comps = ["Acme Technologies", "Globex Solutions", "Nexora Labs",
                 "Vertex Systems", "BluePeak Digital", "DataForge Software",
                 "TechNova Ventures", "Orbital Networks"];
    let titles = ["CEO", "Marketing Manager", "Sales Director", "Founder", "HR Manager"];

    // 160 base persons (unique name+company combos), each with ONE duplicate
    // variant of a rotating type -> ground-truth dedupe pairs.
    let mut cluster = 0i64;
    for i in 0..160usize {
        let first = firsts[i % firsts.len()];
        let last = lasts[(i / firsts.len()) % lasts.len()];
        let comp = comps[i % comps.len()];
        let domain = format!("{}.com", comp.split(' ').next().unwrap().to_lowercase());
        let title = titles[i % titles.len()];
        let name = format!("{} {}", first, last);
        let phone = format!("+92 332 {:07}", 1_000_000 + i * 137);
        let gmail = i % 4 == 0;
        let email = if gmail {
            format!("{}.{}{}@gmail.com", first.to_lowercase(), last.to_lowercase(), i)
        } else {
            format!("{}.{}@{}", first.to_lowercase(), last.to_lowercase(), domain)
        };
        data.push(Labeled {
            lead: lead(&name, &email, comp, title, &phone, "Pakistan"),
            cluster,
            should_drop: false,
        });
        // duplicate variant
        let variant = match i % 5 {
            0 => {
                // plus-addressing / case
                let (l, d) = email.split_once('@').unwrap();
                lead(&name.to_uppercase(), &format!("{}+news@{}", l, d),
                     &format!("{} Pvt Ltd", comp), title, "", "Pakistan")
            }
            1 if gmail => {
                // gmail dots removed + googlemail
                let local = format!("{}{}{}", first.to_lowercase(), last.to_lowercase(), i);
                lead(&name, &format!("{}@googlemail.com", local), comp, title, "", "Pakistan")
            }
            1 => {
                // different local part, same name+company
                lead(&name, &format!("{}.{}@{}", &first[..1].to_lowercase(), last.to_lowercase(), domain),
                     &format!("{} Inc.", comp), title, "", "Pakistan")
            }
            2 => {
                // initial name variant, same company + title
                lead(&format!("{}. {}", &first[..1], last),
                     &format!("{}_{}@{}", first.to_lowercase(), last.to_lowercase(), domain),
                     comp, title, "", "Pakistan")
            }
            3 => {
                // same phone + first name, new email/company spelling
                lead(&name, &format!("{}@{}", first.to_lowercase(), domain),
                     &comp.to_uppercase(), title, &phone.replace("+92 ", "0"), "Pakistan")
            }
            _ => {
                // exact email, messy casing everywhere
                lead(&format!("  {}  ", name.to_lowercase()), &email.to_uppercase(),
                     &format!("{} (PVT) LTD.", comp.to_uppercase()), &title.to_lowercase(), "", "Pakistan")
            }
        };
        data.push(Labeled { lead: variant, cluster, should_drop: false });
        cluster += 1;
    }

    // Hard negatives: distinct people who look similar. Must NOT merge.
    let negatives: Vec<Lead> = vec![
        // same last name + company, different first name + title
        lead("Zubair Tariq", "zubair.tariq@quantum.com", "Quantum Labs", "CTO", "", "Pakistan"),
        lead("Zeeshan Tariq", "zeeshan.tariq@quantum.com", "Quantum Labs", "CEO", "", "Pakistan"),
        // same name, different company/domain (namesakes)
        lead("Danish Iqbal", "danish@quantum.com", "Quantum Labs", "CEO", "", "Pakistan"),
        lead("Danish Iqbal", "danish.i@orbital.com", "Orbital Networks", "CEO", "", "Pakistan"),
        // similar first names, same company
        lead("Rehan Shahid", "rehan.shahid@quantum.com", "Quantum Labs", "Founder", "", "Pakistan"),
        lead("Rehman Shahid", "rehman.shahid@quantum.com", "Quantum Labs", "Director", "", "Pakistan"),
        // same company, totally different people
        lead("Areeba Noor", "areeba@quantum.com", "Quantum Labs", "HR Manager", "", "Pakistan"),
        lead("Waqas Javed", "waqas@quantum.com", "Quantum Labs", "Sales Director", "", "Pakistan"),
    ];
    for n in negatives {
        data.push(Labeled { lead: n, cluster, should_drop: false });
        cluster += 1;
    }

    // Should-drop set: invalid syntax, role, disposable, typo-domain.
    let drops: Vec<&str> = vec![
        "not-an-email", "ali@acme", "ali..khan@acme.com", ".ali@acme.com",
        "ali@acme..com", "ali@-acme.com", "ali@acme.c", "ali@acme.123",
        "ali khan@acme.com", "", "ali@@acme.com", "ali@192.168.0.1",
        "info@acme.com", "support@globex.com", "sales@nexora.com",
        "contact@vertex.com", "hello@bluepeak.com", "admin@dataforge.com",
        "x@mailinator.com", "y@guerrillamail.com", "z@10minutemail.com",
        "ali@gmial.com", "sara@hotmial.com", "john@gmal.com", "emily@yaho.com",
    ];
    for (j, e) in drops.iter().enumerate() {
        data.push(Labeled {
            lead: lead(&format!("Drop Case{}", j), e, "Acme Technologies", "CEO", "", "Pakistan"),
            cluster: -1,
            should_drop: true,
        });
    }
    data
}

#[derive(Debug, Default)]
pub struct EvalReport {
    pub total: usize,
    // validation (drop vs keep, excluding duplicate handling)
    pub val_tp: usize, pub val_fp: usize, pub val_fn: usize, pub val_tn: usize,
    // dedupe pairs
    pub dup_tp: usize, pub dup_fp: usize, pub dup_fn: usize,
}

impl EvalReport {
    fn pr(tp: usize, fp: usize, fn_: usize) -> (f64, f64, f64) {
        let p = if tp + fp > 0 { tp as f64 / (tp + fp) as f64 } else { 1.0 };
        let r = if tp + fn_ > 0 { tp as f64 / (tp + fn_) as f64 } else { 1.0 };
        let f1 = if p + r > 0.0 { 2.0 * p * r / (p + r) } else { 0.0 };
        (p, r, f1)
    }
    pub fn to_text(&self) -> String {
        let (vp, vr, vf) = Self::pr(self.val_tp, self.val_fp, self.val_fn);
        let (dp, dr, df) = Self::pr(self.dup_tp, self.dup_fp, self.dup_fn);
        format!(
            "Accuracy eval — labeled synthetic ground truth ({} records)\n\
             Validation drop decisions: precision {:.3}  recall {:.3}  F1 {:.3}  (TP {} FP {} FN {} TN {})\n\
             Dedupe pair decisions:     precision {:.3}  recall {:.3}  F1 {:.3}  (TP {} FP {} FN {})",
            self.total, vp, vr, vf, self.val_tp, self.val_fp, self.val_fn, self.val_tn,
            dp, dr, df, self.dup_tp, self.dup_fp, self.dup_fn
        )
    }
    pub fn to_json(&self) -> String {
        let (vp, vr, vf) = Self::pr(self.val_tp, self.val_fp, self.val_fn);
        let (dp, dr, df) = Self::pr(self.dup_tp, self.dup_fp, self.dup_fn);
        format!(
            "{{\"records\":{},\"validation\":{{\"precision\":{:.3},\"recall\":{:.3},\"f1\":{:.3},\"tp\":{},\"fp\":{},\"fn\":{},\"tn\":{}}},\"dedupe\":{{\"precision\":{:.3},\"recall\":{:.3},\"f1\":{:.3},\"tp\":{},\"fp\":{},\"fn\":{}}}}}",
            self.total, vp, vr, vf, self.val_tp, self.val_fp, self.val_fn, self.val_tn,
            dp, dr, df, self.dup_tp, self.dup_fp, self.dup_fn
        )
    }
}

pub fn run_eval() -> EvalReport {
    let data = build_dataset();
    let opts = Options { drop_typo_domain: true, ..Options::default() };
    let mut rep = EvalReport { total: data.len(), ..Default::default() };

    // ground-truth duplicate pairs (same cluster, both should-keep)
    let mut truth_pairs: HashSet<(usize, usize)> = HashSet::new();
    for i in 0..data.len() {
        for j in (i + 1)..data.len() {
            if data[i].cluster >= 0 && data[i].cluster == data[j].cluster {
                truth_pairs.insert((i, j));
            }
        }
    }

    let mut key_owner: HashMap<String, usize> = HashMap::new();
    let mut predicted_pairs: HashSet<(usize, usize)> = HashSet::new();

    for (idx, item) in data.into_iter().enumerate() {
        match process_record(item.lead, &opts) {
            Outcome::Drop(_) => {
                if item.should_drop {
                    rep.val_tp += 1;
                } else {
                    rep.val_fp += 1;
                }
            }
            Outcome::Keep(lead) => {
                if item.should_drop {
                    rep.val_fn += 1;
                    continue;
                }
                rep.val_tn += 1;
                let keys = dedupe_keys(&lead, true);
                let matched = keys.iter().find_map(|k| key_owner.get(k).copied());
                match matched {
                    Some(owner) => {
                        let pair = if owner < idx { (owner, idx) } else { (idx, owner) };
                        predicted_pairs.insert(pair);
                    }
                    None => {
                        for k in keys {
                            key_owner.insert(k, idx);
                        }
                    }
                }
            }
        }
    }
    rep.dup_tp = predicted_pairs.intersection(&truth_pairs).count();
    rep.dup_fp = predicted_pairs.difference(&truth_pairs).count();
    rep.dup_fn = truth_pairs.difference(&predicted_pairs).count();
    rep
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accuracy_is_high_and_measured() {
        let rep = run_eval();
        // These bounds are regression guards, not marketing claims:
        // the real numbers are printed by `rustlead eval` and in README.
        assert!(rep.val_fp == 0, "valid leads dropped: {:?}", rep);
        assert!(rep.val_fn <= 2, "bad leads kept: {:?}", rep);
        assert!(rep.dup_fp <= 4, "false merges: {:?}", rep);
        assert!(rep.dup_fn <= 16, "missed duplicates: {:?}", rep);
    }
}
