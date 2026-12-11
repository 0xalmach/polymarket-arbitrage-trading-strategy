//! Taker-fee models.
//!
//! * **Polymarket** (docs.polymarket.com/trading/fees):
//!   `fee = C × feeRate × p × (1 − p)`; makers pay nothing. `feeRate` is 0.05 for
//!   BTC 5/15-minute up/down, sports, finance, elections…; 0.01 for most other
//!   categories; 0 for geopolitics.
//! * **Kalshi** (published taker schedule):
//!   `fee = ceil_to_cent(0.07 × C × P × (1 − P))`.
//!
//! Both curves peak at `p = 0.5` and vanish toward 0 and 1, which is why
//! "cheap tail" arbitrage legs are almost fee-free while mid-priced legs are not.

use crate::book::Fill;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FeeModel {
    /// No fees (e.g. maker orders, or geopolitics markets).
    Zero,
    /// Polymarket probability-weighted taker fee with the given `feeRate`.
    Polymarket { rate: f64 },
    /// Kalshi taker fee, `coef` is 0.07 on the standard schedule. Rounded up per fill.
    Kalshi { coef: f64 },
}

impl FeeModel {
    /// Polymarket, BTC 5/15-minute up/down markets, sports, elections, finance.
    pub const POLY_HIGH: FeeModel = FeeModel::Polymarket { rate: 0.05 };
    /// Polymarket, most other categories.
    pub const POLY_LOW: FeeModel = FeeModel::Polymarket { rate: 0.01 };
    /// Kalshi standard taker schedule.
    pub const KALSHI: FeeModel = FeeModel::Kalshi { coef: 0.07 };

    /// Fee in USDC for taking `shares` at `price`.
    pub fn fee(&self, shares: f64, price: f64) -> f64 {
        let pq = price * (1.0 - price);
        match *self {
            FeeModel::Zero => 0.0,
            FeeModel::Polymarket { rate } => shares * rate * pq,
            FeeModel::Kalshi { coef } => ceil_cent(coef * shares * pq),
        }
    }

    /// Marginal fee per share at `price` (used for greedy level-by-level decisions;
    /// ignores Kalshi's per-order rounding, which is applied in [`FeeModel::fill_fee`]).
    pub fn per_share(&self, price: f64) -> f64 {
        let pq = price * (1.0 - price);
        match *self {
            FeeModel::Zero => 0.0,
            FeeModel::Polymarket { rate } => rate * pq,
            FeeModel::Kalshi { coef } => coef * pq,
        }
    }

    /// Total fee for a multi-level fill.
    pub fn fill_fee(&self, fill: &Fill) -> f64 {
        match *self {
            // Kalshi rounds once per order: sum the raw fee, then round up.
            FeeModel::Kalshi { coef } => ceil_cent(
                fill.executions
                    .iter()
                    .map(|l| coef * l.size * l.price * (1.0 - l.price))
                    .sum(),
            ),
            _ => fill
                .executions
                .iter()
                .map(|l| self.fee(l.size, l.price))
                .sum(),
        }
    }
}

fn ceil_cent(x: f64) -> f64 {
    ((x * 100.0) - 1e-9).ceil().max(0.0) / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polymarket_matches_docs_table() {
        // docs table, 100 shares, rate 0.05: $1.25 at p = 0.50, $0.45 at p = 0.10
        assert!((FeeModel::POLY_HIGH.fee(100.0, 0.50) - 1.25).abs() < 1e-12);
        assert!((FeeModel::POLY_HIGH.fee(100.0, 0.10) - 0.45).abs() < 1e-12);
        // rate 0.01: $0.25 at p = 0.50
        assert!((FeeModel::POLY_LOW.fee(100.0, 0.50) - 0.25).abs() < 1e-12);
    }

    #[test]
    fn fee_is_symmetric() {
        let a = FeeModel::POLY_HIGH.fee(100.0, 0.30);
        let b = FeeModel::POLY_HIGH.fee(100.0, 0.70);
        assert!((a - b).abs() < 1e-12);
    }

    #[test]
    fn kalshi_rounds_up_to_cent() {
        // 0.07 * 10 * 0.5 * 0.5 = 0.175 -> 0.18
        assert!((FeeModel::KALSHI.fee(10.0, 0.5) - 0.18).abs() < 1e-12);
        // exact cents stay exact: 0.07 * 100 * 0.5 * 0.5 = 1.75
        assert!((FeeModel::KALSHI.fee(100.0, 0.5) - 1.75).abs() < 1e-12);
    }

    #[test]
    fn zero_is_zero() {
        assert_eq!(FeeModel::Zero.fee(1e6, 0.5), 0.0);
    }
}
