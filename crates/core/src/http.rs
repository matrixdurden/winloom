//! Ağ istekleri: Windows'un kendi TLS'i (schannel) ve sertifika deposuyla.

use sha2::{Digest, Sha256};
use std::sync::OnceLock;
use std::time::Duration;

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(180)))
            .user_agent("winloom")
            .build()
            .into()
    })
}

/// En çok `limit` bayt okur.
pub fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut r = agent().get(url).call().map_err(|e| e.to_string())?;
    r.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| e.to_string())
}

pub fn text(url: &str) -> Result<String, String> {
    get(url, 8 << 20).map(|b| String::from_utf8_lossy(&b).into_owned())
}

pub fn json(url: &str) -> Result<serde_json::Value, String> {
    serde_json::from_slice(&get(url, 8 << 20)?).map_err(|e| e.to_string())
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// `checksums.txt` biçimindeki metinden dosyanın özeti.
pub fn checksum_of<'a>(sums: &'a str, file: &str) -> Option<&'a str> {
    sums.lines().find_map(|l| {
        let (sum, name) = l.split_once(char::is_whitespace)?;
        (name.trim().trim_start_matches('*') == file).then_some(sum)
    })
}

/// Adresteki metni sorgu parçası olarak yazar.
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn ozet_listesi() {
        let s = "abc  a.exe\ndef *b.exe\n";
        assert_eq!(super::checksum_of(s, "b.exe"), Some("def"));
        assert_eq!(super::checksum_of(s, "c.exe"), None);
        assert_eq!(super::encode("a b&ç"), "a%20b%26%C3%A7");
    }
}
