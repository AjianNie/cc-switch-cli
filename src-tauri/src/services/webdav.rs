//! WebDAV HTTP 传输层
//!
//! 提供底层 HTTP 操作：PUT / GET / HEAD / PROPFIND / MKCOL，
//! 以及 URL 构建、认证、连接测试等公共工具。

use std::error::Error;
use std::time::Duration;

use bytes::Bytes;
use futures::StreamExt;
use reqwest::{Method, StatusCode};
use url::Url;

use super::sync_protocol::{
    send_upload, transfer_timeout, transport_failure_reason, UploadError, MAX_SYNC_ARTIFACT_BYTES,
    TRANSFER_IDLE_TIMEOUT,
};
use crate::error::AppError;

// ---------------------------------------------------------------------------
// 常量
// ---------------------------------------------------------------------------

/// 普通请求（PROPFIND / MKCOL / HEAD 等）超时
const DEFAULT_TIMEOUT_SECS: u64 = 30;
const MAX_PUT_REDIRECTS: usize = 10;

// ---------------------------------------------------------------------------
// 认证
// ---------------------------------------------------------------------------

/// `(username, Option<password>)`；`None` 表示无认证。
pub type WebDavAuth = Option<(String, Option<String>)>;

pub fn auth_from_credentials(username: &str, password: &str) -> WebDavAuth {
    let u = username.trim();
    if u.is_empty() {
        return None;
    }
    let p = password.trim();
    Some((
        u.to_string(),
        if p.is_empty() {
            None
        } else {
            Some(p.to_string())
        },
    ))
}

// ---------------------------------------------------------------------------
// URL 工具
// ---------------------------------------------------------------------------

pub fn parse_base_url(raw: &str) -> Result<Url, AppError> {
    let trimmed = raw.trim();
    let url = Url::parse(trimmed)
        .map_err(|e| AppError::InvalidInput(format!("WebDAV base_url 不是合法 URL: {e}")))?;
    let scheme = url.scheme();
    if scheme != "http" && scheme != "https" {
        return Err(AppError::InvalidInput(
            "WebDAV base_url 仅支持 http/https".to_string(),
        ));
    }
    validate_provider_base_url(&url)?;
    Ok(url)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WebDavService {
    Jianguoyun,
    Nutstore,
}

impl WebDavService {
    fn provider_name(self) -> &'static str {
        match self {
            Self::Jianguoyun => "坚果云",
            Self::Nutstore => "Nutstore",
        }
    }

    fn dav_example(self) -> &'static str {
        match self {
            Self::Jianguoyun => "https://dav.jianguoyun.com/dav/...",
            Self::Nutstore => "https://dav.nutstore.net/dav/...",
        }
    }

    fn auth_hint(self) -> String {
        format!(
            "。{} 通常需要「第三方应用密码」，并且 base_url 应指向 /dav/ 下的目录。",
            self.provider_name()
        )
    }

    fn writable_dir_hint(self) -> String {
        format!(
            "。{} 常见原因是 base_url 不在 /dav/ 可写目录下；请改为 {}",
            self.provider_name(),
            self.dav_example()
        )
    }

    fn followup_hint(self) -> String {
        format!(
            "。{} 请优先使用「第三方应用密码」，并确认 base_url 指向 /dav/ 下的可写目录。",
            self.provider_name()
        )
    }
}

fn detect_webdav_service(url: &Url) -> Option<WebDavService> {
    match url.host_str()? {
        host if host.eq_ignore_ascii_case("dav.jianguoyun.com") => Some(WebDavService::Jianguoyun),
        host if host.eq_ignore_ascii_case("dav.nutstore.net") => Some(WebDavService::Nutstore),
        _ => None,
    }
}

fn validate_provider_base_url(url: &Url) -> Result<(), AppError> {
    let Some(service) = detect_webdav_service(url) else {
        return Ok(());
    };
    let points_under_dav = url
        .path_segments()
        .and_then(|mut segments| segments.next())
        .is_some_and(|segment| segment == "dav");
    if points_under_dav {
        return Ok(());
    }

    Err(AppError::InvalidInput(format!(
        "{} WebDAV base_url 必须指向 /dav 下的目录，例如 {}",
        service.provider_name(),
        service.dav_example()
    )))
}

