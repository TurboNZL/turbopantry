//! TurboPantry's rules, in pieces with plain data in and out. What may use what: `amounts` nothing; `method` and `items` amounts; `stock` and `links` both.
//! docs/development/NATIVE_PLAN.md says why; native/vectors holds the answers each piece must give.
pub mod amounts;
mod groups;
pub mod items;
pub mod links;
pub mod method;
pub mod stock;
mod text;
pub mod words;
