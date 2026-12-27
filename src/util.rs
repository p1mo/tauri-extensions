//! Small helpers shared by the public modules.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

/// Block the current thread until `future` completes.
///
/// This is a tiny executor for route handlers and examples. It does not start
/// a thread pool. Pending futures park the current thread and resume when
/// [`Waker::wake`](std::task::Waker::wake) is called.
pub fn block_on<F: Future>(future: F) -> F::Output {
    struct ThreadWaker(std::thread::Thread);

    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    let mut future = Pin::from(Box::new(future));
    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}

/// Collapse `.`, `..`, duplicate slashes, and a trailing slash (except the root).
pub fn normalize_path(path: &str) -> String {
    let (path, _query) = split_path_query(path);
    let decoded = percent_decode(path);
    let mut out: Vec<&str> = Vec::new();
    for seg in decoded.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    if out.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", out.join("/"))
    }
}

pub(crate) fn split_path_query(input: &str) -> (&str, Option<&str>) {
    match input.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (input, None),
    }
}

pub(crate) fn percent_decode(value: &str) -> String {
    percent_encoding::percent_decode_str(value)
        .decode_utf8_lossy()
        .into_owned()
}

#[cfg(feature = "router")]
pub(crate) fn parse_query(query: &str) -> std::collections::BTreeMap<String, String> {
    let mut map = std::collections::BTreeMap::new();
    if query.is_empty() {
        return map;
    }
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode(&key.replace('+', " "));
        let value = percent_decode(&value.replace('+', " "));
        if !key.is_empty() {
            map.insert(key, value);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_dot_segments_and_slashes() {
        assert_eq!(normalize_path("//a/../b/./c/"), "/b/c");
        assert_eq!(normalize_path(""), "/");
        assert_eq!(normalize_path("/"), "/");
        assert_eq!(normalize_path("/a/%2E%2E/b"), "/b");
        assert_eq!(normalize_path("/docs?x=1"), "/docs");
    }

    #[cfg(feature = "router")]
    #[test]
    fn parses_and_decodes_query() {
        let q = parse_query("name=Ada%20Lovelace&q=a%2Bb&empty=&flag");
        assert_eq!(q.get("name").map(String::as_str), Some("Ada Lovelace"));
        assert_eq!(q.get("q").map(String::as_str), Some("a+b"));
        assert_eq!(q.get("empty").map(String::as_str), Some(""));
        assert_eq!(q.get("flag").map(String::as_str), Some(""));
    }
}
