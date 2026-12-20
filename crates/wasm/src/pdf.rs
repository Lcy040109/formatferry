//! 内存版 PDF 结构操作（lopdf，纯 Rust）。
//!
//! 覆盖合并 / 拆分 / 抽取 / 重排 / 旋转 / 水印 / 解密 / 加密。
//! 压缩（Ghostscript）、位图化（Poppler）、文本抽取（pdftotext）、图片抽取（pdfimages）
//! 依赖外部命令，不在本子集内。

use crate::page_spec::{clamp_i64, parse_page_spec};
use crate::{InputFile, OutputFile, WasmError};
use lopdf::content::{Content, Operation};
use lopdf::{
    dictionary, Document, EncryptionState, EncryptionVersion, LoadOptions, Object, ObjectId,
    Permissions, Stream,
};
use std::collections::HashMap;

fn load(data: &[u8]) -> Result<Document, WasmError> {
    Document::load_mem(data).map_err(|e| WasmError::invalid(format!("cannot parse PDF: {e}")))
}

fn save(doc: &mut Document) -> Result<Vec<u8>, WasmError> {
    doc.renumber_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| WasmError::invalid(format!("cannot write PDF: {e}")))?;
    Ok(out)
}

fn copy_dict(
    src: &Document,
    dict: &lopdf::Dictionary,
    dst: &mut Document,
    map: &mut HashMap<ObjectId, ObjectId>,
    counter: &mut u32,
) -> lopdf::Dictionary {
    let mut out = lopdf::Dictionary::new();
    for (k, v) in dict.iter() {
        out.set(k.clone(), copy_obj(src, v, dst, map, counter));
    }
    out
}

fn copy_obj(
    src: &Document,
    obj: &Object,
    dst: &mut Document,
    map: &mut HashMap<ObjectId, ObjectId>,
    counter: &mut u32,
) -> Object {
    match obj {
        Object::Reference(id) => Object::Reference(clone_ref(src, *id, dst, map, counter)),
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|o| copy_obj(src, o, dst, map, counter))
                .collect(),
        ),
        Object::Dictionary(d) => Object::Dictionary(copy_dict(src, d, dst, map, counter)),
        Object::Stream(s) => Object::Stream(Stream {
            dict: copy_dict(src, &s.dict, dst, map, counter),
            content: s.content.clone(),
            allows_compression: s.allows_compression,
            start_position: None,
        }),
        other => other.clone(),
    }
}

fn clone_ref(
    src: &Document,
    id: ObjectId,
    dst: &mut Document,
    map: &mut HashMap<ObjectId, ObjectId>,
    counter: &mut u32,
) -> ObjectId {
    if let Some(existing) = map.get(&id) {
        return *existing;
    }
    let new_id = (*counter, 0u16);
    *counter += 1;
    map.insert(id, new_id);
    if let Ok(obj) = src.get_object(id) {
        let cloned = copy_obj(src, obj, dst, map, counter);
        dst.objects.insert(new_id, cloned);
    }
    new_id
}

fn inherited_attr(src: &Document, page_id: ObjectId, key: &[u8]) -> Option<Object> {
    let mut current = page_id;
    for _ in 0..16 {
        let dict = src.get_dictionary(current).ok()?;
        if let Ok(value) = dict.get(key) {
            return Some(value.clone());
        }
        match dict.get(b"Parent").and_then(|p| p.as_reference()) {
            Ok(parent) => current = parent,
            Err(_) => break,
        }
    }
    None
}

