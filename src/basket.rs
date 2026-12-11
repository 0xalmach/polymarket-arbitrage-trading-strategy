//! Generic "basket" arbitrage engine.
//!
//! Three of the five strategies reduce to the same question:
//!
//! > *Can I buy (or mint-and-sell) a basket of tokens whose combined payout is
//! > fixed, for less than that payout after fees?*
//!
//! | strategy            | basket                       | payout per set |
//! |---------------------|------------------------------|----------------|
//! | Dutch book (buy)    | YES + NO                     | 1              |
//! | NegRisk (buy YES)   | YES₁ + … + YESₙ              | 1              |
//! | NegRisk (buy NO)    | NO₁ + … + NOₙ                | n − 1          |
//! | Cross-venue         | YES on venue A + NO on B     | 1              |
//!
//! The engine walks every leg's ladder **level by level**, taking the largest
//! step all legs can fill at their current price, and stops as soon as the
//! *marginal* set is no longer profitable by at least `min_profit_per_set`.
//! Because ask ladders are non-decreasing, this greedy walk is optimal for the
//! fee-free case and a tight approximation with probability-weighted fees.

use crate::book::{Fill, Level, OrderBook};
use crate::fees::FeeModel;

/// One leg of a basket: an order book plus the fee schedule of its venue.
#[derive(Clone, Debug)]
pub struct Leg<'a> {
    pub label: String,
    pub book: &'a OrderBook,
    pub fee: FeeModel,
}

impl<'a> Leg<'a> {
    pub fn new(label: impl Into<String>, book: &'a OrderBook, fee: FeeModel) -> Self {
        Self {
            label: label.into(),
            book,
            fee,
        }
    }
}

/// Risk / sizing limits for a basket scan.
#[derive(Clone, Copy, Debug)]
pub struct BasketConfig {
    /// Maximum number of complete sets to trade.
    pub max_sets: f64,
    /// Minimum *marginal* profit per set (USDC) required to keep walking the book.
    /// Acts as a buffer for latency, partial fills and resolution risk.
    pub min_profit_per_set: f64,
}

impl Default for BasketConfig {
    fn default() -> Self {
        Self {
            max_sets: 1_000.0,
            min_profit_per_set: 0.005,
        }
    }
}

/// Execution plan for one leg.
#[derive(Clone, Debug)]
pub struct LegFill {
    pub label: String,
    pub fill: Fill,
    pub fee: f64,
}

/// A fully-costed basket trade.
#[derive(Clone, Debug)]
pub struct BasketTrade {
    /// Number of complete sets.
    pub sets: f64,
    pub legs: Vec<LegFill>,
    /// USDC paid for buys, or the minting cost for mint-and-sell.
    pub cost: f64,
    /// Total taker fees across legs.
    pub fees: f64,
    /// Guaranteed USDC received (redemption value, or sale proceeds).
    pub payout: f64,
    /// `payout − cost − fees`.
    pub profit: f64,
}

impl BasketTrade {
    /// Return on capital deployed.
    pub fn roi(&self) -> f64 {
        let capital = self.cost + self.fees;
        if capital > 0.0 {
            self.profit / capital
        } else {
            0.0
        }
    }

