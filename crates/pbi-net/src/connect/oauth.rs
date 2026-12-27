//! OAuth 2.0 (authorization code) for Google, independent implementation.
//!
//! Recovered from the original Google Sheets extension (GoogleSheets.pq v1.0.6,
//! embedded in `ADO.NET Providers\cdsa\Microsoft.Mashup.Extensions.PowerBIService.dll`):
//! * authorize endpoint `https://accounts.google.com/o/oauth2/v2/auth`
//!   with scope `https://www.googleapis.com/auth/spreadsheets.readonly`,
//!   `response_type=code`, `access_type=offline`, `prompt=consent`, `state`;
//! * token endpoint `https://oauth2.googleapis.com/token`, form-encoded,
//!   `grant_type=authorization_code` then `grant_type=refresh_token`;
//! * Power BI uses a hosted web redirect page and its own (Microsoft-owned)
//!   client registration. Those are NOT used here: this implementation uses the
//!   person's own Google Cloud OAuth client (desktop app type) with a loopback
//!   redirect and PKCE (RFC 7636 / RFC 8252), configured through
//!   `OPENBI_GOOGLE_CLIENT_ID` / `OPENBI_GOOGLE_CLIENT_SECRET`.

use crate::connect::credentials::Credential;
use crate::connect::diagnostics::Diagnostics;
use crate::connect::http::{HttpRequest, RetryPolicy, Transport, send_with_retry};
use crate::connect::sdk::{CancellationToken, ConnectorError, Result};
use base64::Engine;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::Duration;

pub const GOOGLE_AUTHORIZE_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const SHEETS_READONLY_SCOPE: &str = "https://www.googleapis.com/auth/spreadsheets.readonly";
/// Refresh this many seconds before expiry.
pub const REFRESH_SKEW_SECS: i64 = 300;

#[derive(Debug, Clone)]
pub struct OAuthClient {
    pub client_id: String,
    pub client_secret: Option<String>,
    pub authorize_url: String,
    pub token_url: String,
    pub scope: String,
}