fn build_subset(src: &Document, pages: &[ObjectId]) -> Result<Document, WasmError> {
    let mut dst = Document::with_version("1.5");
    // 先用 add_object 分配空 Pages，保证 max_id 连续，避免手工 ID 与克隆对象撞号。
    let pages_id = dst.add_object(dictionary! {
        "Type" => "Pages",
        "Kids" => Object::Array(Vec::<Object>::new()),
        "Count" => 0,
    });
    let mut counter = dst.max_id + 1;
    let mut map: HashMap<ObjectId, ObjectId> = HashMap::new();
    let mut kids: Vec<Object> = Vec::new();

    for page_id in pages {
        let new_id = clone_ref(src, *page_id, &mut dst, &mut map, &mut counter);
        for key in [b"MediaBox".as_slice(), b"Resources", b"Rotate", b"CropBox"] {
            let needs = dst
                .get_dictionary(new_id)
                .map(|d| d.get(key).is_err())
                .unwrap_or(true);
            if needs {
                if let Some(value) = inherited_attr(src, *page_id, key) {
                    let copied = copy_obj(src, &value, &mut dst, &mut map, &mut counter);
                    if let Ok(dict) = dst.get_dictionary_mut(new_id) {
                        dict.set(key.to_vec(), copied);
                    }
                }
            }
        }
        if let Ok(dict) = dst.get_dictionary_mut(new_id) {
            dict.set("Parent", Object::Reference(pages_id));
        }
        kids.push(Object::Reference(new_id));
    }

    dst.set_object(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(kids),
            "Count" => pages.len() as i64,
        }),
    );
    // 先把克隆占用的最大对象号回写，避免 add_object 再分配出撞号 ID 覆盖页面。
    dst.max_id = counter - 1;
    let catalog_id = dst.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    dst.trailer.set("Root", Object::Reference(catalog_id));
    Ok(dst)
}

fn clone_ref_keyed(
    src: &Document,
    id: ObjectId,
    dst: &mut Document,
    map: &mut HashMap<(usize, ObjectId), ObjectId>,
    doc_idx: usize,
    counter: &mut u32,
) -> ObjectId {
    if let Some(existing) = map.get(&(doc_idx, id)) {
        return *existing;
    }
    let new_id = (*counter, 0u16);
    *counter += 1;
    map.insert((doc_idx, id), new_id);
    if let Ok(obj) = src.get_object(id) {
        let cloned = copy_obj_keyed(src, obj, dst, map, doc_idx, counter);
        dst.objects.insert(new_id, cloned);
    }
    new_id
}

fn copy_obj_keyed(
    src: &Document,
    obj: &Object,
    dst: &mut Document,
    map: &mut HashMap<(usize, ObjectId), ObjectId>,
    doc_idx: usize,
    counter: &mut u32,
) -> Object {
    match obj {
        Object::Reference(id) => {
            Object::Reference(clone_ref_keyed(src, *id, dst, map, doc_idx, counter))
        }
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|o| copy_obj_keyed(src, o, dst, map, doc_idx, counter))
                .collect(),
        ),
        Object::Dictionary(d) => {
            let mut out = lopdf::Dictionary::new();
            for (k, v) in d.iter() {
                out.set(
                    k.clone(),
                    copy_obj_keyed(src, v, dst, map, doc_idx, counter),
                );
            }
            Object::Dictionary(out)
        }
        Object::Stream(s) => {
            let mut dict = lopdf::Dictionary::new();
            for (k, v) in s.dict.iter() {
                dict.set(
                    k.clone(),
                    copy_obj_keyed(src, v, dst, map, doc_idx, counter),
                );
            }
            Object::Stream(Stream {
                dict,
                content: s.content.clone(),
                allows_compression: s.allows_compression,
                start_position: None,
            })
        }
        other => other.clone(),
    }
}

fn page_ids(doc: &Document) -> Vec<ObjectId> {
    doc.get_pages().into_values().collect()
}

fn require_text<'a>(params: &'a HashMap<String, String>, key: &str) -> Result<&'a str, WasmError> {
    params
        .get(key)
        .map(|v| v.as_str())
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| WasmError::invalid(format!("missing required parameter: {key}")))
}

