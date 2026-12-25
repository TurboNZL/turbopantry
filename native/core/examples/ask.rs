//! The core on a pipe, for tests from any language: a line `["name", {args}]` in, a line of answer out.
use std::io::{stdin, stdout, BufRead, Write};
fn main() {
    let mut c = pantry_core::Core::default(); let mut out = stdout().lock();
    for l in stdin().lock().lines().map_while(Result::ok) { let v: serde_json::Value = serde_json::from_str(&l).expect("json"); writeln!(out, "{}", c.call(v[0].as_str().unwrap_or(""), &v[1].to_string())).and_then(|_| out.flush()).expect("pipe"); }
}
