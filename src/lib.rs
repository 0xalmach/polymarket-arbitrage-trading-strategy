//! # polymarket-strategies
//!
//! A dependency-free research toolkit for five competitive Polymarket
//! strategies. Every strategy is a pure function from order books / prices to
//! a fully-costed trade plan, so it can be unit-tested, back-tested and plugged
//! into any execution layer.
//!
//! | # | module | idea |
//! |---|--------|------|
//! | 1 | [`strategies::dutch_book`]   | YES + NO ≠ 1 inside one binary market |
//! | 2 | [`strategies::negrisk`]      | Σ YES ≠ 1 across a multi-outcome event |
//! | 3 | [`strategies::cross_venue`]  | same event priced differently on two venues |
//! | 4 | [`strategies::fair_value`]   | stale quotes on 5/15-min crypto up/down markets |
//! | 5 | [`strategies::market_maker`] | inventory-aware quoting that farms liquidity rewards |

pub mod basket;
pub mod book;
pub mod demo;
pub mod fees;
pub mod math;
pub mod report;
pub mod scenarios;
pub mod strategies;

pub use basket::{BasketConfig, BasketTrade, Leg};
pub use book::{Fill, Level, OrderBook};
pub use fees::FeeModel;
