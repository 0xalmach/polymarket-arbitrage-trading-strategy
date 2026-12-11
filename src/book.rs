//! Minimal central-limit order book for a single outcome token.
//!
//! Polymarket quotes every outcome token (YES / NO / each NegRisk outcome) on its
//! own CLOB with prices in `(0, 1)` USDC per share. This module only models what
//! a strategy needs: sorted price levels and the cost of sweeping them.

/// One price level of the book.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// Price in USDC per share, strictly between 0 and 1.
    pub price: f64,
    /// Shares resting at this price.
    pub size: f64,
}

impl Level {
    pub const fn new(price: f64, size: f64) -> Self {
        Self { price, size }
    }
}

/// Order book for one outcome token.
///
/// Invariants (enforced by [`OrderBook::new`]):
/// * `bids` sorted by price **descending** (best bid first)
/// * `asks` sorted by price **ascending** (best ask first)
/// * empty / non-positive levels are dropped
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrderBook {
    pub bids: Vec<Level>,
    pub asks: Vec<Level>,
}

/// Result of sweeping one side of a book.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    /// The individual level executions, in the order they were taken.
    pub executions: Vec<Level>,
    /// Total shares filled.
    pub shares: f64,
    /// Total USDC paid (buy) or received (sell), before fees.
    pub notional: f64,
}

impl Fill {
    /// Volume-weighted average price of the fill.
    pub fn avg_price(&self) -> f64 {
        if self.shares > 0.0 {
            self.notional / self.shares
        } else {
            0.0
        }
    }

    /// Worst (last) price touched.
    pub fn worst_price(&self) -> Option<f64> {
        self.executions.last().map(|l| l.price)
    }
}

impl OrderBook {
    /// Build a book from unsorted levels. Levels are sorted and cleaned.
    pub fn new(bids: impl Into<Vec<Level>>, asks: impl Into<Vec<Level>>) -> Self {
        let clean = |v: Vec<Level>| -> Vec<Level> {
            v.into_iter()
                .filter(|l| l.size > 0.0 && l.price > 0.0 && l.price < 1.0)
                .collect()
        };
        let mut bids = clean(bids.into());
        let mut asks = clean(asks.into());
        bids.sort_by(|a, b| b.price.total_cmp(&a.price));
        asks.sort_by(|a, b| a.price.total_cmp(&b.price));
        Self { bids, asks }
    }

    /// Convenience constructor from `(price, size)` tuples.
    pub fn from_tuples(bids: &[(f64, f64)], asks: &[(f64, f64)]) -> Self {
        let to = |s: &[(f64, f64)]| s.iter().map(|&(p, q)| Level::new(p, q)).collect::<Vec<_>>();
        Self::new(to(bids), to(asks))
    }

    pub fn best_bid(&self) -> Option<f64> {
        self.bids.first().map(|l| l.price)
    }

    pub fn best_ask(&self) -> Option<f64> {
        self.asks.first().map(|l| l.price)
    }

    /// Simple midpoint of best bid and best ask.
    pub fn mid(&self) -> Option<f64> {
        Some((self.best_bid()? + self.best_ask()?) / 2.0)
    }

    pub fn spread(&self) -> Option<f64> {
        Some(self.best_ask()? - self.best_bid()?)
    }

    /// Total shares resting on the ask side.
    pub fn ask_depth(&self) -> f64 {
        self.asks.iter().map(|l| l.size).sum()
    }

    /// Total shares resting on the bid side.
    pub fn bid_depth(&self) -> f64 {
        self.bids.iter().map(|l| l.size).sum()
    }

    /// Cost of buying exactly `shares` by sweeping asks. `None` if the book is too thin.
    pub fn buy(&self, shares: f64) -> Option<Fill> {
        sweep(&self.asks, shares)
    }

    /// Proceeds of selling exactly `shares` by sweeping bids. `None` if the book is too thin.
    pub fn sell(&self, shares: f64) -> Option<Fill> {
        sweep(&self.bids, shares)
    }
}

fn sweep(levels: &[Level], shares: f64) -> Option<Fill> {
    if shares <= 0.0 {
        return Some(Fill {
            executions: vec![],
            shares: 0.0,
            notional: 0.0,
        });
    }
    let mut remaining = shares;
    let mut executions = Vec::new();
    let mut notional = 0.0;
    for l in levels {
        if remaining <= 1e-12 {
            break;
        }
        let take = remaining.min(l.size);
        executions.push(Level::new(l.price, take));
        notional += take * l.price;
        remaining -= take;
    }
    if remaining > 1e-9 {
        return None;
    }
    Some(Fill {
        executions,
        shares,
        notional,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> OrderBook {
        OrderBook::from_tuples(
            &[(0.40, 50.0), (0.42, 100.0)],
            &[(0.47, 80.0), (0.45, 100.0)],
        )
    }

    #[test]
    fn sorts_levels() {
        let b = book();
        assert_eq!(b.best_bid(), Some(0.42));
        assert_eq!(b.best_ask(), Some(0.45));
        assert!((b.mid().unwrap() - 0.435).abs() < 1e-12);
        assert!((b.spread().unwrap() - 0.03).abs() < 1e-12);
    }

    #[test]
    fn sweeps_multiple_levels() {
        let f = book().buy(150.0).unwrap();
        assert_eq!(f.executions.len(), 2);
        assert!((f.notional - (100.0 * 0.45 + 50.0 * 0.47)).abs() < 1e-9);
        assert_eq!(f.worst_price(), Some(0.47));
    }

    #[test]
    fn too_thin_returns_none() {
        assert!(book().buy(1_000.0).is_none());
        assert!(book().sell(151.0).is_none());
    }

    #[test]
    fn drops_invalid_levels() {
        let b = OrderBook::from_tuples(&[(0.0, 10.0), (0.3, 0.0)], &[(1.0, 5.0), (0.6, 5.0)]);
        assert!(b.bids.is_empty());
        assert_eq!(b.asks.len(), 1);
    }
}