fn detect_service_from_base_url(base_url: &str) -> Option<WebDavService> {
    Url::parse(base_url)
        .ok()
        .and_then(|url| detect_webdav_service(&url))
}

pub fn build_remote_url(base_url: &str, segments: &[String]) -> Result<String, AppError> {
    let mut url = Url::parse(base_url)
        .map_err(|e| AppError::InvalidInput(format!("WebDAV base_url 不是合法 URL: {e}")))?;
    {
        let mut path_builder = url.path_segments_mut().map_err(|_| {
            AppError::InvalidInput("WebDAV base_url 必须是分层目录地址".to_string())
        })?;
        path_builder.pop_if_empty();
        for segment in segments {
            path_builder.push(segment);
        }
    }
    Ok(url.to_string())
}

pub fn path_segments(raw: &str) -> impl Iterator<Item = &str> {
    raw.trim_matches('/')
        .split('/')
        .filter(|segment| !segment.is_empty())
}

fn collection_url(raw: String) -> Result<String, AppError> {
    let mut url = Url::parse(&raw)
        .map_err(|e| AppError::InvalidInput(format!("WebDAV 目录 URL 不是合法 URL: {e}")))?;
    if !url.path().ends_with('/') {
        url.path_segments_mut()
            .map_err(|_| AppError::InvalidInput("WebDAV 目录 URL 必须是分层地址".to_string()))?
            .push("");
    }
    Ok(url.to_string())
}

#[cfg(test)]
pub fn is_jianguoyun(base_url: &str) -> bool {
    matches!(
        detect_service_from_base_url(base_url),
        Some(WebDavService::Jianguoyun)
    )
}

fn redact_url(url: &str) -> String {
    match Url::parse(url) {
        Ok(mut parsed) => {
            if parsed.password().is_some() {
                let _ = parsed.set_password(Some("***"));
            }
            parsed.to_string()
        }
        Err(_) => url.to_string(),
    }
}

fn apply_auth(builder: reqwest::RequestBuilder, auth: &WebDavAuth) -> reqwest::RequestBuilder {
    match auth {
        Some((user, pass)) => builder.basic_auth(user, pass.as_deref()),
        None => builder,
    }
}

// ---------------------------------------------------------------------------
// 错误辅助
// ---------------------------------------------------------------------------

pub fn webdav_status_error(
    base_url: &str,
    operation: &str,
    status: StatusCode,
    url: &str,
) -> AppError {
    let display_url = redact_url(url);
    let mut message = format!("WebDAV {operation} 失败: {status} ({display_url})");
    let service = detect_service_from_base_url(base_url);

    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        if let Some(service) = service {
            message.push_str(&service.auth_hint());
        } else {
            message.push_str("。请检查 WebDAV 用户名、密码，以及该目录的读写权限。");
        }
    } else if let Some(service) = service {
        if status == StatusCode::NOT_FOUND || status.is_redirection() {
            message.push_str(&service.writable_dir_hint());
        } else if operation == "MKCOL" && status == StatusCode::CONFLICT {
            if service == WebDavService::Jianguoyun {
                message.push_str(
                    "。坚果云对分层自动建目录较敏感，请先在服务端手动创建上级目录后再重试。",
                );
            } else {
                message.push_str("。请确认上级目录存在，或将 remote_root/profile 调整到可写路径。");
            }
        } else if operation == "MKCOL" && status == StatusCode::METHOD_NOT_ALLOWED {
            message.push_str("。目录可能已存在，可忽略此状态。");
        }
    } else if operation == "MKCOL" && status == StatusCode::METHOD_NOT_ALLOWED {
        message.push_str("。目录可能已存在，可忽略此状态。");
    } else if operation == "MKCOL" && status == StatusCode::CONFLICT {
        message.push_str("。请确认上级目录存在，或将 remote_root/profile 调整到可写路径。");
    }
    AppError::Message(message)
}

fn with_service_hint(base_url: &str, message: impl Into<String>) -> String {
    let mut msg = message.into();
    if let Some(service) = detect_service_from_base_url(base_url) {
        msg.push_str(&service.followup_hint());
    }
    msg
}

fn webdav_transport_error(
    key: &'static str,
    op_zh: &str,
    op_en: &str,
    base_url: &str,
    err: reqwest::Error,
) -> AppError {
    let (zh_reason, en_reason) = transport_failure_reason(err);
    let zh = with_service_hint(base_url, format!("WebDAV {op_zh}失败（{zh_reason}）"));
    let en = format!("WebDAV {op_en} failed ({en_reason})");
    AppError::localized(key, zh, en)
}

