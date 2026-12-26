use std::sync::{Arc, Mutex};

use neorf_core::authenticator::{NeoRFAccountType, NeoRFAuthlib, NeoRFAuthlibLoginOutcome};
use neorf_core::providers::authlib::NeoRFAuthlibClient;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

async fn read_request(stream: &mut TcpStream) -> (String, Value) {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 1024];
    let header_end = loop {
        let count = stream.read(&mut chunk).await.unwrap();
        assert!(count > 0, "connection closed before request headers");
        buffer.extend_from_slice(&chunk[..count]);
        if let Some(index) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break index;
        }
    };
    let headers = String::from_utf8(buffer[..header_end].to_vec()).unwrap();
    let path = headers
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .to_owned();
    let content_length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().unwrap())
        })
        .unwrap_or(0);
    let body_start = header_end + 4;
    while buffer.len() < body_start + content_length {
        let count = stream.read(&mut chunk).await.unwrap();
        assert!(count > 0, "connection closed before request body");
        buffer.extend_from_slice(&chunk[..count]);
    }
    let body = if content_length == 0 {
        Value::Null
    } else {
        serde_json::from_slice(&buffer[body_start..body_start + content_length]).unwrap()
    };
    (path, body)
}

async fn respond(
    stream: &mut TcpStream,
    status: u16,
    body: String,
    extra_header: Option<(&str, &str)>,
) {
    let reason = if status == 204 { "No Content" } else { "OK" };
    let mut headers = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    if let Some((name, value)) = extra_header {
        headers.push_str(&format!("{name}: {value}\r\n"));
    }
    headers.push_str("\r\n");
    stream.write_all(headers.as_bytes()).await.unwrap();
    stream.write_all(body.as_bytes()).await.unwrap();
    stream.shutdown().await.unwrap();
}

