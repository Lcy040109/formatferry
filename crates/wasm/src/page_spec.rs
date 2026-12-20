use crate::WasmError;

/// 解析 `"1-3,5,8-"` 形式的页码表达式，返回 0 基页索引（按出现顺序，可重复）。
pub fn parse_page_spec(spec: &str, page_count: usize) -> Result<Vec<usize>, WasmError> {
    let mut pages = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((a, b)) = part.split_once('-') {
            let start = if a.trim().is_empty() {
                1
            } else {
                a.trim()
                    .parse::<usize>()
                    .map_err(|_| WasmError::invalid(format!("bad page range: {part}")))?
            };
            let end = if b.trim().is_empty() {
                page_count
            } else {
                b.trim()
                    .parse::<usize>()
                    .map_err(|_| WasmError::invalid(format!("bad page range: {part}")))?
            };
            if start == 0 || end == 0 || start > end || end > page_count {
                return Err(WasmError::invalid(format!(
                    "page range {part} is outside 1..{page_count}"
                )));
            }
            for p in start..=end {
                pages.push(p - 1);
            }
        } else {
            let p = part
                .parse::<usize>()
                .map_err(|_| WasmError::invalid(format!("bad page number: {part}")))?;
            if p == 0 || p > page_count {
                return Err(WasmError::invalid(format!(
                    "page {p} is outside 1..{page_count}"
                )));
            }
            pages.push(p - 1);
        }
    }
    if pages.is_empty() {
        return Err(WasmError::invalid("page selection is empty"));
    }
    Ok(pages)
}

/// 把整数参数夹到 `[min, max]`，缺省用 `default`。
pub fn clamp_i64(raw: Option<&str>, default: i64, min: i64, max: i64) -> i64 {
    raw.and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(default)
        .clamp(min, max)
}
