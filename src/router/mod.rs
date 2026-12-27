//! HTTP-style router used by custom URI schemes and plain Rust callers.
//!
//! Routes are matched in registration order. Path patterns support:
//!
//! * literals: `/health`
//! * named parameters: `/users/<id>` or `/users/:id`
//! * a trailing wildcard: `/files/*path`
//!
//! The router does not depend on Tauri. The `webview` feature adapts it onto
//! a Tauri URI scheme.

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::str::FromStr;
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{Error, Result};
use crate::util::{self, block_on};

/// HTTP method a route accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    /// GET
    Get,
    /// POST
    Post,
    /// PUT
    Put,
    /// PATCH
    Patch,
    /// DELETE
    Delete,
    /// HEAD
    Head,
    /// OPTIONS
    Options,
    /// Match any method.
    Any,
}

impl Method {
    /// Canonical uppercase token, or `*` for [`Method::Any`].
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
            Self::Any => "*",
        }
    }
}

/// Status code newtype so call sites stay readable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusCode(pub u16);

impl StatusCode {
    /// 200
    pub const OK: Self = Self(200);
    /// 201
    pub const CREATED: Self = Self(201);
    /// 204
    pub const NO_CONTENT: Self = Self(204);
    /// 400
    pub const BAD_REQUEST: Self = Self(400);
    /// 404
    pub const NOT_FOUND: Self = Self(404);
    /// 405
    pub const METHOD_NOT_ALLOWED: Self = Self(405);
    /// 500
    pub const INTERNAL: Self = Self(500);

    /// Numeric code.
    pub fn as_u16(self) -> u16 {
        self.0
    }
}

/// Incoming request. Parameters are filled in by the router before the handler runs.
#[derive(Clone, Debug)]
pub struct Request {
    /// Method.
    pub method: Method,
    /// Normalized path, without the query string.
    pub path: String,
    params: BTreeMap<String, String>,
    /// Decoded query map. Later duplicates replace earlier ones.
    pub query: BTreeMap<String, String>,
    /// Header names are stored lowercased.
    pub headers: BTreeMap<String, String>,
    /// Raw body.
    pub body: Vec<u8>,
}

impl Request {
    /// Build a request. `target` may include a `?query`.
    pub fn new(method: Method, target: impl Into<String>) -> Self {
        let target = target.into();
        let (path, query) = util::split_path_query(&target);
        Self {
            method,
            path: util::normalize_path(path),
            params: BTreeMap::new(),
            query: query.map(util::parse_query).unwrap_or_default(),
            headers: BTreeMap::new(),
            body: Vec::new(),
        }
    }

    /// `GET` helper.
    pub fn get(target: impl Into<String>) -> Self {
        Self::new(Method::Get, target)
    }

    /// `POST` helper.
    pub fn post(target: impl Into<String>, body: impl Into<Vec<u8>>) -> Self {
        let mut req = Self::new(Method::Post, target);
        req.body = body.into();
        req
    }

    /// Replace the body.
    pub fn with_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// Insert a header. The name is lowercased.
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers
            .insert(name.into().to_ascii_lowercase(), value.into());
        self
    }

    /// Path parameter captured by `<name>`, `:name`, or `*name`.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.get(name).map(String::as_str)
    }

    /// Parsed path parameter.
    pub fn param_parsed<T: FromStr>(&self, name: &str) -> Option<T> {
        self.param(name)?.parse().ok()
    }

    /// Query value.
    pub fn query_value(&self, name: &str) -> Option<&str> {
        self.query.get(name).map(String::as_str)
    }

    /// Parsed query value.
    pub fn query_parsed<T: FromStr>(&self, name: &str) -> Option<T> {
        self.query_value(name)?.parse().ok()
    }

    /// Header lookup. `name` is matched case-insensitively.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    /// Borrow the raw body.
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// UTF-8 body.
    pub fn body_text(&self) -> Option<&str> {
        std::str::from_utf8(&self.body).ok()
    }

    /// Deserialize the body as JSON.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T> {
        Ok(serde_json::from_slice(&self.body)?)
    }

    /// All captured parameters.
    pub fn params(&self) -> &BTreeMap<String, String> {
        &self.params
    }
}

/// Outgoing response.
#[derive(Clone, Debug)]
pub struct Response {
    /// Status code.
    pub status: StatusCode,
    /// Response headers. Names are stored as provided.
    pub headers: Vec<(String, String)>,
    /// Body bytes.
    pub body: Vec<u8>,
}