pub fn merge(inputs: &[InputFile]) -> Result<Vec<OutputFile>, WasmError> {
    if inputs.len() < 2 {
        return Err(WasmError::invalid("merge needs at least two PDFs"));
    }
    let mut loaded: Vec<(Document, Vec<ObjectId>)> = Vec::new();
    for input in inputs {
        let doc = load(&input.data)?;
        let pages = page_ids(&doc);
        if pages.is_empty() {
            return Err(WasmError::invalid(format!("{} has no pages", input.name)));
        }
        loaded.push((doc, pages));
    }

    let mut dst = Document::with_version("1.5");
    let pages_id = dst.add_object(dictionary! {
        "Type" => "Pages",
        "Kids" => Object::Array(Vec::<Object>::new()),
        "Count" => 0,
    });
    let mut counter = dst.max_id + 1;
    let mut map: HashMap<(usize, ObjectId), ObjectId> = HashMap::new();
    let mut kids: Vec<Object> = Vec::new();
    let mut total_pages = 0usize;

    for (doc_idx, (src, pages)) in loaded.iter().enumerate() {
        for page_id in pages {
            let new_id = clone_ref_keyed(src, *page_id, &mut dst, &mut map, doc_idx, &mut counter);
            if let Some(value) = inherited_attr(src, *page_id, b"MediaBox") {
                let copied = copy_obj(src, &value, &mut dst, &mut HashMap::new(), &mut counter);
                if let Ok(d) = dst.get_dictionary_mut(new_id) {
                    if d.get(b"MediaBox").is_err() {
                        d.set("MediaBox", copied);
                    }
                }
            }
            if let Ok(d) = dst.get_dictionary_mut(new_id) {
                d.set("Parent", Object::Reference(pages_id));
            }
            kids.push(Object::Reference(new_id));
            total_pages += 1;
        }
    }

    dst.set_object(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(kids),
            "Count" => total_pages as i64,
        }),
    );
    // 先把克隆占用的最大对象号回写，避免 add_object 再分配出撞号 ID 覆盖页面。
    dst.max_id = counter - 1;
    let catalog_id = dst.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    dst.trailer.set("Root", Object::Reference(catalog_id));

    let data = save(&mut dst)?;
    Ok(vec![OutputFile {
        name: "merged.pdf".into(),
        data,
    }])
}

pub fn split(
    inputs: &[InputFile],
    params: &HashMap<String, String>,
) -> Result<Vec<OutputFile>, WasmError> {
    let input = inputs
        .first()
        .ok_or_else(|| WasmError::invalid("split needs one PDF"))?;
    let doc = load(&input.data)?;
    let ids = page_ids(&doc);
    let mode = params.get("mode").map(|v| v.as_str()).unwrap_or("each");

    let mut groups: Vec<Vec<ObjectId>> = Vec::new();
    match mode {
        "each" => {
            for id in &ids {
                groups.push(vec![*id]);
            }
        }
        "every_n" => {
            let n = clamp_i64(params.get("every_n").map(|v| v.as_str()), 5, 1, 500) as usize;
            for chunk in ids.chunks(n) {
                groups.push(chunk.to_vec());
            }
        }
        "ranges" => {
            let spec = require_text(params, "ranges")?;
            for part in spec.split(';') {
                let pages = parse_page_spec(part, ids.len())?;
                groups.push(pages.into_iter().map(|i| ids[i]).collect());
            }
        }
        other => return Err(WasmError::invalid(format!("unknown split mode: {other}"))),
    }
    if groups.len() > 200 {
        return Err(WasmError::invalid(
            "split would create more than 200 files; use ranges mode",
        ));
    }

    let mut outputs = Vec::new();
    for (idx, group) in groups.iter().enumerate() {
        let mut sub = build_subset(&doc, group)?;
        let data = save(&mut sub)?;
        outputs.push(OutputFile {
            name: format!("part-{:03}.pdf", idx + 1),
            data,
        });
    }
    Ok(outputs)
}

pub fn extract_pages(
    inputs: &[InputFile],
    params: &HashMap<String, String>,
) -> Result<Vec<OutputFile>, WasmError> {
    let input = inputs
        .first()
        .ok_or_else(|| WasmError::invalid("extract needs one PDF"))?;
    let doc = load(&input.data)?;
    let ids = page_ids(&doc);
    let spec = require_text(params, "pages")?;
    let selected = parse_page_spec(spec, ids.len())?;
    let ordered: Vec<ObjectId> = selected.iter().map(|i| ids[*i]).collect();
    let mut sub = build_subset(&doc, &ordered)?;
    let data = save(&mut sub)?;
    Ok(vec![OutputFile {
        name: "extracted.pdf".into(),
        data,
    }])
}