impl OAuthClient {
    pub fn google_from_env() -> Result<Self> {
        let id = std::env::var("DASHCRAFT_GOOGLE_CLIENT_ID")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                std::env::var("OPENBI_GOOGLE_CLIENT_ID")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            })
            .ok_or_else(|| {
                ConnectorError::Credential(
                    "set DASHCRAFT_GOOGLE_CLIENT_ID (or provide a Google OAuth Client ID) to sign in with Google".into(),
                )
            })?;
        let secret = std::env::var("DASHCRAFT_GOOGLE_CLIENT_SECRET")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                std::env::var("OPENBI_GOOGLE_CLIENT_SECRET")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            });
        Ok(OAuthClient {
            client_id: id,
            client_secret: secret,
            authorize_url: GOOGLE_AUTHORIZE_URL.into(),
            token_url: GOOGLE_TOKEN_URL.into(),
            scope: SHEETS_READONLY_SCOPE.into(),
        })
    }

    pub fn google(client_id: String, client_secret: Option<String>) -> Result<Self> {
        let id = client_id.trim().to_owned();
        if id.is_empty() {
            return Err(ConnectorError::Credential(
                "Google OAuth client ID cannot be empty".into(),
            ));
        }
        Ok(OAuthClient {
            client_id: id,
            client_secret: client_secret
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            authorize_url: GOOGLE_AUTHORIZE_URL.into(),
            token_url: GOOGLE_TOKEN_URL.into(),
            scope: SHEETS_READONLY_SCOPE.into(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct LoginRequest {
    pub url: String,
    pub state: String,
    pub code_verifier: String,
    pub redirect_uri: String,
}

fn random_b64(n: usize) -> String {
    let mut b = Vec::with_capacity(n);
    while b.len() < n {
        let id = uuid::Uuid::new_v4();
        let take = (n - b.len()).min(16);
        b.extend_from_slice(&id.as_bytes()[..take]);
    }
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

/// SHA-256 (small self-contained implementation for the PKCE S256 challenge).
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bitlen = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = h;
        for i in 0..64 {
            let s1 = a[4].rotate_right(6) ^ a[4].rotate_right(11) ^ a[4].rotate_right(25);
            let ch = (a[4] & a[5]) ^ (!a[4] & a[6]);
            let t1 = a[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a[0].rotate_right(2) ^ a[0].rotate_right(13) ^ a[0].rotate_right(22);
            let maj = (a[0] & a[1]) ^ (a[0] & a[2]) ^ (a[1] & a[2]);
            let t2 = s0.wrapping_add(maj);
            a = [
                t1.wrapping_add(t2),
                a[0],
                a[1],
                a[2],
                a[3].wrapping_add(t1),
                a[4],
                a[5],
                a[6],
            ];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(a[i]);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

pub fn pkce_challenge(verifier: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha256(verifier.as_bytes()))
}

/// Equivalent of the extension's `StartLogin`.
pub fn start_login(client: &OAuthClient, redirect_uri: &str) -> LoginRequest {
    let state = random_b64(16);
    let verifier = random_b64(48);
    let q = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", &client.client_id)
        .append_pair("scope", &client.scope)
        .append_pair("response_type", "code")
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent")
        .append_pair("state", &state)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("code_challenge", &pkce_challenge(&verifier))
        .append_pair("code_challenge_method", "S256")
        .finish();
    LoginRequest {
        url: format!("{}?{}", client.authorize_url, q),
        state,
        code_verifier: verifier,
        redirect_uri: redirect_uri.into(),
    }
}

/// Parse the redirect: returns the code or an error (the extension raises
/// `DataSource.Error` with the `error` parameter; state mismatch is rejected here as well).
pub fn parse_callback(callback_url: &str, expected_state: &str) -> Result<String> {
    let u = url::Url::parse(callback_url).map_err(|e| ConnectorError::Credential(e.to_string()))?;
    let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
    if let Some(e) = q.get("error") {
        return Err(ConnectorError::Credential(format!(
            "authorization failed: {e}"
        )));
    }
    if q.get("state").map(|s| s.as_str()) != Some(expected_state) {
        return Err(ConnectorError::Credential("OAuth state mismatch".into()));
    }
    q.get("code")
        .cloned()
        .ok_or_else(|| ConnectorError::Credential("no authorization code".into()))
}

fn token_to_credential(
    v: &serde_json::Value,
    previous_refresh: Option<String>,
    now: i64,
) -> Result<Credential> {
    if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
        return Err(ConnectorError::Credential(format!("token endpoint: {err}")));
    }
    let access = v
        .get("access_token")
        .and_then(|t| t.as_str())
        .ok_or_else(|| ConnectorError::Credential("no access_token".into()))?;
    let refresh = v
        .get("refresh_token")
        .and_then(|t| t.as_str())
        .map(String::from)
        .or(previous_refresh);
    let exp = v
        .get("expires_in")
        .and_then(|t| t.as_i64())
        .map(|s| now + s);
    Ok(Credential::OAuth {
        access_token: access.into(),
        refresh_token: refresh,
        expires_at_unix: exp,
    })
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Equivalent of `FinishLogin`.
pub fn finish_login(
    t: &dyn Transport,
    client: &OAuthClient,
    login: &LoginRequest,
    code: &str,
    diag: &Diagnostics,
) -> Result<Credential> {
    let mut form = vec![
        ("client_id", client.client_id.as_str()),
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", login.redirect_uri.as_str()),
        ("code_verifier", login.code_verifier.as_str()),
    ];
    if let Some(s) = &client.client_secret {
        form.push(("client_secret", s.as_str()));
    }
    let mut req = HttpRequest::post_form(&client.token_url, &form);
    req.manual_status = vec![400, 401];
    let resp = send_with_retry(
        t,
        &req,
        &RetryPolicy::default(),
        &CancellationToken::new(),
        diag,
    )?;
    token_to_credential(&resp.json()?, None, now_unix())
}

/// Equivalent of `Refresh`. `invalid_grant` (revoked consent / expired refresh
/// token) surfaces as a credential error so the UI asks the person to sign in again.
pub fn refresh(
    t: &dyn Transport,
    client: &OAuthClient,
    cred: &Credential,
    diag: &Diagnostics,
) -> Result<Credential> {
    let Credential::OAuth {
        refresh_token: Some(rt),
        ..
    } = cred
    else {
        return Err(ConnectorError::Credential(
            "no refresh token; sign in again".into(),
        ));
    };
    let mut form = vec![
        ("grant_type", "refresh_token"),
        ("client_id", client.client_id.as_str()),
        ("refresh_token", rt.as_str()),
    ];
    if let Some(s) = &client.client_secret {
        form.push(("client_secret", s.as_str()));
    }
    let mut req = HttpRequest::post_form(&client.token_url, &form);
    req.manual_status = vec![400, 401];
    let resp = send_with_retry(
        t,
        &req,
        &RetryPolicy::default(),
        &CancellationToken::new(),
        diag,
    )?;
    diag.trace("OAuth/Refresh", format!("status={}", resp.status));
    token_to_credential(&resp.json()?, Some(rt.clone()), now_unix())
}

/// Interactive sign-in: listen on a loopback port, open the browser, wait for the redirect.
pub fn interactive_login(
    t: &dyn Transport,
    client: &OAuthClient,
    timeout: Duration,
    diag: &Diagnostics,
) -> Result<Credential> {
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|e| ConnectorError::Credential(e.to_string()))?;
    let port = listener
        .local_addr()
        .map_err(|e| ConnectorError::Credential(e.to_string()))?
        .port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let login = start_login(client, &redirect);
    if let Err(err) = open_browser(&login.url) {
        return Err(ConnectorError::Credential(format!(
            "failed to open browser ({err}). Open this URL manually: {}",
            login.url
        )));
    }
    listener.set_nonblocking(true).ok();
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.set_nonblocking(false).ok();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).ok();
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                let cb_url = format!("http://127.0.0.1:{port}{path}");
                match parse_callback(&cb_url, &login.state) {
                    Ok(code) => {
                        let html = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n<html><body style=\"font-family:sans-serif;padding:2rem\"><h2>Signed in to DashCraft</h2><p>You can close this window and return to the app.</p></body></html>";
                        let _ = stream.write_all(html.as_bytes());
                        return finish_login(t, client, &login, &code, diag);
                    }
                    Err(e) => {
                        let safe_msg = e
                            .to_string()
                            .replace('&', "&amp;")
                            .replace('<', "&lt;")
                            .replace('>', "&gt;");
                        let body = format!(
                            "<html><body style=\"font-family:sans-serif;padding:2rem\"><h2>Sign-in failed</h2><p>{safe_msg}</p><p>You can close this window and return to DashCraft.</p></body></html>"
                        );
                        let resp = format!(
                            "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(resp.as_bytes());
                        return Err(e);
                    }
                }
            }
            Err(_) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100))
            }
            Err(_) => {
                return Err(ConnectorError::Credential(
                    "sign-in timed out before the browser redirected back".into(),
                ));
            }
        }
    }
}

