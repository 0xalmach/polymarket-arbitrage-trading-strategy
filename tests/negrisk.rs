use pm_strategies::strategies::negrisk::{self, Basket, Outcome};
use pm_strategies::{scenarios, BasketConfig, FeeModel, OrderBook};

const CFG: BasketConfig = BasketConfig {
    max_sets: 5_000.0,
    min_profit_per_set: 0.01,
};

#[test]
fn buys_full_yes_basket_when_overround_is_negative() {
    let event = scenarios::negrisk_event();
    let d = negrisk::diagnostics(&event).unwrap();
    assert!((d.yes_ask_sum - 0.93).abs() < 1e-9);
    let o = negrisk::scan(&event, FeeModel::POLY_HIGH, CFG).unwrap();
    assert_eq!(o.basket, Basket::AllYes);
    assert_eq!(o.trade.legs.len(), 5);
    assert_eq!(o.trade.sets, 300.0);
    assert!((o.trade.payout - 300.0).abs() < 1e-9);
    assert!(o.trade.profit > 0.0);
}

#[test]
fn buys_full_no_basket_when_no_side_is_cheap() {
    // 3 outcomes: NO asks 0.60 + 0.62 + 0.70 = 1.92 < n - 1 = 2
    let mk = |name: &str, no_ask: f64| {
        Outcome::new(
            name,
            OrderBook::from_tuples(
                &[(1.0 - no_ask - 0.01, 100.0)],
                &[(1.0 - no_ask + 0.05, 100.0)],
            ),
            OrderBook::from_tuples(&[], &[(no_ask, 100.0)]),
        )
    };
    let event = vec![mk("A", 0.60), mk("B", 0.62), mk("C", 0.70)];
    let o = negrisk::scan(&event, FeeModel::Zero, CFG).unwrap();
    assert_eq!(o.basket, Basket::AllNo);
    assert!((o.trade.payout - 200.0).abs() < 1e-9); // 100 sets x (3 - 1)
    assert!((o.trade.profit - 8.0).abs() < 1e-9); // 100 x (2 - 1.92)
}

#[test]
fn fees_can_erase_a_thin_overround() {
    // Σ asks = 0.98: profitable fee-free, not with feeRate 0.05 + 0.01 buffer
    let mk = |p: f64| {
        Outcome::new(
            "x",
            OrderBook::from_tuples(&[], &[(p, 100.0)]),
            OrderBook::default(),
        )
    };
    let event = vec![mk(0.49), mk(0.49)];
    assert!(negrisk::scan(&event, FeeModel::Zero, CFG).is_some());
    assert!(negrisk::scan(&event, FeeModel::POLY_HIGH, CFG).is_none());
}

#[test]
fn single_outcome_is_not_an_event() {
    let event = scenarios::negrisk_event()
        .into_iter()
        .take(1)
        .collect::<Vec<_>>();
    assert!(negrisk::scan(&event, FeeModel::Zero, CFG).is_none());
}
