use pm_strategies::strategies::fair_value::{self, Config, Side, SimParams, Snapshot};
use pm_strategies::{scenarios, FeeModel, OrderBook};

#[test]
fn buys_up_when_spot_has_moved_and_quotes_are_stale() {
    let d = fair_value::evaluate(&scenarios::up_down(), &Config::default());
    assert!(d.fair_up > 0.90 && d.fair_up < 0.95, "fair {}", d.fair_up);
    let o = d.order.expect("should trade");
    assert_eq!(o.side, Side::Up);
    assert!(o.expected_pnl > 0.0);
    // never pays a price whose post-fee edge is below the threshold
    assert!(o.avg_price < d.fair_up - Config::default().min_edge);
}

#[test]
fn buys_down_symmetrically() {
    let mut s = scenarios::up_down();
    s.spot = 99_820.0;
    s.up = OrderBook::from_tuples(&[], &[(0.17, 300.0)]);
    s.down = OrderBook::from_tuples(&[], &[(0.84, 150.0)]);
    let o = fair_value::evaluate(&s, &Config::default()).order.unwrap();
    assert_eq!(o.side, Side::Down);
}

#[test]
fn no_trade_when_market_is_fair() {
    let s = Snapshot {
        strike: 100_000.0,
        spot: 100_000.0,
        secs_left: 600.0,
        up: OrderBook::from_tuples(&[], &[(0.51, 1_000.0)]),
        down: OrderBook::from_tuples(&[], &[(0.51, 1_000.0)]),
    };
    let d = fair_value::evaluate(&s, &Config::default());
    assert!((d.fair_up - 0.5).abs() < 0.01);
    assert!(d.order.is_none());
}

#[test]
fn zero_latency_means_zero_trades() {
    let r = fair_value::simulate(&SimParams {
        lag_secs: 0,
        rounds: 100,
        ..Default::default()
    });
    assert_eq!(r.trades, 0);
}

#[test]
fn simulation_is_deterministic() {
    let p = SimParams {
        rounds: 50,
        ..Default::default()
    };
    let a = fair_value::simulate(&p);
    let b = fair_value::simulate(&p);
    assert_eq!(a.trades, b.trades);
    assert_eq!(a.pnl, b.pnl);
}

#[test]
fn stale_quotes_are_profitable_in_expectation() {
    let r = fair_value::simulate(&SimParams {
        lag_secs: 3,
        rounds: 200,
        ..Default::default()
    });
    assert!(r.trades > 0);
    assert!(r.pnl > 0.0, "pnl {}", r.pnl);
}

#[test]
fn higher_fees_filter_out_trades() {
    let base = SimParams {
        lag_secs: 3,
        rounds: 100,
        ..Default::default()
    };
    let free = fair_value::simulate(&SimParams {
        fee: FeeModel::Zero,
        ..base
    });
    let taxed = fair_value::simulate(&SimParams {
        fee: FeeModel::Polymarket { rate: 0.10 },
        ..base
    });
    assert!(taxed.trades < free.trades);
}
