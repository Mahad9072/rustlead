Build a single-file HTML dashboard for "RustLead" — a Rust data pipeline that cleans and enriches B2B lead data at scale. This must look like a premium developer tool (Linear/Vercel/Raycast level), NOT a generic AI template. Challenge yourself: every pixel intentional.

STYLE: Neon medium. Near-black background (#050807), ONE neon accent (electric green #00FF88) used sparingly — highlights, active states, key numbers only. Secondary text muted gray-green. No purple/blue gradients, no glassmorphism overload, no emoji icons. Monospace font for data/numbers (JetBrains Mono or IBM Plex Mono), clean sans for headings (Inter or Space Grotesk). Subtle grid or scanline texture allowed. Glow only on the hero number and primary button.

REAL DATA ONLY — use exactly these measured numbers, invent nothing, no fake testimonials, no fake users, no fake logos:
- 111,111 rows/sec (100k rows in 0.90s)
- 1M rows in 10.1s
- Validation precision 1.000 / recall 1.000 (labeled synthetic test set — label it honestly as "labeled eval set")
- Dedupe precision 1.000 / recall 1.000 (160 duplicate-variant pairs)
- 20/20 tests passing
- Zero external crates, pure Rust std only, 2,079 lines
- Demo run: 5,000 messy rows → 4,065 kept, 459 duplicates removed, 476 dropped, avg confidence 91.2

SECTIONS:
1. Hero: RUSTLEAD wordmark, one line: "Messy leads in. Clean pipeline out." Big glowing stat: 111,111 rows/sec. Terminal-style code block showing: `rustlead clean leads.csv --out clean.csv --report report.json` with typing/blinking cursor animation.
2. Pipeline visual: 4 stages INGEST → CLEAN → ENRICH → OUTPUT as connected nodes with animated flow line. Each stage 2-3 real features (streaming chunks, typo-domain detection, fuzzy dedupe, E.164 phones, confidence scoring).
3. Accuracy panel: precision/recall bars or radial gauges, honest label "measured on labeled synthetic eval set".
4. Benchmark chart: rows vs time (100k/0.90s, 1M/10.1s) — draw with SVG or canvas, neon line, no chart library bloat unless CDN is clean.
5. Before/After table: 3 messy rows (duplicate, gmial.com typo, info@ role email, messy phone) → cleaned result with confidence score chips.
6. Features grid: email validation, disposable/role removal, fuzzy dedupe, phone normalization (22 countries), company normalization, confidence reasons.
7. Footer: "Pure Rust · Zero dependencies · MIT" + GitHub button placeholder.

INTERACTIONS: hover states on cards, animated counters on scroll, pipeline flow animation, copy-button on terminal block. Smooth, 60fps, no jank.

TECH: One HTML file, Tailwind CDN allowed, vanilla JS. Fully responsive. Must work offline after load except fonts/CDN.

OUTPUT: Only the complete HTML file. No explanation before or after.
