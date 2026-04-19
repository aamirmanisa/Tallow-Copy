use reqwest::Client;
use crate::config::Config;

pub fn build_proxied_client(config: &Config) -> Client {
    let proxy = reqwest::Proxy::all(&config.proxy_url)
        .unwrap_or_else(|_| reqwest::Proxy::all("socks5://127.0.0.1:9050").unwrap());
    Client::builder()
        .proxy(proxy)
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .build()
        .unwrap_or_else(|_| Client::new())
}