fn webdav_stalled_error(key: &'static str, op_zh: &str, op_en: &str, base_url: &str) -> AppError {
    let secs = TRANSFER_IDLE_TIMEOUT.as_secs();
    AppError::localized(
        key,
        with_service_hint(
            base_url,
            format!("WebDAV {op_zh}失败（{secs} 秒未收到数据）"),
        ),
        format!("WebDAV {op_en} failed (no data received for {secs}s)"),
    )
}

fn is_incomplete_http_response(error: &reqwest::Error) -> bool {
    let mut source = error.source();
    while let Some(cause) = source {
        if cause
            .downcast_ref::<hyper::Error>()
            .is_some_and(hyper::Error::is_incomplete_message)
        {
            return true;
        }
        source = cause.source();
    }
    false
}

// ---------------------------------------------------------------------------
// 连接测试
// ---------------------------------------------------------------------------

pub async fn test_connection(base_url: &str, auth: &WebDavAuth) -> Result<(), AppError> {
    let client = crate::proxy::http_client::get();
    let method = Method::from_bytes(b"PROPFIND").map_err(|e| AppError::Message(e.to_string()))?;
    let mut req = client
        .request(method, base_url)
        .header("Depth", "0")
        .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS));
    req = apply_auth(req, auth);
    let resp = req.send().await.map_err(|e| {
        webdav_transport_error(
            "webdav.connection_failed",
            "连接测试",
            "connection test",
            base_url,
            e,
        )
    })?;
    match resp.status() {
        StatusCode::OK | StatusCode::MULTI_STATUS | StatusCode::NO_CONTENT => Ok(()),
        status => Err(webdav_status_error(base_url, "PROPFIND", status, base_url)),
    }
}

// ---------------------------------------------------------------------------
// PUT
// ---------------------------------------------------------------------------

pub async fn put_bytes(
    url: &str,
    auth: &WebDavAuth,
    bytes: Vec<u8>,
    content_type: &str,
) -> Result<(), AppError> {
    let client = crate::proxy::http_client::get();
    put_bytes_with_client(&client, url, auth, bytes, content_type).await
}

async fn put_bytes_with_client(
    client: &reqwest::Client,
    url: &str,
    auth: &WebDavAuth,
    bytes: Vec<u8>,
    content_type: &str,
) -> Result<(), AppError> {
    let base_url = url;
    let initial_url = Url::parse(url).map_err(|error| AppError::Message(error.to_string()))?;
    let timeout = transfer_timeout(bytes.len() as u64);
    let bytes = Bytes::from(bytes);
    let mut current_url = initial_url.clone();

    for redirect_count in 0..=MAX_PUT_REDIRECTS {
        let build_request = || {
            apply_auth(
                client
                    .put(current_url.as_str())
                    .header("Content-Type", content_type)
                    .timeout(timeout),
                auth,
            )
        };
        let mut result = send_upload(
            build_request(),
            bytes.clone(),
            TRANSFER_IDLE_TIMEOUT,
            TRANSFER_IDLE_TIMEOUT,
        )
        .await;
        // PUT replaces the same resource; retry once if an idle keep-alive connection dropped mid-response.
        if result.as_ref().is_err_and(|error| {
            matches!(error, UploadError::Transport(error) if is_incomplete_http_response(error))
        }) {
            result = send_upload(
                build_request(),
                bytes.clone(),
                TRANSFER_IDLE_TIMEOUT,
                TRANSFER_IDLE_TIMEOUT,
            )
            .await;
        }
        let response = result.map_err(|error| match error {
            UploadError::Transport(error) => webdav_transport_error(
                "webdav.put_failed",
                "PUT 请求",
                "PUT request",
                base_url,
                error,
            ),
            UploadError::BodyStalled | UploadError::ResponseStalled => {
                webdav_stalled_error("webdav.put_failed", "PUT 请求", "PUT request", base_url)
            }
            UploadError::EarlyResponse => AppError::localized(
                "webdav.put_early_response",
                "WebDAV 服务器在上传内容发送完成前返回响应；未将此次上传视为完成",
                "WebDAV returned a response before the request body stream completed; upload was not accepted",
            ),
        })?;

        if matches!(
            response.status(),
            StatusCode::TEMPORARY_REDIRECT | StatusCode::PERMANENT_REDIRECT
        ) {
            if redirect_count == MAX_PUT_REDIRECTS {
                return Err(webdav_status_error(
                    base_url,
                    "PUT",
                    response.status(),
                    current_url.as_str(),
                ));
            }
            let Some(location) = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
            else {
                return Err(webdav_status_error(
                    base_url,
                    "PUT",
                    response.status(),
                    current_url.as_str(),
                ));
            };
            let target = response.url().join(location).map_err(|_| {
                webdav_status_error(base_url, "PUT", response.status(), current_url.as_str())
            })?;
            // Redirects are replayed with the configured WebDAV credentials. Keep them on the
            // original origin so a server cannot redirect credentials to an unrelated host.
            if target.origin() != initial_url.origin()
                || !target.username().is_empty()
                || target.password().is_some()
                || !matches!(target.scheme(), "http" | "https")
            {
                return Err(webdav_status_error(
                    base_url,
                    "PUT",
                    response.status(),
                    current_url.as_str(),
                ));
            }
            current_url = target;
            continue;
        }

        if !response.status().is_success() {
            return Err(webdav_status_error(
                base_url,
                "PUT",
                response.status(),
                current_url.as_str(),
            ));
        }
        return Ok(());
    }

    unreachable!("redirect loop returns on its final iteration")
}

