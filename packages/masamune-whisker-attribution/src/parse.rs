//! Pure parsing of the native attribution answers.

/// Longest Analytics user property value (Firebase Analytics / GA4 limit).
pub const MAX_VALUE_LEN: usize = 36;

/// Prefix of the user property value, shared with Shinogi's `ad:<campaign>` variants.
pub const VALUE_PREFIX: &str = "ad:";

/// `source` of an Apple Ads install resolved through AdServices.
pub const APPLE_ADS_SOURCE: &str = "apple_ads";

/// The campaign an install came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribution {
    /// Where the install came from: `utm_source` on Android, `apple_ads` on iOS.
    pub source: String,
    /// The campaign: `utm_campaign` on Android, the Apple Ads campaign ID on iOS.
    pub campaign: String,
}

impl Attribution {
    /// The user property value, `ad:<campaign>`.
    pub fn value(&self) -> String {
        format!("{VALUE_PREFIX}{}", self.campaign)
    }

    /// Whether [`Self::value`] fits an Analytics user property.
    pub fn fits(&self) -> bool {
        self.value().chars().count() <= MAX_VALUE_LEN
    }
}

/// Reads `utm_source` / `utm_campaign` from a Google Play install referrer
/// (`utm_source=google&utm_medium=cpc&utm_campaign=P-1`).
///
/// Organic installs (`utm_medium=organic`), referrers without a campaign and the
/// `(not set)` placeholder return `None`.
pub fn parse_install_referrer(referrer: &str) -> Option<Attribution> {
    // A referrer escaped once more than usual (`utm_source%3D..%26..`) is decoded first.
    let referrer = if referrer.contains('=') {
        referrer.trim().to_owned()
    } else {
        percent_decode(referrer.trim())
    };
    let mut source = None;
    let mut medium = None;
    let mut campaign = None;
    for pair in referrer.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = percent_decode(value);
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        match percent_decode(key).trim() {
            "utm_source" => source = Some(value.to_owned()),
            "utm_medium" => medium = Some(value.to_owned()),
            "utm_campaign" => campaign = Some(value.to_owned()),
            _ => {}
        }
    }
    if medium.as_deref() == Some("organic") {
        return None;
    }
    let campaign = campaign.filter(|c| c != "(not set)")?;
    Some(Attribution {
        source: source.unwrap_or_else(|| "unknown".to_owned()),
        campaign,
    })
}

/// Reads the campaign of an Apple Ads attribution record
/// (`{"attribution": true, "campaignId": 1234567890, ...}`).
///
/// Installs that Apple Ads did not attribute (`"attribution": false`) return `None`.
pub fn parse_apple_ads(record: &str) -> Option<Attribution> {
    let record: serde_json::Value = serde_json::from_str(record).ok()?;
    if record.get("attribution").and_then(|v| v.as_bool()) != Some(true) {
        return None;
    }
    let campaign = match record.get("campaignId")? {
        serde_json::Value::Number(id) => id.to_string(),
        serde_json::Value::String(id) if !id.trim().is_empty() => id.trim().to_owned(),
        _ => return None,
    };
    Some(Attribution {
        source: APPLE_ADS_SOURCE.to_owned(),
        campaign,
    })
}

/// Decodes `%XX` escapes and `+` (form encoding). Invalid escapes are kept as they are.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                (Some(high), Some(low)) => {
                    out.push(high << 4 | low);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            byte => out.push(byte),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|d| d as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attribution(source: &str, campaign: &str) -> Option<Attribution> {
        Some(Attribution {
            source: source.into(),
            campaign: campaign.into(),
        })
    }

    #[test]
    fn reads_a_paid_install_referrer() {
        assert_eq!(
            parse_install_referrer("utm_source=google_ads&utm_medium=paid&utm_campaign=P-12"),
            attribution("google_ads", "P-12")
        );
    }

    #[test]
    fn decodes_escaped_referrers() {
        assert_eq!(
            parse_install_referrer("utm_source%3Dmeta_ads%26utm_campaign%3DP-3"),
            attribution("meta_ads", "P-3")
        );
        assert_eq!(
            parse_install_referrer("utm_source=x+ads&utm_campaign=P%2D7"),
            attribution("x ads", "P-7")
        );
        assert_eq!(
            parse_install_referrer("utm_campaign=bad%zz"),
            attribution("unknown", "bad%zz")
        );
        assert_eq!(
            parse_install_referrer("utm_campaign=end%"),
            attribution("unknown", "end%")
        );
    }

    #[test]
    fn ignores_organic_and_missing_campaigns() {
        assert_eq!(
            parse_install_referrer("utm_source=google-play&utm_medium=organic"),
            None
        );
        assert_eq!(
            parse_install_referrer("utm_source=google-play&utm_medium=organic&utm_campaign=x"),
            None
        );
        assert_eq!(parse_install_referrer("gclid=abc"), None);
        assert_eq!(parse_install_referrer("utm_campaign=(not set)"), None);
        assert_eq!(parse_install_referrer("utm_campaign="), None);
        assert_eq!(parse_install_referrer(""), None);
    }

    #[test]
    fn reads_an_apple_ads_record() {
        assert_eq!(
            parse_apple_ads(
                r#"{"attribution":true,"orgId":1,"campaignId":1234567890,"adGroupId":2}"#
            ),
            attribution("apple_ads", "1234567890")
        );
        assert_eq!(
            parse_apple_ads(r#"{"attribution":true,"campaignId":"987"}"#),
            attribution("apple_ads", "987")
        );
    }

    #[test]
    fn ignores_unattributed_apple_records() {
        assert_eq!(parse_apple_ads(r#"{"attribution":false}"#), None);
        assert_eq!(parse_apple_ads(r#"{"attribution":true}"#), None);
        assert_eq!(parse_apple_ads("not json"), None);
    }

    #[test]
    fn limits_the_value_length() {
        let fits = Attribution {
            source: "s".into(),
            campaign: "c".repeat(MAX_VALUE_LEN - VALUE_PREFIX.len()),
        };
        assert!(fits.fits());
        let long = Attribution {
            source: "s".into(),
            campaign: "c".repeat(MAX_VALUE_LEN - VALUE_PREFIX.len() + 1),
        };
        assert!(!long.fits());
        assert_eq!(fits.value().len(), MAX_VALUE_LEN);
    }
}