impl Response {
    /// Build a response with a single content type.
    pub fn bytes(status: StatusCode, mime: &str, body: Vec<u8>) -> Self {
        Self {
            status,
            headers: vec![("content-type".into(), mime.into())],
            body,
        }
    }

    /// `text/plain; charset=utf-8`
    pub fn text(status: StatusCode, body: impl Into<String>) -> Self {
        Self::bytes(
            status,
            "text/plain; charset=utf-8",
            body.into().into_bytes(),
        )
    }

    /// `text/html; charset=utf-8`
    pub fn html(status: StatusCode, body: impl Into<String>) -> Self {
        Self::bytes(status, "text/html; charset=utf-8", body.into().into_bytes())
    }

    /// JSON body. A serialization failure becomes a 500 text response.
    pub fn json(status: StatusCode, value: &impl Serialize) -> Self {
        match serde_json::to_vec(value) {
            Ok(body) => Self::bytes(status, "application/json", body),
            Err(err) => Self::text(StatusCode::INTERNAL, err.to_string()),
        }
    }

    /// Append a header.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Body as UTF-8, if it is valid.
    pub fn body_text(&self) -> Option<&str> {
        std::str::from_utf8(&self.body).ok()
    }
}

/// Plain-text 404 used when nothing matches.
pub fn not_found(path: &str) -> Response {
    Response::text(StatusCode::NOT_FOUND, format!("route not found: {path}"))
}

/// Low-level response constructor kept for callers migrating from 0.1.
pub fn response(status: StatusCode, mime: &str, data: Vec<u8>) -> Response {
    Response::bytes(status, mime, data)
}

type SyncHandler<S> = Arc<dyn Fn(&S, &Request) -> Response + Send + Sync>;
type AsyncHandler<S> = Arc<dyn Fn(S, Request) -> HandlerFut + Send + Sync>;
type HandlerFut = Pin<Box<dyn Future<Output = Response> + Send>>;

enum Handler<S> {
    Sync(SyncHandler<S>),
    Async(AsyncHandler<S>),
}

struct Route<S> {
    method: Method,
    pattern: Pattern,
    handler: Handler<S>,
}

#[derive(Debug, Clone)]
struct Pattern {
    segs: Vec<Seg>,
}

#[derive(Debug, Clone)]
enum Seg {
    Lit(String),
    Param(String),
    Wild(String),
}

impl Pattern {
    fn compile(route: &str) -> Result<Self> {
        let raw = route.trim().to_string();
        if !raw.starts_with('/') {
            return Err(Error::InvalidRoute(raw, "route must start with '/'".into()));
        }
        let mut segs = Vec::new();
        let parts: Vec<&str> = raw
            .trim_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();
        for (index, part) in parts.iter().enumerate() {
            let name = part
                .strip_prefix('*')
                .or_else(|| param_name(part))
                .filter(|name| !name.is_empty());
            if name.is_some_and(|name| {
                segs.iter()
                    .any(|seg| matches!(seg, Seg::Param(other) if other == name))
            }) {
                return Err(Error::InvalidRoute(
                    raw.clone(),
                    format!("duplicate parameter in '{part}'"),
                ));
            }
            if let Some(name) = part.strip_prefix("*") {
                if index + 1 != parts.len() {
                    return Err(Error::InvalidRoute(
                        raw,
                        "wildcard must be the final segment".into(),
                    ));
                }
                let name = if name.is_empty() { "rest" } else { name };
                validate_ident(&raw, name)?;
                segs.push(Seg::Wild(name.to_string()));
            } else if let Some(name) = param_name(part) {
                validate_ident(&raw, name)?;
                segs.push(Seg::Param(name.to_string()));
            } else if part.contains('<') || part.contains('>') || part.contains(':') {
                return Err(Error::InvalidRoute(
                    raw.clone(),
                    format!("bad segment '{part}'"),
                ));
            } else {
                segs.push(Seg::Lit((*part).to_string()));
            }
        }
        Ok(Self { segs })
    }

    fn match_path(&self, path: &str) -> Option<BTreeMap<String, String>> {
        let parts: Vec<&str> = path
            .trim_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();
        let mut params = BTreeMap::new();
        let mut index = 0usize;
        for seg in &self.segs {
            match seg {
                Seg::Lit(lit) => {
                    if parts.get(index).copied() != Some(lit.as_str()) {
                        return None;
                    }
                    index += 1;
                }
                Seg::Param(name) => {
                    let value = parts.get(index).copied()?;
                    params.insert(name.clone(), value.to_string());
                    index += 1;
                }
                Seg::Wild(name) => {
                    params.insert(name.clone(), parts[index..].join("/"));
                    index = parts.len();
                }
            }
        }
        if index != parts.len() {
            None
        } else {
            Some(params)
        }
    }
}