// ---------------------------------------------------------------------------
// GET
// ---------------------------------------------------------------------------

pub async fn get_bytes(
    url: &str,
    auth: &WebDavAuth,
    max_bytes: Option<u64>,
) -> Result<Option<(Vec<u8>, Option<String>)>, AppError> {
    get_bytes_with_client(
        &crate::proxy::http_client::get(),
        url,
        auth,
        max_bytes,
        TRANSFER_IDLE_TIMEOUT,
    )
    .await
}

async fn get_bytes_with_client(
    client: &reqwest::Client,
    url: &str,
    auth: &WebDavAuth,
    max_bytes: Option<u64>,
    idle_timeout: Duration,
) -> Result<Option<(Vec<u8>, Option<String>)>, AppError> {
    let base_url = url;
    let timeout = transfer_timeout(max_bytes.unwrap_or(MAX_SYNC_ARTIFACT_BYTES));
    let mut req = client.get(url).timeout(timeout);
    req = apply_auth(req, auth);
    let resp = tokio::time::timeout(idle_timeout, req.send())
        .await
        .map_err(|_| {
            webdav_stalled_error("webdav.get_failed", "GET 请求", "GET request", base_url)
        })?
        .map_err(|e| {
            webdav_transport_error("webdav.get_failed", "GET 请求", "GET request", base_url, e)
        })?;
    if resp.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(webdav_status_error(base_url, "GET", resp.status(), url));
    }
    let etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    if let Some(limit) = max_bytes {
        if let Some(len) = resp.content_length() {
            if len > limit {
                return Err(AppError::Message(format!(
                    "WebDAV 响应超过大小限制 ({limit} bytes)"
                )));
            }
        }
        let mut bytes = Vec::new();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = tokio::time::timeout(idle_timeout, stream.next())
            .await
            .map_err(|_| {
                webdav_stalled_error(
                    "webdav.response_read_failed",
                    "读取响应",
                    "response read",
                    base_url,
                )
            })?
        {
            let chunk =
                chunk.map_err(|e| AppError::Message(format!("读取 WebDAV 响应失败: {e}")))?;
            if (bytes.len() as u64).saturating_add(chunk.len() as u64) > limit {
                return Err(AppError::Message(format!(
                    "WebDAV 响应超过大小限制 ({limit} bytes)"
                )));
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(Some((bytes, etag)))
    } else {
        let mut bytes = Vec::new();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = tokio::time::timeout(idle_timeout, stream.next())
            .await
            .map_err(|_| {
                webdav_stalled_error(
                    "webdav.response_read_failed",
                    "读取响应",
                    "response read",
                    base_url,
                )
            })?
        {
            let chunk =
                chunk.map_err(|e| AppError::Message(format!("读取 WebDAV 响应失败: {e}")))?;
            bytes.extend_from_slice(&chunk);
        }
        Ok(Some((bytes, etag)))
    }
}

// ---------------------------------------------------------------------------
// HEAD
// ---------------------------------------------------------------------------

pub async fn head_etag(url: &str, auth: &WebDavAuth) -> Result<Option<String>, AppError> {
    let base_url = url;
    let client = crate::proxy::http_client::get();
    let mut req = client
        .head(url)
        .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS));
    req = apply_auth(req, auth);
    let resp = req.send().await.map_err(|e| {
        webdav_transport_error(
            "webdav.head_failed",
            "HEAD 请求",
            "HEAD request",
            base_url,
            e,
        )
    })?;
    if resp.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(webdav_status_error(base_url, "HEAD", resp.status(), url));
    }
    Ok(resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string()))
}

