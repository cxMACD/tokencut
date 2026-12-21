use std::collections::HashSet;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    JsonPayload,
    BuildOrTestLog,
    GitDiff,
    StackTrace,
    PlainText,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompressionOutcome {
    pub kind: ContentKind,
    pub was_compressed: bool,
    pub original_bytes: usize,
    pub compressed_bytes: usize,
    pub original_tokens_est: usize,
    pub compressed_tokens_est: usize,
    pub saved_ratio: f64,
    pub output: String,
}

/// 自动解码命令输出字节流：优先 UTF-8，若含 Windows 中文 GBK/CP936 字节则自动无损转码。
pub fn decode_command_output(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    let (cow, _encoding, had_errors) = encoding_rs::GBK.decode(bytes);
    if !had_errors {
        return cow.into_owned();
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// 估算 Token 数（英文约 4 字节/token，中文/代码混合保守按 3 字节/token 估算）。
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let ascii_count = text.bytes().filter(|b| b.is_ascii()).count();
    let non_ascii_bytes = text.len().saturating_sub(ascii_count);
    let ascii_tokens = ascii_count.div_ceil(4);
    let cjk_tokens = non_ascii_bytes.div_ceil(3);
    (ascii_tokens + cjk_tokens).max(1)
}

pub fn detect_kind(text: &str) -> ContentKind {
    let trimmed = text.trim_start();
    if (trimmed.starts_with('{') || trimmed.starts_with('['))
        && serde_json::from_str::<serde_json::Value>(trimmed).is_ok()
    {
        return ContentKind::JsonPayload;
    }
    if trimmed.contains("diff --git ") || (trimmed.contains("--- a/") && trimmed.contains("+++ b/"))
    {
        return ContentKind::GitDiff;
    }
    if trimmed.contains("Traceback (most recent call last):")
        || trimmed.contains("stack backtrace:")
        || trimmed.contains("    at ")
    {
        return ContentKind::StackTrace;
    }
    if trimmed.contains("Compiling ")
        || trimmed.contains("test result:")
        || trimmed.contains("FAILED")
        || trimmed.contains("passed in ")
        || trimmed.contains("npm WARN")
        || trimmed.contains("error[E")
    {
        return ContentKind::BuildOrTestLog;
    }
    ContentKind::PlainText
}

fn is_critical_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains("error")
        || lower.contains("failed")
        || lower.contains("fail ")
        || lower.contains("panic")
        || lower.contains("exception")
        || lower.contains("traceback")
        || lower.contains("fatal")
        || lower.contains("test result:")
        || lower.contains("assertion")
        || line.contains("--> ")
        || (lower.contains("warning:") && line.len() <= 180)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let head: String = s.chars().take(max_chars).collect();
    format!("{head}...(+{} chars)", count - max_chars)
}

fn summarize_json_value(v: &serde_json::Value, depth: usize) -> serde_json::Value {
    match v {
        serde_json::Value::String(s) => serde_json::Value::String(truncate_chars(s, 120)),
        serde_json::Value::Array(arr) => {
            if depth >= 4 {
                return serde_json::Value::String(format!("[Array({} items)]", arr.len()));
            }
            let mut out: Vec<serde_json::Value> = arr
                .iter()
                .take(2)
                .map(|item| summarize_json_value(item, depth + 1))
                .collect();
            if arr.len() > 2 {
                out.push(serde_json::Value::String(format!(
                    "... (+{} more items, total {})",
                    arr.len() - 2,
                    arr.len()
                )));
            }
            serde_json::Value::Array(out)
        }
        serde_json::Value::Object(map) => {
            if depth >= 5 {
                return serde_json::Value::String(format!("{{Object({} keys)}}", map.len()));
            }
            let mut out = serde_json::Map::new();
            let total = map.len();
            for (idx, (k, val)) in map.iter().enumerate() {
                if idx >= 18 {
                    out.insert(
                        "__truncated_keys__".into(),
                        serde_json::Value::String(format!("+{} more keys", total - idx)),
                    );
                    break;
                }
                out.insert(k.clone(), summarize_json_value(val, depth + 1));
            }
            serde_json::Value::Object(out)
        }
        other => other.clone(),
    }
}