fn param_name(part: &str) -> Option<&str> {
    if let Some(name) = part.strip_prefix('<') {
        name.strip_suffix('>')
    } else if let Some(name) = part.strip_prefix(':') {
        if name.is_empty() {
            None
        } else {
            Some(name)
        }
    } else {
        None
    }
}

fn validate_ident(route: &str, name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidRoute(
            route.to_string(),
            format!("invalid parameter '{name}'"),
        ))
    }
}

/// Ordered route table. `S` is caller state passed into every handler
/// (`()` when you do not need any).
///
/// Async handlers receive an owned clone of `S` and an owned [`Request`] so
/// the future can be `'static`. Sync handlers borrow both.
pub struct Router<S = ()> {
    routes: Vec<Route<S>>,
    cors: bool,
    _state: std::marker::PhantomData<fn(&S)>,
}

impl<S> Default for Router<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> Router<S> {
    /// Empty router. CORS header `Access-Control-Allow-Origin: *` is on.
    pub fn new() -> Self {
        Self {
            routes: Vec::new(),
            cors: true,
            _state: std::marker::PhantomData,
        }
    }

    /// Turn the permissive CORS header on or off.
    pub fn cors(mut self, enabled: bool) -> Self {
        self.cors = enabled;
        self
    }

    /// Register a synchronous handler.
    pub fn route<F>(mut self, method: Method, path: &str, handler: F) -> Result<Self>
    where
        F: Fn(&S, &Request) -> Response + Send + Sync + 'static,
    {
        self.routes.push(Route {
            method,
            pattern: Pattern::compile(path)?,
            handler: Handler::Sync(Arc::new(handler)),
        });
        Ok(self)
    }

    /// Register an asynchronous handler.
    ///
    /// `S` must be [`Clone`] because the future owns its copy.
    pub fn route_async<F, Fut>(mut self, method: Method, path: &str, handler: F) -> Result<Self>
    where
        S: Clone + Send + Sync + 'static,
        F: Fn(S, Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        let handler = Arc::new(handler);
        let erased: AsyncHandler<S> =
            Arc::new(move |state, request| Box::pin(handler(state, request)) as HandlerFut);
        self.routes.push(Route {
            method,
            pattern: Pattern::compile(path)?,
            handler: Handler::Async(erased),
        });
        Ok(self)
    }

    /// Dispatch and wait, using [`block_on`].
    pub fn dispatch_blocking(&self, state: &S, request: Request) -> Response
    where
        S: Clone,
    {
        block_on(self.dispatch(state, request))
    }

    /// Dispatch one request.
    pub async fn dispatch(&self, state: &S, mut request: Request) -> Response
    where
        S: Clone,
    {
        let path = request.path.clone();
        let mut allowed: Vec<Method> = Vec::new();
        for route in &self.routes {
            let Some(params) = route.pattern.match_path(&path) else {
                continue;
            };
            if route.method != Method::Any && route.method != request.method {
                allowed.push(route.method);
                continue;
            }
            request.params = params;
            let response = match &route.handler {
                Handler::Sync(handler) => handler(state, &request),
                Handler::Async(handler) => handler(state.clone(), request.clone()).await,
            };
            return self.with_cors(response);
        }
        let response = if allowed.is_empty() {
            not_found(&path)
        } else {
            let mut methods: Vec<&str> = Vec::new();
            for method in allowed {
                if !methods.contains(&method.as_str()) {
                    methods.push(method.as_str());
                }
            }
            let allow = methods.join(", ");
            if self.cors && request.method == Method::Options {
                // Without this a browser refuses to send e.g. a JSON POST cross-origin.
                let headers = request
                    .header("access-control-request-headers")
                    .unwrap_or("*");
                Response::bytes(StatusCode::NO_CONTENT, "text/plain", Vec::new())
                    .header("access-control-allow-methods", allow.clone())
                    .header("access-control-allow-headers", headers)
                    .header("allow", allow)
            } else {
                Response::text(
                    StatusCode::METHOD_NOT_ALLOWED,
                    format!("method not allowed: {}", request.method.as_str()),
                )
                .header("allow", allow)
            }
        };
        self.with_cors(response)
    }

    /// Add the permissive origin header unless the handler chose its own.
    fn with_cors(&self, mut response: Response) -> Response {
        const ALLOW_ORIGIN: &str = "access-control-allow-origin";
        if self.cors
            && !response
                .headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(ALLOW_ORIGIN))
        {
            response.headers.push((ALLOW_ORIGIN.into(), "*".into()));
        }
        response
    }
}

