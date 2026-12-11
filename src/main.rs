//! `cargo run` – runs all five strategy demos and prints the reports.
//! `cargo run -- <n>` – runs a single strategy (1-5).

fn main() {
    let arg = std::env::args().nth(1);
    let out = match arg.as_deref() {
        None | Some("all") => pm_strategies::demo::all(),
        Some("1") | Some("dutch-book") => pm_strategies::demo::dutch_book(),
        Some("2") | Some("negrisk") => pm_strategies::demo::negrisk(),
        Some("3") | Some("cross-venue") => pm_strategies::demo::cross_venue(),
        Some("4") | Some("fair-value") => pm_strategies::demo::fair_value(),
        Some("5") | Some("market-maker") => pm_strategies::demo::market_maker(),
        Some(other) => {
            eprintln!("unknown strategy `{other}`\nusage: pm-strategies [all|1..5|dutch-book|negrisk|cross-venue|fair-value|market-maker]");
            std::process::exit(2);
        }
    };
    print!("{out}");
}