    /// Profit per complete set.
    pub fn profit_per_set(&self) -> f64 {
        if self.sets > 0.0 {
            self.profit / self.sets
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy)]
enum Side {
    Buy,
    Sell,
}

/// Buy one share of every leg; each complete set is redeemable for `payout_per_set`.
pub fn buy_basket(legs: &[Leg<'_>], payout_per_set: f64, cfg: BasketConfig) -> Option<BasketTrade> {
    let sets = walk(legs, Side::Buy, cfg, |marginal_cost| {
        payout_per_set - marginal_cost
    })?;
    let mut out = Vec::with_capacity(legs.len());
    let (mut cost, mut fees) = (0.0, 0.0);
    for leg in legs {
        let fill = leg.book.buy(sets)?;
        let fee = leg.fee.fill_fee(&fill);
        cost += fill.notional;
        fees += fee;
        out.push(LegFill {
            label: leg.label.clone(),
            fill,
            fee,
        });
    }
    let payout = payout_per_set * sets;
    let profit = payout - cost - fees;
    (profit > 0.0).then_some(BasketTrade {
        sets,
        legs: out,
        cost,
        fees,
        payout,
        profit,
    })
}

/// Mint complete sets for `mint_cost_per_set` (1 USDC on Polymarket via the CTF
/// `splitPosition`) and sell every leg into the bids.
pub fn mint_and_sell(
    legs: &[Leg<'_>],
    mint_cost_per_set: f64,
    cfg: BasketConfig,
) -> Option<BasketTrade> {
    let sets = walk(legs, Side::Sell, cfg, |marginal_proceeds| {
        marginal_proceeds - mint_cost_per_set
    })?;
    let mut out = Vec::with_capacity(legs.len());
    let (mut proceeds, mut fees) = (0.0, 0.0);
    for leg in legs {
        let fill = leg.book.sell(sets)?;
        let fee = leg.fee.fill_fee(&fill);
        proceeds += fill.notional;
        fees += fee;
        out.push(LegFill {
            label: leg.label.clone(),
            fill,
            fee,
        });
    }
    let cost = mint_cost_per_set * sets;
    let profit = proceeds - cost - fees;
    (profit > 0.0).then_some(BasketTrade {
        sets,
        legs: out,
        cost,
        fees,
        payout: proceeds,
        profit,
    })
}

/// Walk all ladders in lock-step. `edge(marginal)` returns the profit of one more
/// set given the marginal (fee-inclusive) cost for buys or proceeds for sells.
fn walk(legs: &[Leg<'_>], side: Side, cfg: BasketConfig, edge: impl Fn(f64) -> f64) -> Option<f64> {
    if legs.is_empty() || cfg.max_sets <= 0.0 {
        return None;
    }
    let ladders: Vec<&[Level]> = legs
        .iter()
        .map(|l| match side {
            Side::Buy => l.book.asks.as_slice(),
            Side::Sell => l.book.bids.as_slice(),
        })
        .collect();
    let mut idx = vec![0usize; legs.len()];
    let mut left: Vec<f64> = ladders
        .iter()
        .map(|l| l.first().map_or(0.0, |x| x.size))
        .collect();
    let mut sets = 0.0;

    loop {
        if ladders.iter().zip(&idx).any(|(l, &i)| i >= l.len()) {
            break;
        }
        let marginal: f64 = legs
            .iter()
            .zip(&ladders)
            .zip(&idx)
            .map(|((leg, lad), &i)| {
                let p = lad[i].price;
                match side {
                    Side::Buy => p + leg.fee.per_share(p),
                    Side::Sell => p - leg.fee.per_share(p),
                }
            })
            .sum();
        if edge(marginal) < cfg.min_profit_per_set {
            break;
        }
        let step = left
            .iter()
            .cloned()
            .fold(f64::INFINITY, f64::min)
            .min(cfg.max_sets - sets);
        if step <= 1e-12 {
            break;
        }
        sets += step;
        for (k, lad) in ladders.iter().enumerate() {
            left[k] -= step;
            if left[k] <= 1e-12 {
                idx[k] += 1;
                left[k] = lad.get(idx[k]).map_or(0.0, |x| x.size);
            }
        }
        if cfg.max_sets - sets <= 1e-12 {
            break;
        }
    }
    (sets > 0.0).then_some(sets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_at_marginal_breakeven() {
        // level 1: 0.45 + 0.50 = 0.95 (edge 0.05) for 100 sets
        // level 2: 0.49 + 0.50 = 0.99 (edge 0.01) below 0.02 buffer -> excluded
        let yes = OrderBook::from_tuples(&[], &[(0.45, 100.0), (0.49, 500.0)]);
        let no = OrderBook::from_tuples(&[], &[(0.50, 1_000.0)]);
        let legs = [
            Leg::new("YES", &yes, FeeModel::Zero),
            Leg::new("NO", &no, FeeModel::Zero),
        ];
        let cfg = BasketConfig {
            max_sets: 10_000.0,
            min_profit_per_set: 0.02,
        };
        let t = buy_basket(&legs, 1.0, cfg).unwrap();
        assert!((t.sets - 100.0).abs() < 1e-9);
        assert!((t.profit - 5.0).abs() < 1e-9);
    }

    #[test]
    fn respects_max_sets() {
        let yes = OrderBook::from_tuples(&[], &[(0.40, 1_000.0)]);
        let no = OrderBook::from_tuples(&[], &[(0.40, 1_000.0)]);
        let legs = [
            Leg::new("YES", &yes, FeeModel::Zero),
            Leg::new("NO", &no, FeeModel::Zero),
        ];
        let t = buy_basket(
            &legs,
            1.0,
            BasketConfig {
                max_sets: 25.0,
                min_profit_per_set: 0.0,
            },
        )
        .unwrap();
        assert!((t.sets - 25.0).abs() < 1e-9);
    }

    #[test]
    fn mint_and_sell_profits_from_rich_bids() {
        let yes = OrderBook::from_tuples(&[(0.56, 200.0)], &[]);
        let no = OrderBook::from_tuples(&[(0.47, 120.0)], &[]);
        let legs = [
            Leg::new("YES", &yes, FeeModel::Zero),
            Leg::new("NO", &no, FeeModel::Zero),
        ];
        let t = mint_and_sell(&legs, 1.0, BasketConfig::default()).unwrap();
        assert!((t.sets - 120.0).abs() < 1e-9);
        assert!((t.profit - 0.03 * 120.0).abs() < 1e-9);
    }

    #[test]
    fn no_trade_when_fairly_priced() {
        let yes = OrderBook::from_tuples(&[], &[(0.51, 100.0)]);
        let no = OrderBook::from_tuples(&[], &[(0.50, 100.0)]);
        let legs = [
            Leg::new("YES", &yes, FeeModel::Zero),
            Leg::new("NO", &no, FeeModel::Zero),
        ];
        assert!(buy_basket(&legs, 1.0, BasketConfig::default()).is_none());
    }
}