pub fn reorder(
    inputs: &[InputFile],
    params: &HashMap<String, String>,
) -> Result<Vec<OutputFile>, WasmError> {
    let input = inputs
        .first()
        .ok_or_else(|| WasmError::invalid("reorder needs one PDF"))?;
    let doc = load(&input.data)?;
    let ids = page_ids(&doc);
    let spec = require_text(params, "order")?;
    let order = parse_page_spec(spec, ids.len())?;
    let mut seen = vec![false; ids.len()];
    for idx in &order {
        seen[*idx] = true;
    }
    if seen.iter().any(|s| !s) || order.len() != ids.len() {
        return Err(WasmError::invalid(
            "reorder must list every page exactly once",
        ));
    }
    let ordered: Vec<ObjectId> = order.iter().map(|i| ids[*i]).collect();
    let mut sub = build_subset(&doc, &ordered)?;
    let data = save(&mut sub)?;
    Ok(vec![OutputFile {
        name: "reordered.pdf".into(),
        data,
    }])
}

pub fn rotate(
    inputs: &[InputFile],
    params: &HashMap<String, String>,
) -> Result<Vec<OutputFile>, WasmError> {
    let input = inputs
        .first()
        .ok_or_else(|| WasmError::invalid("rotate needs one PDF"))?;
    let mut doc = load(&input.data)?;
    let angle = clamp_i64(params.get("angle").map(|v| v.as_str()), 90, 0, 270);
    let page_map = doc.get_pages();
    let target: Vec<u32> = match params.get("pages").map(|v| v.as_str()) {
        Some(spec) if !spec.trim().is_empty() => {
            let idx = parse_page_spec(spec, page_map.len())?;
            idx.into_iter().map(|i| (i + 1) as u32).collect()
        }
        _ => page_map.keys().copied().collect(),
    };
    for number in target {
        let Some(page_id) = page_map.get(&number).copied() else {
            continue;
        };
        let current = doc
            .get_dictionary(page_id)
            .ok()
            .and_then(|d| d.get(b"Rotate").ok().and_then(|o| o.as_i64().ok()))
            .unwrap_or(0);
        let next = ((current + angle) % 360 + 360) % 360;
        if let Ok(dict) = doc.get_dictionary_mut(page_id) {
            dict.set("Rotate", Object::Integer(next));
        }
    }
    let data = save(&mut doc)?;
    Ok(vec![OutputFile {
        name: "rotated.pdf".into(),
        data,
    }])
}