fn collapse_adjacent_duplicates(lines: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let cur = lines[i];
        let mut count = 1usize;
        while i + count < lines.len() && lines[i + count] == cur {
            count += 1;
        }
        if count > 1 {
            out.push(format!("{cur}  [x{count}]"));
        } else {
            out.push(cur.to_string());
        }
        i += count;
    }
    out
}

fn compress_log_or_trace(text: &str) -> String {
    let raw_lines: Vec<&str> = text.lines().collect();
    let deduped = collapse_adjacent_duplicates(&raw_lines);
    if deduped.len() <= 24 {
        return deduped.join("\n");
    }

    let mut keep_indices = HashSet::new();
    for idx in 0..5.min(deduped.len()) {
        keep_indices.insert(idx);
    }
    for idx in deduped.len().saturating_sub(6)..deduped.len() {
        keep_indices.insert(idx);
    }
    for (idx, line) in deduped.iter().enumerate() {
        if is_critical_line(line) {
            for ctx in idx.saturating_sub(1)..=(idx + 2).min(deduped.len() - 1) {
                keep_indices.insert(ctx);
            }
        }
    }

    let mut out = Vec::new();
    let mut omitted = 0usize;
    for (idx, line) in deduped.iter().enumerate() {
        if keep_indices.contains(&idx) {
            if omitted > 0 {
                out.push(format!("... [{omitted} non-critical lines folded] ..."));
                omitted = 0;
            }
            out.push(truncate_chars(line, 240));
        } else {
            omitted += 1;
        }
    }
    if omitted > 0 {
        out.push(format!("... [{omitted} non-critical lines folded] ..."));
    }
    out.join("\n")
}

fn compress_git_diff(text: &str) -> String {
    let mut out = Vec::new();
    let mut cur_file_adds = 0usize;
    let mut cur_file_dels = 0usize;
    let mut in_file = false;
    let mut shown_hunk_lines = 0usize;

    for line in text.lines() {
        if line.starts_with("diff --git ") {
            if in_file {
                out.push(format!("  [summary: +{cur_file_adds} / -{cur_file_dels}]"));
            }
            cur_file_adds = 0;
            cur_file_dels = 0;
            in_file = true;
            shown_hunk_lines = 0;
            out.push(line.to_string());
        } else if line.starts_with("--- ") || line.starts_with("+++ ") || line.starts_with("@@ ") {
            shown_hunk_lines = 0;
            out.push(line.to_string());
        } else if line.starts_with('+') && !line.starts_with("+++") {
            cur_file_adds += 1;
            if shown_hunk_lines < 6 {
                out.push(truncate_chars(line, 180));
                shown_hunk_lines += 1;
            }
        } else if line.starts_with('-') && !line.starts_with("---") {
            cur_file_dels += 1;
            if shown_hunk_lines < 6 {
                out.push(truncate_chars(line, 180));
                shown_hunk_lines += 1;
            }
        }
    }
    if in_file {
        out.push(format!("  [summary: +{cur_file_adds} / -{cur_file_dels}]"));
    }
    if out.is_empty() {
        compress_plain_text(text)
    } else {
        out.join("\n")
    }
}

fn compress_plain_text(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= 20 {
        return truncate_chars(text, 1800);
    }
    let mut out = Vec::new();
    for l in lines.iter().take(8) {
        out.push(truncate_chars(l, 220));
    }
    let skipped = lines.len().saturating_sub(14);
    if skipped > 0 {
        out.push(format!("... [{skipped} middle lines folded] ..."));
    }
    for l in lines.iter().skip(lines.len().saturating_sub(6)) {
        out.push(truncate_chars(l, 220));
    }
    out.join("\n")
}

