use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::RwLock;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::Context;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::Layer;

pub const DEFAULT_LOG_CAPACITY: usize = 1000;
const MAX_MESSAGE_CHARS: usize = 2000;
const MAX_FIELDS_CHARS: usize = 4000;
const BROADCAST_CAPACITY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn from_tracing(level: &Level) -> Self {
        match *level {
            Level::TRACE => Self::Trace,
            Level::DEBUG => Self::Debug,
            Level::INFO => Self::Info,
            Level::WARN => Self::Warn,
            Level::ERROR => Self::Error,
        }
    }

    pub fn from_filter_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "trace" => Some(Self::Trace),
            "debug" => Some(Self::Debug),
            "info" => Some(Self::Info),
            "warn" | "warning" => Some(Self::Warn),
            "error" | "err" => Some(Self::Error),
            _ => None,
        }
    }

    fn severity_rank(self) -> u8 {
        match self {
            Self::Trace => 0,
            Self::Debug => 1,
            Self::Info => 2,
            Self::Warn => 3,
            Self::Error => 4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub seq: u64,
    pub timestamp: String,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
    pub fields: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct LogCounts {
    pub total: usize,
    pub info: usize,
    pub warn: usize,
    pub error: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogsResponse {
    pub entries: Vec<LogEntry>,
    pub counts: LogCounts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClearLogsResponse {
    pub cleared: usize,
}

struct LogStoreInner {
    entries: VecDeque<LogEntry>,
    next_seq: u64,
    capacity: usize,
}

pub struct LogStore {
    inner: RwLock<LogStoreInner>,
    tx: broadcast::Sender<LogEntry>,
}

impl Default for LogStore {
    fn default() -> Self {
        Self::new(DEFAULT_LOG_CAPACITY)
    }
}

impl LogStore {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(16);
        let (tx, _rx) = broadcast::channel(BROADCAST_CAPACITY);
        Self {
            inner: RwLock::new(LogStoreInner {
                entries: VecDeque::with_capacity(cap.min(256)),
                next_seq: 1,
                capacity: cap,
            }),
            tx,
        }
    }

    pub fn record(
        &self,
        level: LogLevel,
        target: &str,
        message: &str,
        fields: Option<String>,
    ) -> LogEntry {
        let timestamp = Utc::now().to_rfc3339();
        let clean_target = truncate_chars(target.trim(), 160);
        let clean_message = truncate_chars(message.trim(), MAX_MESSAGE_CHARS);
        let clean_fields = fields
            .map(|f| truncate_chars(f.trim(), MAX_FIELDS_CHARS))
            .filter(|f| !f.is_empty());

        let entry = {
            let mut guard = self
                .inner
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let seq = guard.next_seq;
            guard.next_seq = guard.next_seq.saturating_add(1);

            let entry = LogEntry {
                seq,
                timestamp,
                level,
                target: clean_target,
                message: clean_message,
                fields: clean_fields,
            };

            if guard.entries.len() >= guard.capacity {
                guard.entries.pop_front();
            }
            guard.entries.push_back(entry.clone());
            entry
        };

        let _ = self.tx.send(entry.clone());
        entry
    }

    pub fn list(
        &self,
        min_or_exact_level: Option<LogLevel>,
        query: Option<&str>,
        limit: usize,
    ) -> LogsResponse {
        let bounded_limit = limit.clamp(1, DEFAULT_LOG_CAPACITY);
        let q = query
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);

        let guard = self
            .inner
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let mut counts = LogCounts {
            total: guard.entries.len(),
            info: 0,
            warn: 0,
            error: 0,
        };
        for item in &guard.entries {
            match item.level {
                LogLevel::Info => counts.info += 1,
                LogLevel::Warn => counts.warn += 1,
                LogLevel::Error => counts.error += 1,
                LogLevel::Trace | LogLevel::Debug => {}
            }
        }

        let mut filtered: Vec<LogEntry> = guard
            .entries
            .iter()
            .filter(|item| {
                if let Some(target_level) = min_or_exact_level {
                    if target_level == LogLevel::Warn {
                        if item.level.severity_rank() < LogLevel::Warn.severity_rank() {
                            return false;
                        }
                    } else if item.level != target_level {
                        return false;
                    }
                }
                if let Some(ref needle) = q {
                    let in_msg = item.message.to_ascii_lowercase().contains(needle);
                    let in_target = item.target.to_ascii_lowercase().contains(needle);
                    let in_fields = item
                        .fields
                        .as_deref()
                        .map(|f| f.to_ascii_lowercase().contains(needle))
                        .unwrap_or(false);
                    if !in_msg && !in_target && !in_fields {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();

        if filtered.len() > bounded_limit {
            let drain_count = filtered.len() - bounded_limit;
            filtered.drain(..drain_count);
        }

        LogsResponse {
            entries: filtered,
            counts,
        }
    }

    pub fn clear(&self) -> usize {
        let mut guard = self
            .inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let len = guard.entries.len();
        guard.entries.clear();
        len
    }

    pub fn subscribe(&self) -> broadcast::Receiver<LogEntry> {
        self.tx.subscribe()
    }
}

pub struct MemoryLogLayer {
    store: std::sync::Arc<LogStore>,
}

impl MemoryLogLayer {
    pub fn new(store: std::sync::Arc<LogStore>) -> Self {
        Self { store }
    }
}

struct EventFieldVisitor {
    message: String,
    fields: String,
}

impl EventFieldVisitor {
    fn new() -> Self {
        Self {
            message: String::new(),
            fields: String::new(),
        }
    }

    fn push_field(&mut self, name: &str, value: String) {
        let safe_val = if is_sensitive_field(name) {
            "[REDACTED]".to_string()
        } else {
            value
        };

        if name == "message" {
            self.message = safe_val;
            return;
        }

        if !self.fields.is_empty() {
            self.fields.push_str(" | ");
        }
        let _ = write!(&mut self.fields, "{name}={safe_val}");
    }
}

impl Visit for EventFieldVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.push_field(field.name(), value.to_string());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.push_field(field.name(), format!("{value:?}"));
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.push_field(field.name(), value.to_string());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.push_field(field.name(), value.to_string());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.push_field(field.name(), value.to_string());
    }
}

impl<S> Layer<S> for MemoryLogLayer
where
    S: Subscriber + for<'lookup> LookupSpan<'lookup>,
{
    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        let meta = event.metadata();
        let target = meta.target();
        if target == "devbox::logs" {
            return;
        }

        let level = LogLevel::from_tracing(meta.level());
        let mut visitor = EventFieldVisitor::new();
        event.record(&mut visitor);

        // Append span metadata (such as HTTP method/uri from TraceLayer) when helpful.
        if let Some(span) = ctx.event_span(event) {
            let span_name = span.name();
            if visitor.message.is_empty() {
                visitor.message = span_name.to_string();
            }
        }

        let message = if visitor.message.is_empty() {
            meta.name().to_string()
        } else {
            visitor.message
        };

        let fields = if visitor.fields.is_empty() {
            None
        } else {
            Some(visitor.fields)
        };

        self.store.record(level, target, &message, fields);
    }
}

fn is_sensitive_field(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("secret")
        || lower.contains("token")
        || lower.contains("password")
        || lower.contains("api_key")
        || lower.contains("authorization")
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        return input.to_string();
    }
    let mut out: String = input.chars().take(max_chars.saturating_sub(3)).collect();
    out.push_str("...");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::layer::SubscriberExt;

    #[test]
    fn ring_buffer_caps_capacity_filters_and_clears() {
        let store = LogStore::new(20);
        for idx in 0..25 {
            let level = if idx % 5 == 0 {
                LogLevel::Error
            } else {
                LogLevel::Info
            };
            store.record(level, "devbox::test", &format!("event {idx}"), None);
        }

        let all = store.list(None, None, 100);
        assert_eq!(all.counts.total, 20);
        assert_eq!(all.entries.first().map(|e| e.seq), Some(6));

        let errs = store.list(Some(LogLevel::Error), Some("event 20"), 50);
        assert_eq!(errs.entries.len(), 1);
        assert_eq!(errs.entries[0].message, "event 20");

        let cleared = store.clear();
        assert_eq!(cleared, 20);
        assert_eq!(store.list(None, None, 50).counts.total, 0);
    }

    #[test]
    fn tracing_layer_captures_and_redacts_secrets() {
        let store = std::sync::Arc::new(LogStore::new(32));
        let subscriber =
            tracing_subscriber::registry().with(MemoryLogLayer::new(std::sync::Arc::clone(&store)));

        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(api_key = "sk-secret-1234", job_id = "abc", "upscale failed");
        });

        let list = store.list(Some(LogLevel::Warn), None, 10);
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].level, LogLevel::Warn);
        assert_eq!(list.entries[0].message, "upscale failed");
        let fields = list.entries[0].fields.as_deref().unwrap_or("");
        assert!(!fields.contains("sk-secret-1234"));
        assert!(fields.contains("[REDACTED]"));
        assert!(fields.contains("job_id=\"abc\"") || fields.contains("job_id=abc"));
    }
}
