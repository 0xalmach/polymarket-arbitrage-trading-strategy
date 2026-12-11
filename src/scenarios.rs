//! Illustrative order-book snapshots used by the demos, examples and tests.
//!
//! These are **synthetic** books shaped like real Polymarket / Kalshi books
//! (tick 0.01, thin top levels, deeper ladders behind). They are not recorded
//! market data; swap in live books from the CLOB REST/WebSocket API to scan the
//! real market.

use crate::book::OrderBook;
use crate::fees::FeeModel;
use crate::strategies::cross_venue::Venue;
use crate::strategies::fair_value::Snapshot;
use crate::strategies::negrisk::Outcome;

/// Strategy 1: a binary market whose two books drifted apart after a news spike.
pub fn dutch_book() -> (OrderBook, OrderBook) {
    let yes = OrderBook::from_tuples(
        &[(0.45, 400.0), (0.44, 900.0)],
        &[(0.47, 120.0), (0.48, 300.0), (0.50, 800.0)],
    );
    let no = OrderBook::from_tuples(
        &[(0.48, 350.0), (0.47, 700.0)],
        &[(0.50, 200.0), (0.51, 250.0), (0.53, 1_000.0)],
    );
    (yes, no)
}

/// Strategy 1 (mint side): bids are rich on both sides.
pub fn dutch_book_mint() -> (OrderBook, OrderBook) {
    let yes = OrderBook::from_tuples(&[(0.58, 150.0), (0.57, 400.0)], &[(0.60, 500.0)]);
    let no = OrderBook::from_tuples(&[(0.45, 100.0), (0.44, 300.0)], &[(0.47, 500.0)]);
    (yes, no)
}

/// Strategy 1 (no edge): a healthy, efficient book.
pub fn dutch_book_efficient() -> (OrderBook, OrderBook) {
    let yes = OrderBook::from_tuples(&[(0.61, 500.0)], &[(0.62, 500.0)]);
    let no = OrderBook::from_tuples(&[(0.38, 500.0)], &[(0.39, 500.0)]);
    (yes, no)
}

/// Strategy 2: five-way NegRisk event (e.g. "Who wins the nomination?").
pub fn negrisk_event() -> Vec<Outcome> {
    // (name, yes bid, yes ask, depth at ask, second ask)
    let rows = [
        ("Candidate A", 0.28, 0.30, 400.0, 0.32),
        ("Candidate B", 0.21, 0.23, 250.0, 0.25),
        ("Candidate C", 0.16, 0.18, 300.0, 0.20),
        ("Candidate D", 0.11, 0.13, 500.0, 0.15),
        ("Field", 0.07, 0.09, 600.0, 0.11),
    ];
    rows.iter()
        .map(|&(name, bid, ask, depth, ask2)| {
            let yes = OrderBook::from_tuples(&[(bid, 500.0)], &[(ask, depth), (ask2, 2_000.0)]);
            // NO book mirrors YES: NO ask = 1 − YES bid, NO bid = 1 − YES ask
            let no = OrderBook::from_tuples(&[(1.0 - ask, depth)], &[(1.0 - bid, 500.0)]);
            Outcome::new(name, yes, no)
        })
        .collect()
}

/// Strategy 3: the same macro event on Polymarket and Kalshi.
pub fn cross_venue() -> (Venue, Venue) {
    let poly = Venue::new(
        "Polymarket",
        OrderBook::from_tuples(&[(0.41, 300.0)], &[(0.42, 300.0), (0.43, 500.0)]),
        OrderBook::from_tuples(&[(0.57, 300.0)], &[(0.59, 400.0)]),
        FeeModel::POLY_LOW,
    );
    let kalshi = Venue::new(
        "Kalshi",
        OrderBook::from_tuples(&[(0.46, 300.0)], &[(0.47, 400.0)]),
        OrderBook::from_tuples(&[(0.52, 300.0)], &[(0.53, 400.0), (0.54, 600.0)]),
        FeeModel::KALSHI,
    );
    (poly, kalshi)
}

/// Strategy 4: BTC 15-minute up/down, 4 minutes left, spot just ticked up 0.18 %.
pub fn up_down() -> Snapshot {
    Snapshot {
        strike: 100_000.0,
        spot: 100_180.0,
        secs_left: 240.0,
        up: OrderBook::from_tuples(
            &[(0.82, 300.0)],
            &[(0.84, 150.0), (0.86, 200.0), (0.89, 400.0), (0.93, 800.0)],
        ),
        down: OrderBook::from_tuples(&[(0.15, 300.0)], &[(0.17, 300.0), (0.19, 500.0)]),
    }
}