pub fn watermark(
    inputs: &[InputFile],
    params: &HashMap<String, String>,
) -> Result<Vec<OutputFile>, WasmError> {
    let input = inputs
        .first()
        .ok_or_else(|| WasmError::invalid("watermark needs one PDF"))?;
    let mut doc = load(&input.data)?;
    let text = require_text(params, "text")?;
    if !text.is_ascii() {
        return Err(WasmError::invalid(
            "watermark text must be ASCII (built-in Helvetica has no CJK glyphs)",
        ));
    }
    let size = clamp_i64(params.get("size").map(|v| v.as_str()), 48, 8, 200) as f64;
    let opacity = clamp_i64(params.get("opacity").map(|v| v.as_str()), 12, 1, 100) as f64 / 100.0;
    let angle_deg = clamp_i64(params.get("angle").map(|v| v.as_str()), 45, 0, 180) as f64;

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let gs_id = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => opacity,
        "CA" => opacity,
    });

    let pages: Vec<(u32, ObjectId)> = doc.get_pages().into_iter().collect();
    for (_number, page_id) in pages {
        let media = doc
            .get_dictionary(page_id)
            .ok()
            .and_then(|d| {
                d.get(b"MediaBox")
                    .ok()
                    .and_then(|o| o.as_array().ok())
                    .cloned()
            })
            .map(|arr| {
                (
                    arr.first()
                        .and_then(|o| o.as_f32().ok())
                        .map(|v| v as f64)
                        .unwrap_or(0.0),
                    arr.get(1)
                        .and_then(|o| o.as_f32().ok())
                        .map(|v| v as f64)
                        .unwrap_or(0.0),
                    arr.get(2)
                        .and_then(|o| o.as_f32().ok())
                        .map(|v| v as f64)
                        .unwrap_or(595.0),
                    arr.get(3)
                        .and_then(|o| o.as_f32().ok())
                        .map(|v| v as f64)
                        .unwrap_or(842.0),
                )
            })
            .unwrap_or((0.0, 0.0, 595.0, 842.0));
        let (x0, y0, x1, y1) = media;
        let width = (x1 - x0).abs().max(1.0);
        let height = (y1 - y0).abs().max(1.0);
        let cx = x0 + width / 2.0;
        let cy = y0 + height / 2.0;

        let rad = angle_deg.to_radians();
        let cos = rad.cos();
        let sin = rad.sin();
        let text_width = text.len() as f64 * size * 0.5;
        let offset = text_width / 2.0;
        let tx = cx - offset * cos;
        let ty = cy - offset * sin;

        let content = Content {
            operations: vec![
                Operation::new("q", vec![]),
                Operation::new("gs", vec![Object::Name(b"GS0".to_vec())]),
                Operation::new("BT", vec![]),
                Operation::new(
                    "Tf",
                    vec![Object::Name(b"F1".to_vec()), Object::Real(size as f32)],
                ),
                Operation::new(
                    "Tm",
                    vec![
                        Object::Real(cos as f32),
                        Object::Real(sin as f32),
                        Object::Real(-sin as f32),
                        Object::Real(cos as f32),
                        Object::Real(tx as f32),
                        Object::Real(ty as f32),
                    ],
                ),
                Operation::new("Tj", vec![Object::string_literal(text.as_bytes())]),
                Operation::new("ET", vec![]),
                Operation::new("Q", vec![]),
            ],
        };
        let stream = content
            .encode()
            .map_err(|e| WasmError::invalid(format!("watermark: {e}")))?;
        doc.add_page_contents(page_id, stream)
            .map_err(|e| WasmError::invalid(format!("watermark: {e}")))?;

        let resources_ref = doc
            .get_dictionary(page_id)
            .ok()
            .and_then(|d| d.get(b"Resources").ok().and_then(|o| o.as_reference().ok()));
        let res_dict: &mut lopdf::Dictionary = match resources_ref {
            Some(rid) => doc
                .get_dictionary_mut(rid)
                .map_err(|e| WasmError::invalid(format!("watermark: {e}")))?,
            None => doc
                .get_dictionary_mut(page_id)
                .map_err(|e| WasmError::invalid(format!("watermark: {e}")))?,
        };
        let mut fonts = res_dict
            .get(b"Font")
            .ok()
            .and_then(|o| o.as_dict().ok())
            .cloned()
            .unwrap_or_default();
        fonts.set("F1", Object::Reference(font_id));
        res_dict.set("Font", Object::Dictionary(fonts));
        let mut gstates = res_dict
            .get(b"ExtGState")
            .ok()
            .and_then(|o| o.as_dict().ok())
            .cloned()
            .unwrap_or_default();
        gstates.set("GS0", Object::Reference(gs_id));
        res_dict.set("ExtGState", Object::Dictionary(gstates));
    }

    let data = save(&mut doc)?;
    Ok(vec![OutputFile {
        name: "watermarked.pdf".into(),
        data,
    }])
}

pub fn decrypt(
    inputs: &[InputFile],
    params: &HashMap<String, String>,
) -> Result<Vec<OutputFile>, WasmError> {
    let input = inputs
        .first()
        .ok_or_else(|| WasmError::invalid("decrypt needs one PDF"))?;
    let password = params
        .get("password")
        .map(|v| v.as_str())
        .unwrap_or_default();
    let encrypted = Document::load_mem(&input.data)
        .map_err(|e| WasmError::invalid(format!("cannot parse PDF: {e}")))?
        .is_encrypted();
    let mut doc = if encrypted {
        if password.trim().is_empty() {
            return Err(WasmError::invalid("加密 PDF 需要提供打开密码"));
        }
        Document::load_mem_with_options(&input.data, LoadOptions::with_password(password.trim()))
            .map_err(|e| WasmError::invalid(format!("无法打开 PDF（密码错误或文件损坏）: {e}")))?
    } else {
        load(&input.data)?
    };
    doc.trailer.remove(b"Encrypt");
    doc.trailer.remove(b"ID");
    if let Some(encrypt_ref) = doc
        .trailer
        .get(b"Encrypt")
        .ok()
        .and_then(|o| o.as_reference().ok())
    {
        doc.objects.remove(&encrypt_ref);
    }
    let data = save(&mut doc)?;
    Ok(vec![OutputFile {
        name: "unlocked.pdf".into(),
        data,
    }])
}

