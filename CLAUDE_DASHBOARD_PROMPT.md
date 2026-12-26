/skills frontend-design

You are Muse Spark. This is a challenge: build the best single-file HTML dashboard you are capable of for "RustLead" — a Rust data pipeline that cleans and enriches B2B lead data at scale. Make it as good as you can. I will judge it against Linear, Vercel, and Raycast product pages. If any section looks like a generic AI template, you have failed. Push your design skill to its limit: typography, spacing, motion, micro-interactions, data visualization.

STYLE: Neon medium, disciplined. Near-black background (#050807). ONE neon accent — electric green #00FF88 — used sparingly: key numbers, active states, flow line, primary button. Everything else muted gray-green and white. NO purple/blue gradients. NO glassmorphism overload. NO emoji icons (use inline SVG). Monospace for data (JetBrains Mono), Space Grotesk or Inter for headings. Subtle background grid texture. Glow only where it earns attention.

REAL DATA ONLY. Use exactly these measured numbers. Invent nothing. No fake testimonials, users, logos, or ratings:
- 111,111 rows/sec (100,000 rows in 0.90s)
- 1,000,000 rows in 10.1s
- Validation precision 1.000 / recall 1.000 — label honestly: "measured on labeled synthetic eval set"
- Dedupe precision 1.000 / recall 1.000 (160 duplicate-variant pairs)
- 20/20 tests passing
- Zero external crates — pure Rust std only — 2,079 lines
- Demo: 5,000 messy rows → 4,065 kept, 459 duplicates removed, 476 dropped, avg confidence 91.2

SECTIONS:
1. Hero: RUSTLEAD wordmark, headline "Messy leads in. Clean pipeline out." Giant glowing counter animating to 111,111 rows/sec. Terminal block with typing animation: `rustlead clean leads.csv --out clean.csv --report report.json` + copy button.
2. Pipeline: INGEST → CLEAN → ENRICH → OUTPUT, connected nodes, animated neon flow, each stage lists real features (streaming 8k chunks, typo-domain detection gmial.com→gmail.com, fuzzy dedupe, E.164 phone normalization, confidence scoring with reasons).
3. Accuracy panel: precision/recall visualized beautifully (gauges or bars), honest eval-set label.
4. Benchmark chart: SVG/canvas neon chart, 100k/0.90s and 1M/10.1s points, labeled axes.
5. Before/After: messy rows table (duplicate entry, gmial.com typo, info@ role email, unformatted phone +92...) transforming into clean rows with confidence chips. Animate the transformation on scroll or hover.
6. Features grid (6 cards, SVG icons, hover lift + border glow): Email Validation, Disposable/Role Removal, Fuzzy Dedupe, Phone Normalization (22 countries), Company Normalization, Confidence Scoring.
7. Footer: "Pure Rust · Zero dependencies · MIT License" + GitHub button.

MOTION: scroll-triggered reveals, animated counters, pipeline flow, terminal typing, hover micro-interactions. 60fps, respect prefers-reduced-motion.

TECH: One HTML file. Tailwind CDN allowed. Vanilla JS. Fully responsive mobile→desktop.

Before outputting, self-review: Is the hero unforgettable? Is neon disciplined? Are all numbers real? Would this embarrass a template? Fix anything weak, then output ONLY the complete HTML file, no explanation.
