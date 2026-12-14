use axum::body::Body;
use axum::http::{header, Response, StatusCode, Uri};
use rust_embed::Embed;

#[derive(Embed)]
#[folder = "web/dist"]
struct WebDistAssets;

pub fn has_embedded_index() -> bool {
    WebDistAssets::get("index.html").is_some()
}

pub async fn serve_embedded_ui(uri: Uri) -> Response<Body> {
    let raw_path = uri.path().trim_start_matches('/');

    // Never shadow missing API routes with HTML
    if raw_path == "api" || raw_path.starts_with("api/") {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                r#"{"error":{"code":"not_found","message":"API endpoint not found."}}"#,
            ))
            .unwrap_or_else(|_| Response::new(Body::empty()));
    }

    let lookup = if raw_path.is_empty() {
        "index.html"
    } else {
        raw_path
    };

    if let Some(asset) = WebDistAssets::get(lookup) {
        return asset_response(lookup, asset.data.into_owned());
    }

    // SPA client-route fallback only for extensionless routes
    if !lookup.contains('.') {
        if let Some(index) = WebDistAssets::get("index.html") {
            return asset_response("index.html", index.data.into_owned());
        }
    }

    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Body::from("Asset not found"))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

fn asset_response(path: &str, bytes: Vec<u8>) -> Response<Body> {
    let content_type = if path.ends_with(".mjs") || path.ends_with(".js") {
        "text/javascript; charset=utf-8".to_string()
    } else {
        mime_guess::from_path(path)
            .first_or_octet_stream()
            .as_ref()
            .to_string()
    };
    let cache_control = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, cache_control)
        .body(Body::from(bytes))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_web_dist_contains_index_html() {
        assert!(
            has_embedded_index(),
            "web/dist/index.html must be embedded in the DevBox binary"
        );
    }
}
