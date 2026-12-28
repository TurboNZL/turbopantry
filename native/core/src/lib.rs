//! TurboPantry's rules, in pieces with plain data in and out. What may use what: `amounts` nothing; `method` and `items` amounts; `stock` and `links` both; `kitchen` stock and items; `walk` only the table of shop groups; `map` nothing; `away` and `kitchen` share the days.
//! `app` holds what is going on and `screens` says what is to be seen; the rules know nothing of either.
//! docs/development/NATIVE_PLAN.md says why; native/vectors holds the answers each piece must give.
pub mod amounts;
pub mod app;
pub mod away;
mod groups;
pub mod kitchen;
mod home;
pub mod items;
pub mod links;
pub mod map;
pub mod method;
pub mod model;
pub mod pages;
pub mod screens;
pub mod stock;
mod text;
pub mod voice;
pub mod walk;
pub mod words;

pub use app::Core;