// ---------------------------------------------------------------------------
// 目录操作
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RemoteDirProbe {
    Exists,
    Missing,
    Unsupported,
}

async fn propfind_remote_dir(
    client: &reqwest::Client,
    url: &str,
    auth: &WebDavAuth,
    base_url: &str,
) -> Result<RemoteDirProbe, AppError> {
    let method = Method::from_bytes(b"PROPFIND").map_err(|e| AppError::Message(e.to_string()))?;
    let mut req = client
        .request(method, url)
        .header("Depth", "0")
        .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS));
    req = apply_auth(req, auth);
    let resp = req.send().await.map_err(|e| {
        webdav_transport_error(
            "webdav.propfind_failed",
            "PROPFIND 请求",
            "PROPFIND request",
            base_url,
            e,
        )
    })?;
    match resp.status() {
        StatusCode::OK | StatusCode::MULTI_STATUS | StatusCode::NO_CONTENT => {
            Ok(RemoteDirProbe::Exists)
        }
        StatusCode::NOT_FOUND => Ok(RemoteDirProbe::Missing),
        StatusCode::METHOD_NOT_ALLOWED => Ok(RemoteDirProbe::Unsupported),
        status => Err(webdav_status_error(base_url, "PROPFIND", status, url)),
    }
}

async fn mkcol_remote_dir(
    client: &reqwest::Client,
    url: &str,
    auth: &WebDavAuth,
    base_url: &str,
) -> Result<StatusCode, AppError> {
    let method = Method::from_bytes(b"MKCOL").map_err(|e| AppError::Message(e.to_string()))?;
    let mut req = client
        .request(method, url)
        .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS));
    req = apply_auth(req, auth);
    let resp = req.send().await.map_err(|e| {
        webdav_transport_error(
            "webdav.mkcol_failed",
            "MKCOL 请求",
            "MKCOL request",
            base_url,
            e,
        )
    })?;
    Ok(resp.status())
}

fn should_verify_after_mkcol(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::METHOD_NOT_ALLOWED
            | StatusCode::BAD_REQUEST
            | StatusCode::MOVED_PERMANENTLY
            | StatusCode::FOUND
            | StatusCode::TEMPORARY_REDIRECT
            | StatusCode::PERMANENT_REDIRECT
            | StatusCode::CONFLICT
    )
}

/// DELETE a remote collection (directory). Returns Ok(true) if deleted,
/// Ok(false) if 404/410 (already gone), Err on other failures.
pub async fn delete_resource(url: &str, auth: &WebDavAuth) -> Result<bool, AppError> {
    let client = crate::proxy::http_client::get();
    let req = apply_auth(
        client
            .request(Method::DELETE, url)
            .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS)),
        auth,
    );
    let resp = req.send().await.map_err(|e| {
        webdav_transport_error(
            "webdav.delete_failed",
            "DELETE 请求",
            "DELETE request",
            url,
            e,
        )
    })?;
    let status = resp.status();
    match status {
        s if s.is_success() => Ok(true),
        StatusCode::NOT_FOUND | StatusCode::GONE => Ok(false),
        _ => Err(webdav_status_error(url, "DELETE", status, url)),
    }
}

pub async fn delete_collection(url: &str, auth: &WebDavAuth) -> Result<bool, AppError> {
    delete_resource(url, auth).await
}

pub async fn ensure_remote_directories(
    base_url: &str,
    segments: &[String],
    auth: &WebDavAuth,
) -> Result<(), AppError> {
    let mut current = Vec::<String>::new();
    for segment in segments {
        current.push(segment.clone());
        let url = build_remote_url(base_url, &current)?;
        let dir_url = collection_url(url)?;
        ensure_single_dir(&dir_url, auth, base_url).await?;
    }
    Ok(())
}

