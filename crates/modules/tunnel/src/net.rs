//! Bağlı ağların adı ve ağ testi.

use serde::Serialize;
use std::net::{IpAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

use windows::Win32::Networking::NetworkListManager::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use winloom_core::{http, t, win};

/// Bağlı ağların Windows'taki adı (kablosuzda ağın kendi adı); tünelin kendi arayüzü sayılmaz.
pub fn networks() -> Vec<String> {
    win::com();
    let read = || -> windows::core::Result<Vec<String>> {
        let mut out = Vec::new();
        unsafe {
            let m: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL)?;
            let list = m.GetNetworks(NLM_ENUM_NETWORK_CONNECTED)?;
            loop {
                let mut one = [None];
                let mut n = 0;
                list.Next(&mut one, Some(&mut n))?;
                let Some(net) = one[0].take().filter(|_| n == 1) else { break };
                out.push(net.GetName()?.to_string());
            }
        }
        Ok(out)
    };
    let mut names = read().unwrap_or_default();
    names.retain(|n| !n.eq_ignore_ascii_case("tunnel"));
    names.sort();
    names.dedup();
    names
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Ok,
    Bad,
    Skipped,
}

#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub id: &'static str,
    pub verdict: Verdict,
    pub detail: String,
    pub ms: Option<u64>,
}

/// Sırayla bakar: internet, DNS, engelli site, sunucu. Her adım bitince `done`a verilir.
pub fn test(site: &str, server: Option<&str>, done: impl Fn(Step)) {
    let add = |id, r: Result<String, String>, start: Instant| {
        done(match r {
            Ok(detail) => Step { id, verdict: Verdict::Ok, detail, ms: Some(start.elapsed().as_millis() as u64) },
            Err(detail) => Step { id, verdict: Verdict::Bad, detail, ms: None },
        });
    };
    let five = Duration::from_secs(5);

    let start = Instant::now();
    add("internet", crate::engine::dial("1.1.1.1:443", five).or_else(|_| crate::engine::dial("8.8.8.8:443", five)).map(|_| String::new()), start);

    let start = Instant::now();
    add("dns", dns(site), start);

    let start = Instant::now();
    let opened = http::get(&format!("https://{site}/"), 4 << 20).map(|b| format!("{} KB", b.len() / 1024));
    // Sitenin kendisi "403" dese de bağlantı kurulmuş demektir: engel yok.
    add("site", opened.or_else(|e| if e.starts_with("http status") { Ok(e) } else { Err(e) }), start);

    match server {
        Some(s) => {
            let start = Instant::now();
            add("server", crate::engine::dial(s, five).map(|_| s.to_string()), start);
        }
        None => done(Step { id: "server", verdict: Verdict::Skipped, detail: t!("no link saved", "kayıtlı bağlantı yok").into(), ms: None }),
    }
}

/// Bilgisayarın DNS cevabını HTTPS üzerinden alınanla karşılaştırır: engelleyen ağ başka bir adres verir.
fn dns(site: &str) -> Result<String, String> {
    let here: Vec<IpAddr> = (site, 443).to_socket_addrs().map_err(|_| t!("the name did not resolve", "ad çözülemedi").to_string())?.map(|a| a.ip()).collect();
    let first = here.first().map(|i| i.to_string()).unwrap_or_default();
    let local = |ip: &IpAddr| match ip {
        IpAddr::V4(v) => v.is_loopback() || v.is_private() || v.is_unspecified(),
        IpAddr::V6(v) => v.is_loopback() || v.is_unspecified(),
    };
    if here.iter().any(local) {
        return Err(format!("{} {first}", t!("the network answers with its own address:", "ağ kendi adresini veriyor:")));
    }
    let Ok(v) = http::json(&format!("https://1.1.1.1/dns-query?name={}&type=A&ct=application/dns-json", http::encode(site))) else {
        return Ok(first);
    };
    let real: Vec<IpAddr> = v["Answer"].as_array().into_iter().flatten().filter_map(|a| a["data"].as_str()?.parse().ok()).collect();
    // Büyük siteler yere göre farklı adres verir; aynı /16'da tek ortak adres yeter.
    let near = |a: &IpAddr, b: &IpAddr| matches!((a, b), (IpAddr::V4(a), IpAddr::V4(b)) if a.octets()[..2] == b.octets()[..2]);
    let v4: Vec<&IpAddr> = here.iter().filter(|i| i.is_ipv4()).collect();
    if real.is_empty() || v4.is_empty() || v4.iter().any(|a| real.iter().any(|b| near(a, b))) {
        Ok(first)
    } else {
        Err(format!("{} {first}", t!("a different address than the real one:", "gerçeğinden farklı bir adres:")))
    }
}