#[tokio::test]
async fn discovers_server_authenticates_and_selects_profile() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let observed = Arc::new(Mutex::new(Vec::<(String, Value)>::new()));
    let observed_server = observed.clone();
    let metadata = json!({
        "meta": {
            "serverName": "Local Skin",
            "feature.non_email_login": true
        },
        "skinDomains": ["localhost"]
    })
    .to_string();
    let metadata_for_server = metadata.clone();
    let server = tokio::spawn(async move {
        for _ in 0..6 {
            let (mut stream, _) = listener.accept().await.unwrap();
            let (path, body) = read_request(&mut stream).await;
            observed_server
                .lock()
                .unwrap()
                .push((path.clone(), body.clone()));
            match path.as_str() {
                "/entry/" => {
                    respond(
                        &mut stream,
                        200,
                        metadata_for_server.clone(),
                        Some(("x-authlib-injector-api-location", "/api/yggdrasil")),
                    )
                    .await;
                }
                "/api/yggdrasil/" => {
                    respond(&mut stream, 200, metadata_for_server.clone(), None).await;
                }
                "/api/yggdrasil/authserver/authenticate" => {
                    assert_eq!(body["username"], "Alex@example.com");
                    assert_eq!(body["password"], "secret");
                    assert_eq!(body["agent"]["name"], "Minecraft");
                    assert_eq!(body["requestUser"], true);
                    let client_token = body["clientToken"].as_str().unwrap();
                    let response = json!({
                        "accessToken": "access-one",
                        "clientToken": client_token,
                        "availableProfiles": [
                            {"id": "00112233-4455-6677-8899-aabbccddeeff", "name": "Alex"},
                            {"id": "ffeeddccbbaa99887766554433221100", "name": "Alya"}
                        ],
                        "user": {
                            "id": "user",
                            "properties": [{"name": "preferredLanguage", "value": "zh_CN"}]
                        }
                    });
                    respond(&mut stream, 200, response.to_string(), None).await;
                }
                "/api/yggdrasil/authserver/refresh" => {
                    let selecting = body.get("selectedProfile").is_some();
                    let issued_access = if selecting {
                        assert_eq!(body["accessToken"], "access-one");
                        assert_eq!(
                            body["selectedProfile"]["id"],
                            "ffeeddccbbaa99887766554433221100"
                        );
                        "access-two"
                    } else {
                        assert_eq!(body["accessToken"], "access-two");
                        "access-three"
                    };
                    let client_token = body["clientToken"].as_str().unwrap();
                    let response = json!({
                        "accessToken": issued_access,
                        "clientToken": client_token,
                        "selectedProfile": {
                            "id": "ffeeddccbbaa99887766554433221100",
                            "name": "Alya"
                        },
                        "user": {
                            "id": "user",
                            "properties": [{"name": "preferredLanguage", "value": "zh_CN"}]
                        }
                    });
                    respond(&mut stream, 200, response.to_string(), None).await;
                }
                "/api/yggdrasil/authserver/validate" => {
                    assert_eq!(body["accessToken"], "access-two");
                    respond(&mut stream, 204, String::new(), None).await;
                }
                other => panic!("unexpected request path: {other}"),
            }
        }
    });

    let client = NeoRFAuthlibClient::new().unwrap();
    let discovered = client
        .discover_server(&format!("http://{address}/entry"))
        .await
        .unwrap();
    assert_eq!(
        discovered.api_root,
        format!("http://{address}/api/yggdrasil/")
    );
    assert_eq!(discovered.server_name, "Local Skin");
    assert_eq!(discovered.metadata_raw, metadata);
    assert!(discovered.non_email_login);

    let auth = NeoRFAuthlib::new().unwrap();
    let outcome = auth
        .login(&discovered, "Alex@example.com", "secret")
        .await
        .unwrap();
    let NeoRFAuthlibLoginOutcome::SelectProfile { session, profiles } = outcome else {
        panic!("multiple profiles must require a selection");
    };
    assert_eq!(profiles.len(), 2);
    let account = auth
        .select_profile(&discovered, &session, &profiles[1].id)
        .await
        .unwrap();
    assert_eq!(account.name, "Alya");
    assert_eq!(account.uuid, "ffeeddccbbaa99887766554433221100");
    assert_eq!(account.access_token, "access-two");
    assert_eq!(account.kind(), NeoRFAccountType::Authlib);
    assert_eq!(account.meta.online, Some(true));
    assert_eq!(
        account.authlib_server.as_ref().unwrap().api_root,
        discovered.api_root
    );
    assert_eq!(
        account.user_properties,
        r#"{"preferredLanguage":["zh_CN"]}"#
    );
    assert!(account.account_id.starts_with("account:"));
    assert!(auth.validate(&account).await.unwrap());
    let refreshed = auth.refresh(&account).await.unwrap();
    assert_eq!(refreshed.account_id, account.account_id);
    assert_eq!(refreshed.access_token, "access-three");
    assert_eq!(refreshed.uuid, account.uuid);

    server.await.unwrap();
    let requests = observed.lock().unwrap();
    let paths: Vec<&str> = requests.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/entry/",
            "/api/yggdrasil/",
            "/api/yggdrasil/authserver/authenticate",
            "/api/yggdrasil/authserver/refresh",
            "/api/yggdrasil/authserver/validate",
            "/api/yggdrasil/authserver/refresh"
        ]
    );
}

#[tokio::test]
#[ignore = "requires network access to LittleSkin"]
async fn live_discovers_littleskin_metadata() {
    let client = NeoRFAuthlibClient::new().unwrap();
    let server = client
        .discover_server("https://littleskin.cn/api/yggdrasil")
        .await
        .unwrap();
    assert_eq!(server.api_root, "https://littleskin.cn/api/yggdrasil/");
    assert_eq!(server.server_name, "LittleSkin");
    assert!(server.metadata_raw.len() <= neorf_core::providers::authlib::NEORF_METADATA_MAX_BYTES);
}
