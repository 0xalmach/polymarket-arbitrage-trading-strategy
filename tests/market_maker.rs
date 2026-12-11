use pm_strategies::strategies::market_maker::{
    self, order_score, q_min, Config, Quote, RewardParams, SimParams,
};

#[test]
fn flat_inventory_quotes_symmetrically_around_mid() {
    let q = market_maker::quote(0.50, 0.0, &Config::default());
    assert_eq!(q.bid, Some(0.49));
    assert_eq!(q.ask, Some(0.51));
}

#[test]
fn long_inventory_lowers_reservation_and_quotes() {
    let cfg = Config::default();
    let flat = market_maker::quote(0.50, 0.0, &cfg);
    let long = market_maker::quote(0.50, 600.0, &cfg);
    assert!(long.reservation < flat.reservation);
    assert!(long.bid.unwrap() < flat.bid.unwrap());
}

#[test]
fn side_is_pulled_at_inventory_cap() {
    let cfg = Config::default();
    let q = market_maker::quote(0.50, cfg.max_inventory_lots * cfg.order_size, &cfg);
    assert!(q.bid.is_none() && q.ask.is_some());
    let q = market_maker::quote(0.50, -cfg.max_inventory_lots * cfg.order_size, &cfg);
    assert!(q.ask.is_none() && q.bid.is_some());
}

#[test]
fn quotes_stay_on_the_book() {
    let cfg = Config::default();
    for mid in [0.015, 0.03, 0.97, 0.985] {
        for inv in [-900.0, 0.0, 900.0] {
            let q = market_maker::quote(mid, inv, &cfg);
            for p in [q.bid, q.ask].into_iter().flatten() {
                assert!((0.01..=0.99).contains(&p), "mid {mid} inv {inv} px {p}");
            }
            if let (Some(b), Some(a)) = (q.bid, q.ask) {
                assert!(b < a);
            }
        }
    }
}

#[test]
fn reward_score_matches_docs_formula() {
    // S(v, s) = ((v - s) / v)^2 * b
    assert!((order_score(0.03, 0.0, 1.0) - 1.0).abs() < 1e-12);
    assert!((order_score(0.03, 0.01, 1.0) - 4.0 / 9.0).abs() < 1e-12);
    assert_eq!(order_score(0.03, 0.031, 1.0), 0.0);
}

#[test]
fn single_sided_liquidity_scores_only_inside_10_90() {
    let r = RewardParams::default();
    let one_sided = Quote {
        reservation: 0.5,
        half_spread: 0.01,
        bid: Some(0.49),
        ask: None,
        size: 100.0,
    };
    let full = order_score(r.max_spread, 0.01, r.b) * 100.0;
    assert!((q_min(0.50, &one_sided, &r) - full / r.c).abs() < 1e-9);
    let edge = Quote {
        bid: Some(0.04),
        ..one_sided
    };
    assert_eq!(q_min(0.05, &edge, &r), 0.0);
}

#[test]
fn orders_below_min_size_do_not_score() {
    let r = RewardParams::default();
    let q = Quote {
        reservation: 0.5,
        half_spread: 0.01,
        bid: Some(0.49),
        ask: Some(0.51),
        size: 50.0,
    };
    assert_eq!(q_min(0.5, &q, &r), 0.0);
}

#[test]
fn inventory_skew_reduces_inventory_risk_across_seeds() {
    let mut naive_sd = 0.0;
    let mut skew_sd = 0.0;
    for seed in 1..=8 {
        let p = SimParams {
            secs: 4 * 3_600,
            seed,
            ..Default::default()
        };
        naive_sd += market_maker::simulate(
            &Config {
                skew: false,
                ..Default::default()
            },
            &p,
        )
        .inventory_sd;
        skew_sd += market_maker::simulate(
            &Config {
                skew: true,
                ..Default::default()
            },
            &p,
        )
        .inventory_sd;
    }
    assert!(skew_sd < naive_sd * 0.6, "skew {skew_sd} naive {naive_sd}");
}
