use super::*;
use crate::chat_features::tests::{community, set_open};
use crate::tests::request;
use serde_json::{json, Value};

#[test]
fn only_public_addresses_are_fetched() {
    for private in [
        "127.0.0.1", "10.1.2.3", "172.16.0.1", "172.31.255.255", "192.168.1.1", "100.64.0.1",
        "100.127.1.1", "169.254.169.254", "0.0.0.0", "224.0.0.1", "255.255.255.255", "198.18.0.1",
        "::1", "::", "fe80::1", "fd00::1", "fc00::1", "::ffff:127.0.0.1", "::ffff:10.0.0.1",
        "64:ff9b::a00:1", "2002:a00:1::", "2001:db8::1", "ff02::1", "::127.0.0.1",
    ] {
        assert!(!public_ip(private.parse().unwrap()), "{private}");
    }
    for public in ["1.1.1.1", "93.184.216.34", "172.32.0.1", "100.128.0.1", "2606:4700::1111", "::ffff:8.8.8.8"] {
        assert!(public_ip(public.parse().unwrap()), "{public}");
    }
}

#[test]
fn only_plain_web_addresses_are_accepted() {
    assert!(acceptable_url("https://example.com/page?x=1").is_some());
    assert!(acceptable_url("http://example.com:80/").is_some());
    for refused in [
        "ftp://example.com/",
        "https://user:pass@example.com/",
        "https://example.com:8443/",
        "http://localhost/",
        "http://router/",
        "https://printer.local/",
        "https://nas.lan/",
        "https://pc.tail1234.ts.net/",
        "http://127.0.0.1/",
        "http://[::1]/",
        "http://169.254.169.254/latest/meta-data/",
        "file:///etc/passwd",
        "",
    ] {
        assert!(acceptable_url(refused).is_none(), "{refused}");
    }
    assert!(acceptable_url(&format!("https://example.com/{}", "a".repeat(2100))).is_none());
}

#[test]
fn page_metadata_prefers_open_graph_and_cleans_text() {
    let html = r#"<html><head>
        <title>Plain &amp; simple</title>
        <meta name="description" content="Fallback description">
        <META property='og:title' content="Rich &quot;title&quot; &#x2014; here">
        <meta content="A   description
           across lines" property="og:description" />
        <meta property="og:site_name" content="Example Site">
        <meta property="og:image" content="/img/card.png">
        </head><body>ignored</body></html>"#;
    let meta = page_meta(html);
    assert_eq!(meta.title, "Rich \"title\" \u{2014} here");
    assert_eq!(meta.description, "A description across lines");
    assert_eq!(meta.site_name, "Example Site");
    assert_eq!(meta.image.as_deref(), Some("/img/card.png"));
    let plain = page_meta("<title>\n Only a title\u{202e} </title><meta name=description content=short>");
    assert_eq!(plain.title, "Only a title");
    assert_eq!(plain.description, "short");
    assert_eq!(page_meta("<meta property=\"og:title\" content=\"x").title, "");
    assert_eq!(page_meta(&"&".repeat(10)).title, "");
    assert_eq!(clean(&"é".repeat(300), 200).chars().count(), 201);
}

#[test]
fn pictures_become_small_clean_thumbnails() {
    let picture = image::RgbImage::from_pixel(1600, 800, image::Rgb([10, 200, 30]));
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let (bytes, mime, width, height) = thumbnail(png.get_ref()).unwrap();
    assert_eq!((mime, width, height), ("image/jpeg", 480, 240));
    assert!(bytes.starts_with(&[0xff, 0xd8]));
    assert!(thumbnail(b"<html>not a picture</html>").is_err());
}

#[tokio::test]
async fn previews_need_the_owner_switch_and_an_open_community() {
    let f = community().await;
    let ask = |token: String, url: &'static str| {
        let app = f.app.clone();
        async move {
            request(&app, "GET", &format!("/api/link-preview?url={url}"), Some(&token), Value::Null).await
        }
    };
    assert_eq!(ask(f.member.token.clone(), "https%3A%2F%2Fexample.com%2F").await.0, StatusCode::FORBIDDEN);
    request(
        &f.app,
        "PUT",
        "/api/settings/chat-features",
        Some(&f.admin.token),
        json!({"link_previews":true,"community_search":false}),
    )
    .await;
    // Still protected: the host must not learn which links members share.
    assert_eq!(ask(f.member.token.clone(), "https%3A%2F%2Fexample.com%2F").await.0, StatusCode::FORBIDDEN);
    set_open(&f.app, &f.admin).await;
    assert_eq!(ask(f.member.token.clone(), "http%3A%2F%2F127.0.0.1%2F").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(ask(f.member.token.clone(), "http%3A%2F%2Flocalhost%2F").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(
        request(&f.app, "GET", "/api/link-preview/image/zz", Some(&f.member.token), Value::Null).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        request(&f.app, "GET", "/api/link-preview?url=https%3A%2F%2Fexample.com%2F", None, Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
}
