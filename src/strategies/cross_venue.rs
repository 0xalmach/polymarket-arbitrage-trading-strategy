//! # Strategy 3: Cross-venue arbitrage (Polymarket ⇄ Kalshi)
//!
//! The same real-world event is often listed on several venues with **separate
//! order books and separate fee schedules**. If
//!
//! `ask_YES(A) + ask_NO(B) + fee_A + fee_B < 1`
//!
//! then holding YES on A and NO on B pays exactly 1 whatever happens – *provided
//! both venues resolve the event the same way*. That proviso is the real risk:
//! venues word their rules differently (sources, cut-off times, "announced" vs
//! "effective"), so a sensible bot demands an extra **resolution-risk buffer**
//! per set on top of fees.
//!
//! Capital is also split: each venue must be pre-funded, and the position cannot
//! be merged early – capital is locked until both venues settle.

use crate::basket::{buy_basket, BasketConfig, BasketTrade, Leg};
use crate::book::OrderBook;
use crate::fees::FeeModel;

/// One venue's view of a binary event.
#[derive(Clone, Debug)]
pub struct Venue {
    pub name: String,
    pub yes: OrderBook,
    pub no: OrderBook,
    pub fee: FeeModel,
}

impl Venue {
    pub fn new(name: impl Into<String>, yes: OrderBook, no: OrderBook, fee: FeeModel) -> Self {
        Self {
            name: name.into(),
            yes,
            no,
            fee,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Opportunity {
    /// Venue where YES is bought.
    pub yes_venue: String,
    /// Venue where NO is bought.
    pub no_venue: String,
    pub trade: BasketTrade,
}

/// Config: the basket limits plus a resolution-risk buffer.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub basket: BasketConfig,
    /// Extra USDC per set demanded for rule-mismatch risk (added to `min_profit_per_set`).
    pub resolution_buffer: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            basket: BasketConfig::default(),
            resolution_buffer: 0.01,
        }
    }
}

/// Try both pairings (YES@A + NO@B, YES@B + NO@A) and return the better one.
pub fn scan(a: &Venue, b: &Venue, cfg: Config) -> Option<Opportunity> {
    let basket = BasketConfig {
        min_profit_per_set: cfg.basket.min_profit_per_set + cfg.resolution_buffer,
        ..cfg.basket
    };
    let try_pair = |y: &Venue, n: &Venue| {
        let legs = [
            Leg::new(format!("YES @ {}", y.name), &y.yes, y.fee),
            Leg::new(format!("NO @ {}", n.name), &n.no, n.fee),
        ];
        buy_basket(&legs, 1.0, basket).map(|trade| Opportunity {
            yes_venue: y.name.clone(),
            no_venue: n.name.clone(),
            trade,
        })
    };
    match (try_pair(a, b), try_pair(b, a)) {
        (Some(x), Some(y)) => Some(if x.trade.profit >= y.trade.profit {
            x
        } else {
            y
        }),
        (x, y) => x.or(y),
    }
}
