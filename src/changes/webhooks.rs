use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};

use hmac::{Hmac, KeyInit, Mac};
use laravel::crypt;
use laravel::http::client::{self, reqwest};
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};
use sha2::Sha256;

use crate::models::{WebhookDelivery, WebhookSubscription};

/// `einundzwanzig.webhooks.auto_disable_after`.
const AUTO_DISABLE_AFTER: i32 = 10;

/// The PHP app's `DeliverWebhookJob`: POST one change to one subscriber, signed with its secret.
#[derive(Queueable)]
pub struct DeliverWebhook {
    pub subscription_id: i64,
    pub delivery_id: i64,
}

#[job(
    name = "App\\Jobs\\DeliverWebhookJob",
    tries = 6,
    backoff = [60.seconds(), 300.seconds(), 1800.seconds(), 7200.seconds(), 21600.seconds()],
)]
impl DeliverWebhook {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let subscription = WebhookSubscription::find(self.subscription_id).await?;
        let delivery = WebhookDelivery::find(self.delivery_id).await?;
        let (Some(subscription), Some(mut delivery)) = (subscription, delivery) else {
            return Ok(());
        };
        if delivery.delivered_at.is_some() {
            return Ok(());
        }

        // Checked again at send time: the URL was public when it was saved, its DNS may not be now.
        // The connection then goes to exactly the addresses checked, so a second lookup can't
        // swap in a private one.
        let Some((host, addresses)) = resolve_public(&subscription.url).await else {
            attempt.fail(laravel::Error::msg("Webhook target blocked by the SSRF guard"));
            return Ok(());
        };

        let body = crate::php::json::encode(&crate::php::json::array_cast(&delivery.payload));
        let timestamp = laravel::now().timestamp().as_second().to_string();
        let secret = crypt::decrypt_string(&subscription.secret)?;
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
        mac.update(format!("{timestamp}.{body}").as_bytes());
        let signature = hex::encode(mac.finalize().into_bytes());
        let event = format!(
            "{}.{}",
            delivery.payload["resource"].as_str().unwrap_or_default(),
            delivery.payload["action"].as_str().unwrap_or_default()
        );

        // Discord and Slack webhook URLs carry their secret in the path; failed deliveries are
        // logged and stored, so errors keep only scheme and host.
        let response = client::post(&subscription.url)
            .redact_url()
            .configure_transport(move |transport| {
                let transport = transport.redirect(reqwest::redirect::Policy::none());
                match &host {
                    Some(host) => transport.resolve_to_addrs(host, &addresses),
                    None => transport,
                }
            })
            .headers([
                ("X-Portal-Event", event.as_str()),
                ("X-Portal-Delivery", &delivery.id.to_string()),
                ("X-Portal-Timestamp", &timestamp),
                ("X-Portal-Signature", &signature),
            ])
            .body(body, "application/json")
            .timeout(10.seconds())
            // Only the status counts; the body is never read, so a receiver can't make the worker
            // buffer an endless answer.
            .stream()
            .await;

        let attempts = delivery.attempts + 1;
        let response = match response {
            Ok(response) => response,
            Err(error) => {
                update!(delivery { attempts }).await?;
                return Err(error.into());
            }
        };

        let status = response.status().as_u16();
        update!(delivery {
            attempts,
            last_response_code: Some(status as i16)
        })
        .await?;
        if !(200..300).contains(&status) {
            return Err(laravel::Error::msg(format!("Webhook delivery received HTTP {status}")));
        }

        update!(delivery {
            delivered_at: Some(crate::php::date::stored_now()?)
        })
        .await?;
        if subscription.consecutive_failures > 0 {
            let mut subscription = subscription;
            update!(subscription {
                consecutive_failures: 0
            })
            .await?;
        }

        Ok(())
    }

    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        if let Some(mut delivery) = WebhookDelivery::find(self.delivery_id).await?
            && delivery.delivered_at.is_none()
        {
            update!(delivery {
                failed_at: Some(crate::php::date::stored_now()?)
            })
            .await?;
        }

        let Some(mut subscription) = WebhookSubscription::find(self.subscription_id).await? else {
            return Ok(());
        };
        let failures = subscription.consecutive_failures + 1;
        update!(subscription {
            consecutive_failures: failures
        })
        .await?;

        if subscription.disabled_at.is_none() && failures >= AUTO_DISABLE_AFTER {
            update!(subscription {
                disabled_at: Some(crate::php::date::stored_now()?)
            })
            .await?;
            tracing::error!(
                subscription_id = subscription.id,
                consecutive_failures = failures,
                "Webhook subscription auto-disabled after repeated failures"
            );
        }

        Ok(())
    }
}

