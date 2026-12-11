//! Smoke tests over the human-readable reports used in the README.

use pm_strategies::demo;

#[test]
fn every_strategy_reports_a_decision() {
    let all = demo::all();
    for n in 1..=5 {
        assert!(
            all.contains(&format!("STRATEGY {n} |")),
            "missing strategy {n}"
        );
    }
    assert!(all.contains("-> BuyBoth"));
    assert!(all.contains("-> MintAndSell"));
    assert!(all.contains("-> buy basket AllYes"));
    assert!(all.contains("-> YES on Polymarket + NO on Kalshi"));
    assert!(all.contains("-> BUY Up"));
    assert!(all.contains("A-S skewed"));
}

#[test]
fn reports_are_reproducible() {
    assert_eq!(demo::all(), demo::all());
}
