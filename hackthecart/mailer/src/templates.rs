//! Pre-rendered HTML for each email type

use crate::EmailMessage;

pub fn welcome(to: String, display_name: &str) -> EmailMessage {
    EmailMessage {
        from: "HackTheCart <noreply@hackthecart.app>".into(),
        to: vec![to],
        subject: format!("Welcome to HackTheCart, {}!", display_name),
        html: format!(r#"<!doctype html><html><body style="background:#0a0a0b;color:#e8e8ec;font-family:Inter,sans-serif;padding:40px">
            <h1 style="color:#38bdf8">Welcome to HackTheCart</h1>
            <p>Hi {},</p>
            <p>HackTheCart tracks grocery prices across 100+ stores near you.</p>
            <p><a href="https://hackthecart.app/basket" style="background:#38bdf8;color:#001825;padding:12px 20px;border-radius:8px;text-decoration:none">Build your first basket</a></p>
        </body></html>"#, display_name),
        text: Some(format!("Welcome to HackTheCart, {}! Get started: https://hackthecart.app/basket", display_name)),
        reply_to: Some("support@hackthecart.app".into()),
    }
}

pub fn magic_link(to: String, link: &str) -> EmailMessage {
    EmailMessage {
        from: "HackTheCart <noreply@hackthecart.app>".into(),
        to: vec![to],
        subject: "Your HackTheCart login link".into(),
        html: format!(r#"<!doctype html><html><body style="background:#0a0a0b;color:#e8e8ec;font-family:Inter,sans-serif;padding:40px">
            <h1 style="color:#38bdf8">Sign in to HackTheCart</h1>
            <p>Click the link below to sign in. This link expires in 15 minutes.</p>
            <p><a href="{}" style="background:#38bdf8;color:#001825;padding:12px 20px;border-radius:8px;text-decoration:none">Sign in</a></p>
            <p style="color:#8b8b95;font-size:12px">If you didn't request this, ignore this email.</p>
        </body></html>"#, link),
        text: Some(format!("Sign in to HackTheCart: {}", link)),
        reply_to: None,
    }
}

pub fn price_alert(to: String, product_name: &str, old_cents: i64, new_cents: i64, store: &str, url: &str) -> EmailMessage {
    let old_dollars = old_cents as f64 / 100.0;
    let new_dollars = new_cents as f64 / 100.0;
    let savings = old_cents - new_cents;
    let savings_pct = (savings as f64 / old_cents as f64) * 100.0;

    EmailMessage {
        from: "HackTheCart Alerts <alerts@hackthecart.app>".into(),
        to: vec![to],
        subject: format!("Price drop: {} - ${:.2}", product_name, new_dollars),
        html: format!(r#"<!doctype html><html><body style="background:#0a0a0b;color:#e8e8ec;font-family:Inter,sans-serif;padding:40px">
            <h1 style="color:#4ade80">Price drop alert</h1>
            <h2>{}</h2>
            <p>At <strong>{}</strong></p>
            <p style="font-size:24px"><strong>${:.2}</strong> <span style="text-decoration:line-through;color:#8b8b95">${:.2}</span></p>
            <p style="color:#4ade80">Save ${:.2} ({:.0}% off)</p>
            <p><a href="{}" style="background:#38bdf8;color:#001825;padding:12px 20px;border-radius:8px;text-decoration:none">View deal</a></p>
        </body></html>"#, product_name, store, new_dollars, old_dollars, savings as f64 / 100.0, savings_pct, url),
        text: Some(format!("{}: ${:.2} (was ${:.2}) at {}. {}", product_name, new_dollars, old_dollars, store, url)),
        reply_to: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn welcome_email_has_user_name() {
        let msg = welcome("test@example.com".into(), "Alice");
        assert_eq!(msg.to, vec!["test@example.com"]);
        assert!(msg.subject.contains("Alice"));
        assert!(msg.html.contains("Alice"));
    }

    #[test]
    fn magic_link_includes_url() {
        let url = "https://hackthecart.app/verify?token=abc123";
        let msg = magic_link("test@example.com".into(), url);
        assert!(msg.html.contains(url));
        assert_eq!(msg.to, vec!["test@example.com"]);
    }

    #[test]
    fn price_alert_calculates_savings() {
        let msg = price_alert(
            "user@example.com".into(),
            "Eggs",
            500,
            350,
            "HEB",
            "https://example.com/eggs",
        );
        assert!(msg.html.contains("$3.50"));
        assert!(msg.html.contains("$5.00"));
        assert!(msg.html.contains("30%") || msg.html.contains("1.50"));
    }
}