/// The PHP app's `SsrfGuard::isPublicUrl`: an `https` URL whose host resolves only to public
/// addresses. A host that doesn't resolve fails closed.
pub async fn is_public_url(url: &str) -> bool {
    resolve_public(url).await.is_some()
}

/// The URL's host name (`None` for an IP literal) and the public addresses it resolves to.
async fn resolve_public(url: &str) -> Option<(Option<String>, Vec<SocketAddr>)> {
    // PHP compares the scheme as written; the URL parser would lowercase `HTTPS:`.
    if !url.starts_with("https:") {
        return None;
    }

    resolve_public_host(&reqwest::Url::parse(url).ok()?).await
}

/// [`resolve_public`] for a URL whose scheme the caller vetted itself, such as a Nostr profile
/// photo, which may also be `http`.
pub(crate) async fn resolve_public_host(parsed: &reqwest::Url) -> Option<(Option<String>, Vec<SocketAddr>)> {
    let port = parsed.port_or_known_default()?;
    let host = parsed.host_str()?;
    let (name, addresses) = match host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
        Ok(ip) => (None, vec![SocketAddr::new(ip, port)]),
        Err(_) => {
            let domain = host.to_owned();
            let lookup = domain.clone();
            let addresses = tokio::task::spawn_blocking(move || (lookup.as_str(), port).to_socket_addrs())
                .await
                .ok()?
                .ok()?
                .collect::<Vec<_>>();
            (Some(domain), addresses)
        }
    };

    (!addresses.is_empty() && addresses.iter().all(|address| is_public(address.ip()))).then_some((name, addresses))
}

/// Whether an address may receive webhooks. Everything PHP's `FILTER_FLAG_NO_PRIV_RANGE |
/// FILTER_FLAG_NO_RES_RANGE` rejects is rejected, and further: shared address space
/// (100.64.0.0/10), IETF protocol assignments (192.0.0.0/24), multicast, the whole IPv4-compatible
/// block (::/96), NAT64, discard-only, Teredo and 6to4 (which embed an IPv4 address), and site-local
/// IPv6. The documentation and benchmarking ranges stay open as in PHP: they aren't routed on the
/// internet, and the parity harness's webhook sink lives in 203.0.113.0/24.
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(_) => false,
            None => is_public_v6(ip),
        },
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(a == 0
        || a == 10
        || a == 127
        || (a == 100 && (64..128).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..32).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 168)
        || a >= 224)
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    !(s[..6] == [0; 6]
        || (s[0] == 0x64 && s[1] == 0xff9b && (s[2..6] == [0; 4] || s[2] == 1))
        || (s[0] == 0x100 && s[1..4] == [0; 3])
        || (s[0] == 0x2001 && s[1] == 0)
        || s[0] == 0x2002
        || (s[0] & 0xfe00) == 0xfc00
        || (s[0] & 0xffc0) == 0xfe80
        || (s[0] & 0xffc0) == 0xfec0
        || (s[0] & 0xff00) == 0xff00)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_every_range_php_rejects() {
        for ip in [
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "127.0.0.1",
            "0.0.0.0",
            "0.1.2.3",
            "169.254.1.1",
            "240.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fc00::1",
            "fd00::1",
            "fe80::1",
            "febf::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:8.8.8.8",
            "::127.0.0.1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip} must be blocked");
        }
    }

    #[test]
    fn rejects_ranges_php_lets_through() {
        for ip in [
            "100.64.0.1",
            "192.0.0.1",
            "224.0.0.1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "ff02::1",
            "2001::1",
            "100::1",
            "fec0::1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip} must be blocked");
        }
    }

    #[test]
    fn lets_public_and_documentation_addresses_through() {
        for ip in [
            "8.8.8.8",
            "203.0.113.10",
            "198.51.100.1",
            "192.0.2.1",
            "2606:4700::1",
            "2001:db8::1",
        ] {
            assert!(is_public(ip.parse().unwrap()), "{ip} must pass");
        }
    }
}
