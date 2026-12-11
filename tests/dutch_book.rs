use pm_strategies::strategies::dutch_book::{self, Direction};
use pm_strategies::{scenarios, BasketConfig, FeeModel, OrderBook};

const CFG: BasketConfig = BasketConfig {
    max_sets: 5_000.0,
    min_profit_per_set: 0.01,
};

#[test]
fn buys_both_sides_when_asks_sum_below_one() {
    let (yes, no) = scenarios::dutch_book();
    let o = dutch_book::scan(&yes, &no, FeeModel::POLY_LOW, CFG).expect("edge expected");
    assert_eq!(o.direction, Direction::BuyBoth);
    assert_eq!(o.trade.sets, 200.0);
    // accounting identity
    let t = &o.trade;
    assert!((t.payout - t.cost - t.fees - t.profit).abs() < 1e-9);
    assert!((t.profit - 4.20).abs() < 0.01, "profit {}", t.profit);
}

#[test]
fn mints_and_sells_when_bids_sum_above_one() {
    let (yes, no) = scenarios::dutch_book_mint();
    let o = dutch_book::scan(&yes, &no, FeeModel::POLY_LOW, CFG).expect("edge expected");
    assert_eq!(o.direction, Direction::MintAndSell);
    assert_eq!(o.trade.sets, 150.0);
    assert!(o.trade.profit > 3.0);
}

#[test]
fn efficient_book_has_no_trade() {
    let (yes, no) = scenarios::dutch_book_efficient();
    assert!(dutch_book::scan(&yes, &no, FeeModel::POLY_LOW, CFG).is_none());
}

#[test]
fn higher_fees_shrink_or_kill_the_trade() {
    let (yes, no) = scenarios::dutch_book();
    let low = dutch_book::scan(&yes, &no, FeeModel::POLY_LOW, CFG)
        .unwrap()
        .trade;
    let high = dutch_book::scan(&yes, &no, FeeModel::POLY_HIGH, CFG).map(|o| o.trade);
    // `None` is also correct: fees ate the whole edge.
    if let Some(h) = high {
        assert!(h.profit < low.profit && h.sets <= low.sets);
    }
}

#[test]
fn never_buys_more_than_the_thinnest_leg() {
    let yes = OrderBook::from_tuples(&[], &[(0.40, 10.0)]);
    let no = OrderBook::from_tuples(&[], &[(0.40, 1_000.0)]);
    let o = dutch_book::scan(&yes, &no, FeeModel::Zero, CFG).unwrap();
    assert_eq!(o.trade.sets, 10.0);
}

#[test]
fn diagnostics_report_top_of_book_sums() {
    let (yes, no) = scenarios::dutch_book();
    let d = dutch_book::diagnostics(&yes, &no);
    assert!((d.ask_sum.unwrap() - 0.97).abs() < 1e-9);
    assert!((d.bid_sum.unwrap() - 0.93).abs() < 1e-9);
}