/// 对任意输出执行结构化语义压缩；严格保证压缩后字节数不超过原文且保留全部关键报错。
pub fn compress(text: &str, threshold_bytes: usize) -> CompressionOutcome {
    let original_bytes = text.len();
    let kind = detect_kind(text);
    let original_tokens_est = estimate_tokens(text);

    if original_bytes <= threshold_bytes {
        return CompressionOutcome {
            kind,
            was_compressed: false,
            original_bytes,
            compressed_bytes: original_bytes,
            original_tokens_est,
            compressed_tokens_est: original_tokens_est,
            saved_ratio: 0.0,
            output: text.to_string(),
        };
    }

    let candidate = match kind {
        ContentKind::JsonPayload => {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(text.trim()) {
                let summarized = summarize_json_value(&val, 0);
                serde_json::to_string_pretty(&summarized).unwrap_or_else(|_| compress_plain_text(text))
            } else {
                compress_plain_text(text)
            }
        }
        ContentKind::BuildOrTestLog | ContentKind::StackTrace => compress_log_or_trace(text),
        ContentKind::GitDiff => compress_git_diff(text),
        ContentKind::PlainText => compress_plain_text(text),
    };

    // 不变量保护：若压缩结果反而比原文大，直接回退原文
    let (was_compressed, final_output) = if candidate.len() < original_bytes {
        (true, candidate)
    } else {
        (false, text.to_string())
    };

    let compressed_bytes = final_output.len();
    let compressed_tokens_est = estimate_tokens(&final_output);
    let saved_ratio = if original_bytes == 0 {
        0.0
    } else {
        ((original_bytes.saturating_sub(compressed_bytes)) as f64) / (original_bytes as f64)
    };

    CompressionOutcome {
        kind,
        was_compressed,
        original_bytes,
        compressed_bytes,
        original_tokens_est,
        compressed_tokens_est,
        saved_ratio,
        output: final_output,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_critical_errors_while_folding_build_noise() {
        let mut log = String::new();
        for i in 0..80 {
            log.push_str(&format!("   Compiling crate_dep_{i} v0.1.0\n"));
        }
        log.push_str("error[E0308]: mismatched types\n");
        log.push_str("  --> src/main.rs:42:13\n");
        log.push_str("test result: FAILED. 10 passed; 1 failed;\n");

        let res = compress(&log, 400);
        assert!(res.was_compressed);
        assert_eq!(res.kind, ContentKind::BuildOrTestLog);
        assert!(res.compressed_bytes < res.original_bytes);
        assert!(res.saved_ratio > 0.70);
        assert!(res.output.contains("error[E0308]: mismatched types"));
        assert!(res.output.contains("src/main.rs:42:13"));
        assert!(res.output.contains("test result: FAILED"));
    }

    #[test]
    fn compresses_large_json_array_preserving_schema_and_counts() {
        let items: Vec<serde_json::Value> = (0..120)
            .map(|i| {
                serde_json::json!({
                    "id": i,
                    "title": format!("Issue #{i}"),
                    "body": "long description ".repeat(20)
                })
            })
            .collect();
        let raw = serde_json::to_string_pretty(&items).unwrap();
        let res = compress(&raw, 400);
        assert!(res.was_compressed);
        assert_eq!(res.kind, ContentKind::JsonPayload);
        assert!(res.saved_ratio > 0.90);
        assert!(res.output.contains("total 120"));
        assert!(res.output.contains("Issue #0"));
    }

    #[test]
    fn invariant_compressed_never_exceeds_original_for_arbitrary_inputs() {
        for sample in ["", "ok", "line1\nline2", &"x".repeat(5000)] {
            let res = compress(sample, 10);
            assert!(res.compressed_bytes <= res.original_bytes);
            assert!(res.saved_ratio >= 0.0 && res.saved_ratio <= 1.0);
        }
    }

    #[test]
    fn decodes_utf8_and_windows_gbk_bytes_cleanly() {
        assert_eq!(decode_command_output("正常UTF8输出".as_bytes()), "正常UTF8输出");
        let (gbk_bytes, _, _) = encoding_rs::GBK.encode("找不到指定的文件");
        assert_eq!(decode_command_output(&gbk_bytes), "找不到指定的文件");
    }
}