async fn ensure_single_dir(url: &str, auth: &WebDavAuth, base_url: &str) -> Result<(), AppError> {
    ensure_single_dir_with_client(&crate::proxy::http_client::get(), url, auth, base_url).await
}

async fn ensure_single_dir_with_client(
    client: &reqwest::Client,
    url: &str,
    auth: &WebDavAuth,
    base_url: &str,
) -> Result<(), AppError> {
    match propfind_remote_dir(client, url, auth, base_url).await? {
        RemoteDirProbe::Exists => return Ok(()),
        RemoteDirProbe::Missing | RemoteDirProbe::Unsupported => {}
    }

    let status = mkcol_remote_dir(client, url, auth, base_url).await?;
    match status {
        StatusCode::CREATED => Ok(()),
        status if should_verify_after_mkcol(status) => {
            match propfind_remote_dir(client, url, auth, base_url).await? {
                RemoteDirProbe::Exists => Ok(()),
                RemoteDirProbe::Missing | RemoteDirProbe::Unsupported => {
                    Err(webdav_status_error(base_url, "MKCOL", status, url))
                }
            }
        }
        _ => Err(webdav_status_error(base_url, "MKCOL", status, url)),
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    async fn read_http_headers(socket: &mut tokio::net::TcpStream) -> Vec<u8> {
        use tokio::io::AsyncReadExt;
        let mut headers = Vec::new();
        loop {
            let mut byte = [0];
            socket.read_exact(&mut byte).await.unwrap();
            headers.push(byte[0]);
            if headers.ends_with(b"\r\n\r\n") {
                return headers;
            }
        }
    }

    fn header_value<'a>(headers: &'a [u8], wanted: &str) -> Option<&'a str> {
        std::str::from_utf8(headers).ok()?.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case(wanted).then(|| value.trim())
        })
    }

    async fn read_http_body(socket: &mut tokio::net::TcpStream, headers: &[u8]) -> Vec<u8> {
        use tokio::io::AsyncReadExt;
        let length = header_value(headers, "content-length")
            .expect("Content-Length")
            .parse::<usize>()
            .unwrap();
        let mut body = vec![0; length];
        socket.read_exact(&mut body).await.unwrap();
        body
    }

    #[test]
    fn build_remote_url_encodes_path_segments() {
        let segments = vec![
            "cc switch-sync".to_string(),
            "team a".to_string(),
            "v2".to_string(),
            "default profile".to_string(),
            "manifest.json".to_string(),
        ];
        for base in [
            "https://dav.example.com/remote.php/dav/files/demo",
            "https://dav.example.com/remote.php/dav/files/demo/",
        ] {
            let url = build_remote_url(base, &segments).expect("build remote url");
            assert_eq!(
                url,
                "https://dav.example.com/remote.php/dav/files/demo/cc%20switch-sync/team%20a/v2/default%20profile/manifest.json"
            );
        }
    }

    #[test]
    fn path_segments_splits_correctly() {
        let segs: Vec<&str> = path_segments("/a/b/c/").collect();
        assert_eq!(segs, vec!["a", "b", "c"]);

        let segs: Vec<&str> = path_segments("single").collect();
        assert_eq!(segs, vec!["single"]);

        let segs: Vec<&str> = path_segments("").collect();
        assert!(segs.is_empty());
    }

    #[test]
    fn collection_url_adds_missing_trailing_slash() {
        assert_eq!(
            collection_url("https://dav.example.com/dav/team".to_string())
                .expect("build collection URL"),
            "https://dav.example.com/dav/team/"
        );
        assert_eq!(
            collection_url("https://dav.example.com/dav/team/".to_string())
                .expect("keep collection URL"),
            "https://dav.example.com/dav/team/"
        );
        assert_eq!(
            collection_url("https://dav.example.com/dav/team%20a?token=secret#section".to_string())
                .expect("preserve URL components"),
            "https://dav.example.com/dav/team%20a/?token=secret#section"
        );
    }

    #[test]
    fn is_jianguoyun_detects_known_hosts() {
        assert!(is_jianguoyun("https://dav.jianguoyun.com/dav"));
        assert!(!is_jianguoyun("https://dav.nutstore.net/dav"));
        assert!(!is_jianguoyun("https://dav.example.com/dav"));
    }

    #[test]
    fn webdav_status_error_uses_nutstore_name_in_hints() {
        let err = webdav_status_error(
            "https://dav.nutstore.net/dav/team-space",
            "PROPFIND",
            StatusCode::UNAUTHORIZED,
            "https://dav.nutstore.net/dav/team-space",
        );

        let message = err.to_string();
        assert!(message.contains("Nutstore"), "unexpected error: {message}");
        assert!(!message.contains("坚果云"), "unexpected error: {message}");
    }

    #[test]
    fn auth_from_credentials_empty_username_returns_none() {
        assert!(auth_from_credentials("", "pass").is_none());
        assert!(auth_from_credentials("  ", "pass").is_none());
    }

    #[test]
    fn auth_from_credentials_valid() {
        let auth = auth_from_credentials("user", "pass");
        assert_eq!(auth, Some(("user".to_string(), Some("pass".to_string()))));
    }

    #[test]
    fn auth_from_credentials_empty_password() {
        let auth = auth_from_credentials("user", "");
        assert_eq!(auth, Some(("user".to_string(), None)));
    }

    #[test]
    fn redact_url_hides_password() {
        let url = "https://user:secret@example.com/dav";
        let redacted = redact_url(url);
        assert!(!redacted.contains("secret"));
        assert!(redacted.contains("***"));
    }

    #[test]
    fn redact_url_no_password_unchanged() {
        let url = "https://example.com/dav";
        assert_eq!(redact_url(url), url);
    }

    #[test]
    fn parse_base_url_rejects_ftp() {
        assert!(parse_base_url("ftp://example.com").is_err());
    }

    #[test]
    fn parse_base_url_accepts_https() {
        let url = parse_base_url("https://example.com/dav/").unwrap();
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.path(), "/dav/");
    }

    #[test]
    fn jianguoyun_base_url_requires_dav_prefix() {
        let err = parse_base_url("https://dav.jianguoyun.com")
            .expect_err("jianguoyun root without /dav should be rejected");
        assert!(err.to_string().contains("/dav"), "unexpected error: {err}");
    }

    #[test]
    fn nutstore_base_url_requires_dav_prefix() {
        let err = parse_base_url("https://dav.nutstore.net")
            .expect_err("nutstore root without /dav should be rejected");
        assert!(err.to_string().contains("/dav"), "unexpected error: {err}");
    }

    #[test]
    fn mkcol_400_405_and_409_require_post_verification() {
        assert!(should_verify_after_mkcol(StatusCode::BAD_REQUEST));
        assert!(should_verify_after_mkcol(StatusCode::METHOD_NOT_ALLOWED));
        assert!(should_verify_after_mkcol(StatusCode::CONFLICT));
        assert!(should_verify_after_mkcol(StatusCode::TEMPORARY_REDIRECT));
        assert!(should_verify_after_mkcol(StatusCode::PERMANENT_REDIRECT));
        assert!(!should_verify_after_mkcol(StatusCode::CREATED));
    }

    #[tokio::test]
    async fn put_replays_same_origin_307_and_308_with_identical_body_and_auth() {
        use tokio::io::AsyncWriteExt;
        use tokio::net::TcpListener;

        for (redirect_status, reason) in [(307, "Temporary Redirect"), (308, "Permanent Redirect")]
        {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/original", listener.local_addr().unwrap());
            let server = tokio::spawn(async move {
                for (expected_path, response) in [
                    ("/original", format!("HTTP/1.1 {redirect_status} {reason}\r\nLocation: /redirected\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")),
                    ("/redirected", "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()),
                ] {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let headers = read_http_headers(&mut socket).await;
                    let request_line = std::str::from_utf8(&headers).unwrap().lines().next().unwrap();
                    assert_eq!(request_line, format!("PUT {expected_path} HTTP/1.1"));
                    assert_eq!(header_value(&headers, "authorization"), Some("Basic dXNlcjpwYXNz"));
                    let body = read_http_body(&mut socket, &headers).await;
                    assert_eq!(body, b"same payload");
                    socket.write_all(response.as_bytes()).await.unwrap();
                }
            });

            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            tokio::time::timeout(
                Duration::from_secs(5),
                put_bytes_with_client(
                    &client,
                    &url,
                    &Some(("user".to_string(), Some("pass".to_string()))),
                    b"same payload".to_vec(),
                    "application/octet-stream",
                ),
            )
            .await
            .expect("redirected upload must finish")
            .unwrap();
            server.await.unwrap();
        }
    }

    #[tokio::test]
    async fn put_rejects_cross_origin_redirect_without_forwarding_basic_auth() {
        use tokio::io::AsyncWriteExt;
        use tokio::net::TcpListener;

        let original = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let foreign = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/original", original.local_addr().unwrap());
        let foreign_url = format!("http://{}/capture", foreign.local_addr().unwrap());
        let original_server = tokio::spawn(async move {
            let (mut socket, _) = original.accept().await.unwrap();
            let headers = read_http_headers(&mut socket).await;
            assert_eq!(
                header_value(&headers, "authorization"),
                Some("Basic dXNlcjpwYXNz")
            );
            let body = read_http_body(&mut socket, &headers).await;
            assert_eq!(body, b"payload");
            socket
                .write_all(format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {foreign_url}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes())
                .await
                .unwrap();
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let result = put_bytes_with_client(
            &client,
            &url,
            &Some(("user".to_string(), Some("pass".to_string()))),
            b"payload".to_vec(),
            "application/octet-stream",
        )
        .await;
        assert!(result.is_err(), "cross-origin redirect must be rejected");
        original_server.await.unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(100), foreign.accept())
                .await
                .is_err(),
            "no request, and therefore no Basic credentials, may reach the foreign origin"
        );
    }

    #[tokio::test]
    async fn put_retries_once_after_an_incomplete_http_response() {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/backup.sql", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for attempt in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut reader = BufReader::new(&mut socket);
                let mut line = String::new();
                reader.read_line(&mut line).await.unwrap();
                assert_eq!(line, "PUT /backup.sql HTTP/1.1\r\n");
                loop {
                    line.clear();
                    assert_ne!(reader.read_line(&mut line).await.unwrap(), 0);
                    if line == "\r\n" {
                        break;
                    }
                }
                let mut body = [0; 4];
                reader.read_exact(&mut body).await.unwrap();
                assert_eq!(&body, b"data");
                if attempt == 1 {
                    socket
                        .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                        .await
                        .unwrap();
                }
                socket.shutdown().await.unwrap();
            }
        });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        tokio::time::timeout(Duration::from_secs(5), async {
            put_bytes_with_client(&client, &url, &None, b"data".to_vec(), "application/sql")
                .await
                .unwrap();
            server.await.unwrap();
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn get_stops_when_headers_or_body_stall() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for send_headers in [false, true] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/snapshot", listener.local_addr().unwrap());
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                socket.read(&mut request).await.unwrap();
                if send_headers {
                    socket
                        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nx")
                        .await
                        .unwrap();
                }
                std::future::pending::<()>().await;
            });
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            let result = tokio::time::timeout(
                Duration::from_secs(2),
                get_bytes_with_client(&client, &url, &None, Some(1024), Duration::from_millis(50)),
            )
            .await;
            server.abort();
            let error = result
                .expect("idle deadline must finish request")
                .unwrap_err();
            assert!(error.to_string().contains("未收到数据"), "{error}");
        }
    }

    #[tokio::test]
    async fn mkcol_400_succeeds_only_when_post_probe_finds_directory() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        for exists_after in [false, true] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/folder/", listener.local_addr().unwrap());
            let server = tokio::spawn(async move {
                for (method, status) in [
                    ("PROPFIND", "404 Not Found"),
                    ("MKCOL", "400 Bad Request"),
                    (
                        "PROPFIND",
                        if exists_after {
                            "207 Multi-Status"
                        } else {
                            "404 Not Found"
                        },
                    ),
                ] {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut reader = BufReader::new(&mut socket);
                    let mut line = String::new();
                    reader.read_line(&mut line).await.unwrap();
                    assert!(line.starts_with(method), "{line}");
                    loop {
                        line.clear();
                        assert_ne!(reader.read_line(&mut line).await.unwrap(), 0);
                        if line == "\r\n" {
                            break;
                        }
                    }
                    socket.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
                }
            });
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            let result = tokio::time::timeout(Duration::from_secs(2), async {
                let result = ensure_single_dir_with_client(&client, &url, &None, &url).await;
                server.await.unwrap();
                result
            })
            .await
            .unwrap();
            assert_eq!(result.is_ok(), exists_after);
        }
    }
}
