//! The five strategies. Each module is self-contained: inputs are plain order
//! books / prices, outputs are fully-costed trade plans, no network I/O.

pub mod cross_venue;
pub mod dutch_book;
pub mod fair_value;
pub mod market_maker;
pub mod negrisk;
