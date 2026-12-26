use rustlead::eval::run_eval;
use rustlead::gen::generate_csv;
use rustlead::pipeline::{run_pipeline, Options};
use std::process::ExitCode;

const HELP: &str = "\
RustLead — clean, dedupe and enrich lead data at scale. Zero dependencies.

USAGE:
  rustlead clean <input.csv|input.jsonl> --out clean.csv [--jsonl clean.jsonl] [--report report.json]
  rustlead demo [--rows 5000]        generate messy synthetic leads, clean them, show report
  rustlead gen <rows> <file.csv>     generate synthetic messy leads only
  rustlead bench [--rows 1000000]    generate + clean, print throughput
  rustlead eval                      accuracy eval on labeled ground-truth set
  rustlead --help

CLEAN OPTIONS:
  --out <file>        clean CSV output (default: clean.csv)
  --jsonl <file>      also write clean JSONL
  --report <file>     write stats report JSON (dashboard-ready)
  --keep-role         keep role-based emails (info@, support@, ...)
  --keep-disposable   keep disposable-domain emails
  --drop-typo         drop likely typo domains (gmial.com) instead of flagging
  --no-fuzzy          dedupe by canonical email only
  --threads <n>       worker threads (default: all cores)

Input columns are auto-mapped: name/first_name/last_name, email, company,
title, phone, website, city, country, linkedin (aliases accepted).
";

fn arg_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn print_stats(s: &rustlead::pipeline::Stats) {
    println!("input rows:        {}", s.input_rows);
    println!("kept (clean):      {}", s.kept);
    println!("duplicates removed:{}", s.duplicates);
    println!(
        "dropped:           invalid={} role={} disposable={} typo={} other={}",
        s.dropped_invalid_email, s.dropped_role, s.dropped_disposable,
        s.dropped_typo, s.dropped_other
    );
    println!("business emails:   {}   free emails: {}", s.business_emails, s.free_emails);
    println!("with phone:        {}", s.with_phone);
    println!("avg completeness:  {:.1}/100   avg confidence: {:.1}/100",
             s.avg_completeness, s.avg_confidence);
    println!("time:              {} ms   ({:.0} rows/sec)", s.elapsed_ms, s.rows_per_sec());
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("--help");

    match cmd {
        "--help" | "-h" | "help" => {
            print!("{}", HELP);
            ExitCode::SUCCESS
        }
        "eval" => {
            let rep = run_eval();
            println!("{}", rep.to_text());
            println!("{}", rep.to_json());
            ExitCode::SUCCESS
        }
        "gen" => {
            let rows: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(5000);
            let path = args.get(2).cloned().unwrap_or_else(|| "messy-leads.csv".into());
            match generate_csv(&path, rows, 42) {
                Ok(n) => {
                    println!("generated {} synthetic messy leads -> {}", n, path);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    ExitCode::FAILURE
                }
            }
        }
        "demo" => {
            let rows: usize = arg_value(&args, "--rows")
                .and_then(|s| s.parse().ok()).unwrap_or(5000);
            let messy = "demo-messy.csv";
            if let Err(e) = generate_csv(messy, rows, 42) {
                eprintln!("error: {}", e);
                return ExitCode::FAILURE;
            }
            println!("generated {} synthetic messy leads -> {}", rows, messy);
            match run_pipeline(messy, Some("demo-clean.csv"), Some("demo-clean.jsonl"),
                               &Options::default()) {
                Ok(stats) => {
                    print_stats(&stats);
                    let _ = std::fs::write("demo-report.json", stats.to_json());
                    println!("outputs: demo-clean.csv, demo-clean.jsonl, demo-report.json");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    ExitCode::FAILURE
                }
            }
        }
        "bench" => {
            let rows: usize = arg_value(&args, "--rows")
                .and_then(|s| s.parse().ok()).unwrap_or(1_000_000);
            let messy = "bench-messy.csv";
            let t = std::time::Instant::now();
            if let Err(e) = generate_csv(messy, rows, 7) {
                eprintln!("error: {}", e);
                return ExitCode::FAILURE;
            }
            println!("generated {} rows in {} ms", rows, t.elapsed().as_millis());
            match run_pipeline(messy, Some("bench-clean.csv"), None, &Options::default()) {
                Ok(stats) => {
                    print_stats(&stats);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    ExitCode::FAILURE
                }
            }
        }
        "clean" => {
            let input = match args.get(1) {
                Some(p) if !p.starts_with("--") => p.clone(),
                _ => {
                    eprintln!("usage: rustlead clean <input.csv> --out clean.csv");
                    return ExitCode::FAILURE;
                }
            };
            let out = arg_value(&args, "--out").unwrap_or_else(|| "clean.csv".into());
            let jsonl = arg_value(&args, "--jsonl");
            let report = arg_value(&args, "--report");
            let opts = Options {
                drop_role: !args.iter().any(|a| a == "--keep-role"),
                drop_disposable: !args.iter().any(|a| a == "--keep-disposable"),
                drop_typo_domain: args.iter().any(|a| a == "--drop-typo"),
                fuzzy_dedupe: !args.iter().any(|a| a == "--no-fuzzy"),
                threads: arg_value(&args, "--threads")
                    .and_then(|s| s.parse().ok()).unwrap_or(0),
            };
            match run_pipeline(&input, Some(&out), jsonl.as_deref(), &opts) {
                Ok(stats) => {
                    print_stats(&stats);
                    println!("clean output -> {}", out);
                    if let Some(r) = report {
                        match std::fs::write(&r, stats.to_json()) {
                            Ok(()) => println!("report -> {}", r),
                            Err(e) => eprintln!("warning: cannot write report: {}", e),
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    ExitCode::FAILURE
                }
            }
        }
        other => {
            eprintln!("unknown command: {}\n\n{}", other, HELP);
            ExitCode::FAILURE
        }
    }
}
