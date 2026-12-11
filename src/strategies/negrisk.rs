//! # Strategy 2: NegRisk multi-outcome rebalancing
//!
//! Polymarket groups mutually-exclusive outcomes ("Who wins the election?",
//! "Fed decision: cut 25 / cut 50 / hold / hike") into a **NegRisk** event. Exactly
//! one outcome resolves YES, so:
//!
//! * one YES of **every** outcome is worth exactly **1 USDC**
//!   → if `Σ ask(YESᵢ) + fees < 1`, buy the full YES basket;
//! * one NO of **every** outcome is worth exactly **n − 1 USDC**
//!   → if `Σ ask(NOᵢ) + fees < n − 1`, buy the full NO basket.
//!   (The NegRisk adapter can also `convertPositions` NO → YES + USDC, which is
//!   why NO prices across outcomes are economically linked.)
//!
//! With many outcomes the individual books are thin and quoted independently, so
//! the **sum** drifts away from its fair value far more often than in binary
//! markets: every outcome adds its own half-spread and its own stale quote.

use crate::basket::{buy_basket, BasketConfig, BasketTrade, Leg};
use crate::book::OrderBook;
use crate::fees::FeeModel;

/// One outcome of a NegRisk event.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub name: String,
    pub yes: OrderBook,
    pub no: OrderBook,
}

impl Outcome {
    pub fn new(name: impl Into<String>, yes: OrderBook, no: OrderBook) -> Self {
        Self {
            name: name.into(),
            yes,
            no,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basket {
    /// Buy YES on every outcome; pays 1.
    AllYes,
    /// Buy NO on every outcome; pays n − 1.
    AllNo,
}

#[derive(Clone, Debug)]
pub struct Opportunity {
    pub basket: Basket,
    pub trade: BasketTrade,
}

/// Top-of-book "overround" diagnostics.
#[derive(Clone, Copy, Debug)]
pub struct Diagnostics {
    pub outcomes: usize,
    /// `Σ best ask(YES)` – fair value 1.
    pub yes_ask_sum: f64,
    /// `Σ best ask(NO)` – fair value n − 1.
    pub no_ask_sum: f64,
}

pub fn diagnostics(event: &[Outcome]) -> Option<Diagnostics> {
    let yes_ask_sum = event
        .iter()
        .map(|o| o.yes.best_ask())
        .sum::<Option<f64>>()?;
    let no_ask_sum = event.iter().map(|o| o.no.best_ask()).sum::<Option<f64>>()?;
    Some(Diagnostics {
        outcomes: event.len(),
        yes_ask_sum,
        no_ask_sum,
    })
}

/// Scan both baskets and return the more profitable, if any.
pub fn scan(event: &[Outcome], fee: FeeModel, cfg: BasketConfig) -> Option<Opportunity> {
    if event.len() < 2 {
        return None;
    }
    let n = event.len() as f64;
    let yes: Vec<Leg> = event
        .iter()
        .map(|o| Leg::new(format!("YES {}", o.name), &o.yes, fee))
        .collect();
    let no: Vec<Leg> = event
        .iter()
        .map(|o| Leg::new(format!("NO {}", o.name), &o.no, fee))
        .collect();

    let a = buy_basket(&yes, 1.0, cfg).map(|trade| Opportunity {
        basket: Basket::AllYes,
        trade,
    });
    let b = buy_basket(&no, n - 1.0, cfg).map(|trade| Opportunity {
        basket: Basket::AllNo,
        trade,
    });
    match (a, b) {
        (Some(a), Some(b)) => Some(if a.trade.profit >= b.trade.profit {
            a
        } else {
            b
        }),
        (a, b) => a.or(b),
    }
}