fn open_browser(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn()?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::http::{MockTransport, json_response};

    fn client() -> OAuthClient {
        OAuthClient {
            client_id: "test-client".into(),
            client_secret: None,
            authorize_url: GOOGLE_AUTHORIZE_URL.into(),
            token_url: GOOGLE_TOKEN_URL.into(),
            scope: SHEETS_READONLY_SCOPE.into(),
        }
    }

    #[test]
    fn sha256_known_vector() {
        let h = sha256(b"abc");
        assert_eq!(h[..4], [0xba, 0x78, 0x16, 0xbf]);
        // RFC 7636 appendix B
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn authorize_url_matches_recovered_parameters() {
        let l = start_login(&client(), "http://127.0.0.1:1/callback");
        for p in [
            "access_type=offline",
            "prompt=consent",
            "response_type=code",
            "spreadsheets.readonly",
            "code_challenge_method=S256",
        ] {
            assert!(l.url.contains(p), "{p} missing in {}", l.url);
        }
        assert!(
            parse_callback(
                &format!("http://127.0.0.1:1/callback?code=abc&state={}", l.state),
                &l.state
            )
            .is_ok()
        );
        assert!(
            parse_callback("http://127.0.0.1:1/callback?code=abc&state=evil", &l.state).is_err()
        );
        assert!(
            parse_callback("http://127.0.0.1:1/callback?error=access_denied", &l.state).is_err()
        );
    }

    #[test]
    fn token_exchange_refresh_and_revocation() {
        let t = MockTransport {
            handler: Box::new(|req| {
                let body = String::from_utf8(req.body.clone().unwrap()).unwrap();
                if body.contains("grant_type=authorization_code") {
                    Ok(json_response(
                        200,
                        &serde_json::json!({"access_token":"a1","refresh_token":"r1","expires_in":3600}),
                    ))
                } else if body.contains("refresh_token=r1") {
                    Ok(json_response(
                        200,
                        &serde_json::json!({"access_token":"a2","expires_in":3600}),
                    ))
                } else {
                    Ok(json_response(
                        400,
                        &serde_json::json!({"error":"invalid_grant"}),
                    ))
                }
            }),
        };
        let d = Diagnostics::default();
        let login = start_login(&client(), "http://127.0.0.1:1/callback");
        let c = finish_login(&t, &client(), &login, "code", &d).unwrap();
        assert!(!c.needs_refresh(now_unix(), REFRESH_SKEW_SECS));
        let c2 = refresh(&t, &client(), &c, &d).unwrap();
        assert!(
            matches!(&c2, Credential::OAuth { access_token, refresh_token: Some(r), .. } if access_token == "a2" && r == "r1")
        );
        let revoked = Credential::OAuth {
            access_token: "x".into(),
            refresh_token: Some("gone".into()),
            expires_at_unix: Some(0),
        };
        assert!(revoked.needs_refresh(now_unix(), REFRESH_SKEW_SECS));
        assert!(matches!(
            refresh(&t, &client(), &revoked, &d),
            Err(ConnectorError::Credential(_))
        ));
    }
}
