// SPDX-License-Identifier: AGPL-3.0-or-later

//! No address that is typed or sent may stop the window.

use super::network_origin::{absolute_http_url, is_official_instance_host, normalize_instance_endpoint, InstanceEndpointKind};
use super::runtime_config::describe_api_endpoint;
use base::random_text::survives;

#[test]
fn any_address() {
    const PIECES: &[&str] = &["http://", "https://", "//", "/", ":", ":443", ":99999", "@", "[::1]", "[", "]", "127.0.0.1", "example.com", ".", "?", "#", "api", "%", "\\", "xn--", "a b"];
    survives(4_000, PIECES, 8, |text, _| {
        for kind in [InstanceEndpointKind::Api, InstanceEndpointKind::Webapp, InstanceEndpointKind::Gateway, InstanceEndpointKind::Service] {
            normalize_instance_endpoint(text, kind);
        }
        absolute_http_url(text);
        is_official_instance_host(text);
        describe_api_endpoint(text);
    });
}