impl Router<()> {
    /// `GET` route with no extra state.
    pub fn get<F>(self, path: &str, handler: F) -> Result<Self>
    where
        F: Fn(&(), &Request) -> Response + Send + Sync + 'static,
    {
        self.route(Method::Get, path, handler)
    }

    /// `POST` route with no extra state.
    pub fn post<F>(self, path: &str, handler: F) -> Result<Self>
    where
        F: Fn(&(), &Request) -> Response + Send + Sync + 'static,
    {
        self.route(Method::Post, path, handler)
    }

    /// Async `GET` route with no extra state.
    pub fn get_async<F, Fut>(self, path: &str, handler: F) -> Result<Self>
    where
        F: Fn((), Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        self.route_async(Method::Get, path, handler)
    }

    /// Async `POST` route with no extra state.
    pub fn post_async<F, Fut>(self, path: &str, handler: F) -> Result<Self>
    where
        F: Fn((), Request) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        self.route_async(Method::Post, path, handler)
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Method {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "GET" => Ok(Self::Get),
            "POST" => Ok(Self::Post),
            "PUT" => Ok(Self::Put),
            "PATCH" => Ok(Self::Patch),
            "DELETE" => Ok(Self::Delete),
            "HEAD" => Ok(Self::Head),
            "OPTIONS" => Ok(Self::Options),
            "*" | "ANY" => Ok(Self::Any),
            other => Err(Error::InvalidRoute(other.into(), "unknown method".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn router() -> Router {
        Router::new()
            .get("/hello/<name>", |_s, req| {
                let name = req.param("name").unwrap_or("").to_string();
                let n: i32 = req.query_parsed("n").unwrap_or(1);
                Response::text(StatusCode::OK, format!("{name} x{n}"))
            })
            .unwrap()
            .post("/items", |_s, req| {
                let v: serde_json::Value = req.json().unwrap_or(serde_json::json!({}));
                Response::json(StatusCode::CREATED, &v)
            })
            .unwrap()
            .get("/files/*path", |_s, req| {
                Response::text(StatusCode::OK, req.param("path").unwrap_or("").to_string())
            })
            .unwrap()
            .get_async("/slow/:id", |_s, req| async move {
                let id = req.param("id").unwrap_or("").to_string();
                Response::text(StatusCode::OK, format!("async {id}"))
            })
            .unwrap()
    }

    #[test]
    fn matches_params_query_and_order() {
        let response = router().dispatch_blocking(&(), Request::get("/hello/ada?n=3"));
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(response.body_text(), Some("ada x3"));
        assert!(response
            .headers
            .iter()
            .any(|(k, v)| k == "access-control-allow-origin" && v == "*"));
    }

    #[test]
    fn wildcard_and_async_and_405() {
        let router = router();
        let files = router.dispatch_blocking(&(), Request::get("/files/a/b.txt"));
        assert_eq!(files.body_text(), Some("a/b.txt"));
        let slow = router.dispatch_blocking(&(), Request::get("/slow/9"));
        assert_eq!(slow.body_text(), Some("async 9"));
        let denied = router.dispatch_blocking(&(), Request::new(Method::Delete, "/hello/ada"));
        assert_eq!(denied.status, StatusCode::METHOD_NOT_ALLOWED);
        assert!(denied
            .headers
            .iter()
            .any(|(k, v)| k == "allow" && v.contains("GET")));
    }

    #[test]
    fn not_found_and_json_post() {
        let router = router();
        let missing = router.dispatch_blocking(&(), Request::get("/missing"));
        assert_eq!(missing.status, StatusCode::NOT_FOUND);
        let created =
            router.dispatch_blocking(&(), Request::post("/items", br#"{"ok":true}"#.to_vec()));
        assert_eq!(created.status, StatusCode::CREATED);
        assert_eq!(created.body_text(), Some(r#"{"ok":true}"#));
    }

    #[test]
    fn rejects_bad_patterns() {
        assert!(matches!(
            Router::new().get("hello", |_s, _r| Response::text(StatusCode::OK, "")),
            Err(Error::InvalidRoute(_, _))
        ));
        assert!(matches!(
            Router::new().get("/a/*/b", |_s, _r| Response::text(StatusCode::OK, "")),
            Err(Error::InvalidRoute(_, _))
        ));
    }

    #[test]
    fn normalizes_before_match() {
        let response = router().dispatch_blocking(&(), Request::get("//hello/../hello/ada/"));
        assert_eq!(response.body_text(), Some("ada x1"));
    }
}
