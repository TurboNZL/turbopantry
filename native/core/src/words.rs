//! Small texts: timers, minutes, and the pairing code. From the web's timers.ts and pairCode.ts.
use crate::text::{is_space, round_to, trim};
use base64::{alphabet::URL_SAFE, engine::{general_purpose::NO_PAD, DecodePaddingMode, GeneralPurpose}, Engine};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// "4:05", "1:00:00"
pub fn clock(seconds: f64) -> String { let s = seconds.ceil().max(0.0) as u64; let (h, m, r) = (s / 3600, s % 3600 / 60, s % 60); if h > 0 { format!("{h}:{m:02}:{r:02}") } else { format!("{m}:{r:02}") } }
/// "20 min", "1 h 30 min", "45 s"
pub fn spoken(seconds: f64) -> String {
    if seconds < 60.0 { return format!("{seconds} s"); }
    let h = (seconds / 3600.0).floor(); let m = round_to(seconds % 3600.0 / 60.0, 2.0); let mm = if m.fract() == 0.0 { m.to_string() } else { format!("{}½", m.floor()) };
    if h > 0.0 { format!("{h} h{}", if m > 0.0 { format!(" {mm} min") } else { String::new() }) } else { format!("{mm} min") }
}
/// "45 min", "1 h 5 min"
pub fn minutes(m: f64) -> String { if m >= 60.0 { let r = m % 60.0; format!("{} h{}", (m / 60.0).floor(), if r > 0.0 { format!(" {r} min") } else { String::new() }) } else { format!("{m} min") } }

/// Cloudflare Access' service token.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Access { pub id: String, pub secret: String }
/// Where the server is and how to get in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Server { pub url: String, pub token: String, #[serde(default, skip_serializing_if = "Option::is_none")] pub access: Option<Access> }

/// What a TP1- code holds, or None when it is not one or is damaged. The code is the credentials: never log it.
pub fn decode_pair_code(raw: &str) -> Option<Server> {
    let code: String = raw.chars().filter(|c| !is_space(*c)).collect();
    let bytes = GeneralPurpose::new(&URL_SAFE, NO_PAD.with_decode_padding_mode(DecodePaddingMode::Indifferent).with_decode_allow_trailing_bits(true)).decode(code.strip_prefix("TP1-")?.replace('+', "-").replace('/', "_")).ok()?;
    #[derive(Deserialize)] struct Raw { u: String, t: String, i: Option<String>, s: Option<String> }
    let r: Raw = serde_json::from_slice(&bytes).ok()?; if r.t.is_empty() { return None; }
    let url = tidy_address(&r.u)?;
    Some(Server { url, token: r.t, access: r.i.zip(r.s).filter(|(i, s)| !i.is_empty() && !s.is_empty()).map(|(id, secret)| Access { id, secret }) })
}
/// Without the slash at the end; None when it is no web address. Empty stays empty.
/// Whether an address only works at home: a private number, a name of the home network, or this machine.
pub fn only_at_home(url: &str) -> bool {
    let host = url.split("://").last().unwrap_or("").split('/').next().unwrap_or("").rsplit_once(':').filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit())).map_or_else(|| url.split("://").last().unwrap_or("").split('/').next().unwrap_or(""), |(h, _)| h).trim_matches(['[', ']']).to_lowercase();
    let n: Vec<u8> = host.split('.').filter_map(|x| x.parse().ok()).collect(); if host.split('.').count() == 4 && n.len() == 4 { return matches!((n[0], n[1]), (10 | 127, _) | (192, 168) | (172, 16..=31) | (169, 254)); }
    host.starts_with("fe80:") || host.starts_with("fd") && host.contains(':') || host == "::1" || !host.contains('.') && !host.contains(':') || [".local", ".lan", ".home", ".home.arpa", ".internal"].iter().any(|e| host.ends_with(e))
}
pub fn tidy_address(url: &str) -> Option<String> {
    let u = trim(url).trim_end_matches('/'); let low = u.to_ascii_lowercase(); let host = low.strip_prefix("https://").or_else(|| low.strip_prefix("http://"));
    (u.is_empty() || host.is_some_and(|h| h.starts_with(|c| c != '/' && !is_space(c)))).then(|| u.into())
}
pub fn encode_pair_code(s: &Server) -> String {
    let access = s.access.as_ref().filter(|a| !a.id.is_empty() && !a.secret.is_empty()).map(|a| format!(",\"i\":{},\"s\":{}", json!(a.id), json!(a.secret))).unwrap_or_default();
    format!("TP1-{}", GeneralPurpose::new(&URL_SAFE, NO_PAD).encode(format!("{{\"u\":{},\"t\":{}{access}}}", json!(s.url), json!(s.token))))
}