pub fn encrypt(
    inputs: &[InputFile],
    params: &HashMap<String, String>,
) -> Result<Vec<OutputFile>, WasmError> {
    let input = inputs
        .first()
        .ok_or_else(|| WasmError::invalid("encrypt needs one PDF"))?;
    let password = require_text(params, "password")?;
    let owner = params
        .get("owner_password")
        .map(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(password);
    let mut doc = load(&input.data)?;
    if doc.trailer.get(b"ID").is_err() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let id = now.to_le_bytes().to_vec();
        doc.trailer.set(
            b"ID",
            Object::Array(vec![
                Object::string_literal(id.clone()),
                Object::string_literal(id),
            ]),
        );
    }
    let version = EncryptionVersion::V2 {
        document: &doc,
        owner_password: owner.trim(),
        user_password: password.trim(),
        key_length: 128,
        permissions: Permissions::all(),
    };
    let state = EncryptionState::try_from(version)
        .map_err(|e| WasmError::invalid(format!("encryption setup failed: {e}")))?;
    doc.encrypt(&state)
        .map_err(|e| WasmError::invalid(format!("encryption failed: {e}")))?;
    let data = save(&mut doc)?;
    Ok(vec![OutputFile {
        name: "encrypted.pdf".into(),
        data,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_page_pdf() -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let content_id = doc.add_object(Stream::new(dictionary! {}, vec![]));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => Object::Reference(pages_id),
            "MediaBox" => Object::Array(vec![
                Object::Real(0.0), Object::Real(0.0),
                Object::Real(595.0), Object::Real(842.0),
            ]),
            "Contents" => Object::Reference(content_id),
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => Object::Array(vec![Object::Reference(page_id)]),
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages_id),
        });
        doc.trailer.set("Root", Object::Reference(catalog_id));
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    fn inputs(bytes: &[u8]) -> Vec<InputFile> {
        vec![InputFile {
            name: "doc.pdf".into(),
            data: bytes.to_vec(),
        }]
    }

    fn page_count(bytes: &[u8]) -> usize {
        Document::load_mem(bytes).unwrap().get_pages().len()
    }

    #[test]
    fn merge_two_copies_yields_two_pages() {
        let bytes = one_page_pdf();
        let out = merge(&[
            InputFile {
                name: "a.pdf".into(),
                data: bytes.clone(),
            },
            InputFile {
                name: "b.pdf".into(),
                data: bytes.clone(),
            },
        ])
        .unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(page_count(&out[0].data), 2);
    }

    #[test]
    fn extract_and_split_roundtrip() {
        let bytes = one_page_pdf();
        let mut params = HashMap::new();
        params.insert("pages".into(), "1".into());
        let out = extract_pages(&inputs(&bytes), &params).unwrap();
        assert_eq!(page_count(&out[0].data), 1);

        let split = split(&inputs(&bytes), &HashMap::new()).unwrap();
        assert_eq!(split.len(), 1);
    }

    #[test]
    fn rotate_writes_rotate_entry() {
        let bytes = one_page_pdf();
        let mut params = HashMap::new();
        params.insert("angle".into(), "90".into());
        let out = rotate(&inputs(&bytes), &params).unwrap();
        let doc = Document::load_mem(&out[0].data).unwrap();
        let (_n, pid) = doc.get_pages().into_iter().next().unwrap();
        let rotate = doc
            .get_dictionary(pid)
            .unwrap()
            .get(b"Rotate")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0);
        assert_eq!(rotate, 90);
    }
}
