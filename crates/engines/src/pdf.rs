//! PDF 引擎。
//!
//! 分工：
//! * 结构类操作（合并/拆分/抽取/排序/旋转/水印/解密）用 lopdf 直接改对象树，保留原始矢量文字；
//! * 体积压缩用 Ghostscript 的 `pdfwrite`，按 `-dPDFSETTINGS` 分档，文字仍是可选中矢量；
//! * 位图化（页面转图片、扫描版 PDF）用 Poppler 的 `pdftoppm`；
//! * 内嵌图片抽取用 `pdfimages`。
//!
//! 明确不做的：PDF → 可编辑 Word/Excel/PPT 的高保真重排。那需要版面分析 + 字体/表格还原，
//! 当前以「图片版文档」实现并标注限制，绝不假装是原生可编辑转换。

use crate::common;
use formatferry_core::error::{EngineError, EngineErrorKind};
use formatferry_core::model::*;
use formatferry_core::registry::{Engine, ExecContext, PlannedOp};
use formatferry_core::util::{self, RunOptions};
use lopdf::content::{Content, Operation};
use lopdf::{
    dictionary, Document, EncryptionState, EncryptionVersion, Object, ObjectId, Permissions, Stream,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct LopdfEngine;

impl LopdfEngine {
    pub fn new() -> Self {
        LopdfEngine
    }
}

impl Default for LopdfEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn op(
    id: &str,
    title_zh: &str,
    title_en: &str,
    input_min: usize,
    input_max: usize,
    output_ext: &str,
    params: Vec<ParamSpec>,
) -> OperationInfo {
    OperationInfo {
        id: id.into(),
        engine: "pdf".into(),
        category: Category::Pdf,
        title_zh: title_zh.into(),
        title_en: title_en.into(),
        input_min,
        input_max,
        input_exts: vec!["pdf".into()],
        output_ext: output_ext.into(),
        param_specs: params,
        quality_note_zh: None,
        quality_note_en: None,
    }
}

fn note(mut i: OperationInfo, zh: &str, en: &str) -> OperationInfo {
    i.quality_note_zh = Some(zh.into());
    i.quality_note_en = Some(en.into());
    i
}

impl Engine for LopdfEngine {
    fn id(&self) -> &'static str {
        "pdf"
    }

    fn probe(&self) -> EngineProbe {
        // lopdf 是纯 Rust 库，永远可用；Ghostscript / poppler 只影响部分操作。
        let mut tools = Vec::new();
        for (name, args) in [
            ("gs", vec!["--version"]),
            ("pdftoppm", vec!["-v"]),
            ("pdfimages", vec!["-v"]),
        ] {
            match util::find_tool(name) {
                Some(path) => {
                    let v = util::tool_version(&path, &args);
                    tools.push(ToolProbe {
                        name: name.into(),
                        path: Some(path.to_string_lossy().to_string()),
                        version: v,
                        ok: true,
                    });
                }
                None => tools.push(ToolProbe {
                    name: name.into(),
                    path: None,
                    version: None,
                    ok: false,
                }),
            }
        }
        let mut probe = EngineProbe::available(tools);
        probe.version = Some(format!("lopdf {}", env!("CARGO_PKG_VERSION")));
        probe
    }

    fn operations(&self) -> Vec<OperationInfo> {
        vec![
            note(
                op(
                    "pdf.merge",
                    "PDF 合并",
                    "Merge PDFs",
                    2,
                    50,
                    "pdf",
                    vec![],
                ),
                "按选择顺序拼接，保留原始页面内容与书签树以外的大部分对象。",
                "Pages are concatenated in the selected order; original page content is preserved.",
            ),
            note(
                op(
                    "pdf.split",
                    "PDF 拆分",
                    "Split PDF",
                    1,
                    1,
                    "pdf",
                    vec![
                        ParamSpec::choice("mode", "拆分方式", "Mode", "each", &["each", "every_n", "ranges"]),
                        ParamSpec::int("every_n", "每 N 页一份", "Pages per file", 5, 1, 500),
                        ParamSpec::text("ranges", "页码范围（如 1-3,4-6）", "Ranges (e.g. 1-3,4-6)", "", 200),
                    ],
                ),
                "每个输出都是独立的有效 PDF；页数较少时会产生多个文件。",
                "Each output is a standalone valid PDF; you may get multiple files.",
            ),
            note(
                op(
                    "pdf.extract_pages",
                    "PDF 页面提取",
                    "Extract pages",
                    1,
                    1,
                    "pdf",
                    vec![ParamSpec::text("pages", "页码（如 1-3,5）", "Pages (e.g. 1-3,5)", "1", 200)],
                ),
                "按指定顺序抽取页面，可重复选取同一页。",
                "Extracts pages in the given order; the same page can be selected twice.",
            ),
            note(
                op(
                    "pdf.reorder",
                    "PDF 页面排序",
                    "Reorder pages",
                    1,
                    1,
                    "pdf",
                    vec![ParamSpec::text("order", "新顺序（如 3,1,2）", "New order (e.g. 3,1,2)", "", 400)],
                ),
                "必须列出全部页面，否则会明确报错，避免静默丢页。",
                "All pages must be listed, otherwise the job fails explicitly to avoid silent data loss.",
            ),
            note(
                op(
                    "pdf.rotate",
                    "PDF 旋转",
                    "Rotate pages",
                    1,
                    1,
                    "pdf",
                    vec![
                        ParamSpec::choice("angle", "角度", "Angle", "90", &["90", "180", "270"]),
                        ParamSpec::text("pages", "作用页（空=全部）", "Pages (empty = all)", "", 200),
                    ],
                ),
                "旋转写入页面 /Rotate 属性，不重绘内容，文字仍可选中。",
                "Rotation is written to the page /Rotate entry; content is untouched and text stays selectable.",
            ),
            note(
                op(
                    "pdf.watermark",
                    "PDF 文字水印",
                    "Text watermark",
                    1,
                    1,
                    "pdf",
                    vec![
                        ParamSpec::text("text", "水印文字（仅拉丁字符）", "Watermark text (Latin only)", "CONFIDENTIAL", 80),
                        ParamSpec::int("size", "字号", "Font size", 48, 8, 200),
                        ParamSpec::int("opacity", "不透明度（%）", "Opacity (%)", 12, 1, 100),
                        ParamSpec::int("angle", "旋转角度", "Angle", 45, 0, 180),
                    ],
                ),
                "使用内置 Helvetica 字体，只支持拉丁字符与数字；中文水印需要嵌入字体，暂未实现。",
                "Uses the built-in Helvetica font (Latin characters only); CJK watermarking requires font embedding and is not implemented.",
            ),
            note(
                op(
                    "pdf.compress",
                    "PDF 压缩",
                    "Compress PDF",
                    1,
                    1,
                    "pdf",
                    vec![ParamSpec::choice(
                        "level",
                        "压缩档位",
                        "Preset",
                        "ebook",
                        &["screen", "ebook", "printer"],
                    )],
                ),
                "由 Ghostscript 重写并重新压缩图像流：文字仍为矢量可选中；已压缩的扫描件收益有限。",
                "Ghostscript rewrites and recompresses image streams; text stays vector. Scanned files may see little gain.",
            ),
            note(
                op(
                    "pdf.to_images",
                    "PDF 转图片",
                    "PDF to images",
                    1,
                    1,
                    "png",
                    vec![
                        ParamSpec::int("dpi", "分辨率（DPI）", "DPI", 150, 36, 600),
                        ParamSpec::choice("format", "图片格式", "Image format", "png", &["png", "jpg"]),
                    ],
                ),
                "逐页位图化，文字不可选中；DPI 越高越清晰、文件越大。",
                "Rasterizes each page; text is no longer selectable. Higher DPI means sharper but larger files.",
            ),
            note(
                op(
                    "pdf.to_text",
                    "PDF 提取文本",
                    "PDF to text",
                    1,
                    1,
                    "txt",
                    vec![],
                ),
                "仅提取真实文字层；扫描件没有文字层时会得到近乎空白的文本，请改用 OCR。",
                "Only extracts real text layers. Scanned documents without a text layer will produce nearly empty output — use OCR instead.",
            ),
            note(
                op(
                    "pdf.extract_images",
                    "PDF 提取内嵌图片",
                    "Extract embedded images",
                    1,
                    1,
                    "png",
                    vec![],
                ),
                "只导出 PDF 中真实嵌入的位图；矢量图形不会被导出。",
                "Exports only bitmaps actually embedded in the PDF; vector graphics are not exported.",
            ),
            note(
                op(
                    "pdf.decrypt",
                    "PDF 授权解密",
                    "Remove known password",
                    1,
                    1,
                    "pdf",
                    vec![ParamSpec::text("password", "打开密码", "Open password", "", 128)],
                ),
                "仅用于你拥有权限的文档：需要提供正确密码，解密后输出无密码副本。",
                "Only for documents you are authorised to open: requires the correct password and writes an unlocked copy.",
            ),
            note(
                op(
                    "pdf.encrypt",
                    "PDF 加密（设置密码）",
                    "Encrypt PDF",
                    1,
                    1,
                    "pdf",
                    vec![
                        ParamSpec::text("password", "打开密码", "Open password", "", 128),
                        ParamSpec::text("owner_password", "权限密码（可选）", "Owner password (optional)", "", 128),
                    ],
                ),
                "采用标准 RC4-128 口令加密（PDF 1.4 兼容主流阅读器）；AES-256 加密暂未提供。请妥善保管密码，丢失后无法找回。",
                "Uses standard RC4-128 password encryption (PDF 1.4, readable by mainstream viewers); AES-256 is not available yet. Keep the password safe — it cannot be recovered if lost.",
            ),
        ]
    }

    fn availability(&self, op_id: &str) -> Option<Availability> {
        let needs = match op_id {
            "pdf.compress" => "gs",
            "pdf.to_images" => "pdftoppm",
            "pdf.extract_images" => "pdfimages",
            _ => return None,
        };
        if util::find_tool(needs).is_some() {
            None
        } else {
            Some(Availability::ToolMissing {
                tool: needs.into(),
                reason_zh: format!("该操作依赖 {needs}，本机未检测到。"),
                reason_en: format!("This operation requires {needs}, which was not found."),
            })
        }
    }

    fn planned(&self) -> Vec<PlannedOp> {
        vec![]
    }

    fn run(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        match job.op.as_str() {
            "pdf.merge" => self.merge(ctx, job),
            "pdf.split" => self.split(ctx, job),
            "pdf.extract_pages" => self.extract(ctx, job),
            "pdf.reorder" => self.reorder(ctx, job),
            "pdf.rotate" => self.rotate(ctx, job),
            "pdf.watermark" => self.watermark(ctx, job),
            "pdf.compress" => self.compress(ctx, job),
            "pdf.to_images" => self.to_images(ctx, job),
            "pdf.to_text" => self.to_text(ctx, job),
            "pdf.extract_images" => self.extract_images(ctx, job),
            "pdf.decrypt" => self.decrypt(ctx, job),
            "pdf.encrypt" => self.encrypt(ctx, job),
            other => Err(EngineError::unsupported(format!(
                "pdf engine has no op {other}"
            ))),
        }
    }
}

fn load(path: &Path) -> Result<Document, EngineError> {
    Document::load(path).map_err(|e| {
        EngineError::invalid_input(format!("cannot parse PDF {}: {e}", path.display()))
    })
}

fn save(doc: &mut Document, path: &Path) -> Result<(), EngineError> {
    doc.renumber_objects();
    doc.save(path)
        .map_err(|e| EngineError::internal(format!("cannot write PDF {}: {e}", path.display())))?;
    Ok(())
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

/// 处理页面属性继承（MediaBox/Resources/Rotate 常放在 Pages 节点上）。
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

/// 用指定页面组装一个新的 PDF 文档（保持给定顺序）。
pub fn build_subset(src: &Document, pages: &[ObjectId]) -> Result<Document, EngineError> {
    let mut dst = Document::with_version("1.5");
    let mut counter: u32 = 1;
    let pages_id = (counter, 0u16);
    counter += 1;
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

    let pages_obj = dictionary! {
        "Type" => "Pages",
        "Kids" => Object::Array(kids),
        "Count" => pages.len() as i64,
    };
    dst.objects.insert(pages_id, Object::Dictionary(pages_obj));
    let catalog_id = dst.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    dst.trailer.set("Root", Object::Reference(catalog_id));
    dst.max_id = counter.max(catalog_id.0);
    Ok(dst)
}

impl LopdfEngine {
    fn merge(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let mut pages_by_doc: Vec<(Document, Vec<ObjectId>)> = Vec::new();
        let total = job.inputs.len();
        for (idx, input) in job.inputs.iter().enumerate() {
            ctx.check_cancel()?;
            ctx.report(
                ((idx as f32 / total as f32) * 20.0) as u8,
                format!("reading {} of {total}", idx + 1),
            );
            let doc = load(input)?;
            let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
            if pages.is_empty() {
                return Err(EngineError::invalid_input(format!(
                    "{} has no pages",
                    input.display()
                )));
            }
            pages_by_doc.push((doc, pages));
        }

        let mut dst = Document::with_version("1.5");
        let mut counter: u32 = 1;
        let pages_id = (counter, 0u16);
        counter += 1;
        let mut map: HashMap<(usize, ObjectId), ObjectId> = HashMap::new();
        let mut kids: Vec<Object> = Vec::new();
        let mut total_pages = 0usize;

        for (doc_idx, (src, pages)) in pages_by_doc.iter().enumerate() {
            for page_id in pages {
                ctx.check_cancel()?;
                let new_id =
                    clone_ref_keyed(src, *page_id, &mut dst, &mut map, doc_idx, &mut counter);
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
                let pct = 20 + (((total_pages as f32) / 100.0) * 60.0) as u8;
                ctx.report(pct.min(85), format!("merged {total_pages} page(s)"));
            }
        }

        dst.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => Object::Array(kids),
                "Count" => total_pages as i64,
            }),
        );
        let catalog_id = dst.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages_id),
        });
        dst.trailer.set("Root", Object::Reference(catalog_id));
        dst.max_id = counter.max(catalog_id.0);

        let output = common::out_path(ctx, job, "merged", "pdf")?;
        save(&mut dst, &output)?;
        Ok(vec![output])
    }

    fn split(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let doc = load(&job.inputs[0])?;
        let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
        let mode = job.param_str("mode").unwrap_or_else(|| "each".into());
        let mut groups: Vec<Vec<ObjectId>> = Vec::new();
        match mode.as_str() {
            "each" => {
                for pid in &page_ids {
                    groups.push(vec![*pid]);
                }
            }
            "every_n" => {
                let n = common::clamp_i64(job, "every_n", 5, 1, 500) as usize;
                for chunk in page_ids.chunks(n) {
                    groups.push(chunk.to_vec());
                }
            }
            "ranges" => {
                let spec = common::require_param_str(job, "ranges")?;
                for part in spec.split(';') {
                    let pages = common::parse_page_spec(part, page_ids.len())?;
                    groups.push(pages.into_iter().map(|i| page_ids[i]).collect());
                }
            }
            other => {
                return Err(EngineError::unsupported(format!(
                    "unknown split mode: {other}"
                )))
            }
        }
        if groups.len() > 200 {
            return Err(EngineError::invalid_input(
                "split would create more than 200 files; use ranges mode",
            ));
        }

        let mut outputs = Vec::new();
        let total = groups.len();
        for (idx, group) in groups.iter().enumerate() {
            ctx.check_cancel()?;
            let mut sub = build_subset(&doc, group)?;
            let out = common::out_path_indexed(ctx, job, "part", idx + 1, "pdf")?;
            save(&mut sub, &out)?;
            outputs.push(out);
            ctx.report(
                (((idx + 1) as f32 / total as f32) * 100.0) as u8,
                format!("wrote part {} of {total}", idx + 1),
            );
        }
        Ok(outputs)
    }

    fn extract(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let doc = load(&job.inputs[0])?;
        let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
        let spec = common::require_param_str(job, "pages")?;
        let selected = common::parse_page_spec(&spec, page_ids.len())?;
        let ordered: Vec<ObjectId> = selected.iter().map(|i| page_ids[*i]).collect();
        let mut sub = build_subset(&doc, &ordered)?;
        let out = common::out_path(ctx, job, "extracted", "pdf")?;
        save(&mut sub, &out)?;
        ctx.report(100, format!("extracted {} page(s)", ordered.len()));
        Ok(vec![out])
    }

    fn reorder(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let doc = load(&job.inputs[0])?;
        let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
        let spec = common::require_param_str(job, "order")?;
        let order = common::parse_page_spec(&spec, page_ids.len())?;
        let mut seen = vec![false; page_ids.len()];
        for idx in &order {
            seen[*idx] = true;
        }
        if seen.iter().any(|s| !s) {
            return Err(EngineError::invalid_input(
                "reorder must list every page exactly once",
            ));
        }
        if order.len() != page_ids.len() {
            return Err(EngineError::invalid_input(
                "reorder must list every page exactly once",
            ));
        }
        let ordered: Vec<ObjectId> = order.iter().map(|i| page_ids[*i]).collect();
        let mut sub = build_subset(&doc, &ordered)?;
        let out = common::out_path(ctx, job, "reordered", "pdf")?;
        save(&mut sub, &out)?;
        Ok(vec![out])
    }

    fn rotate(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let mut doc = load(&job.inputs[0])?;
        let angle = common::clamp_i64(job, "angle", 90, 0, 270);
        let page_map = doc.get_pages();
        let target_pages: Vec<u32> = match job.param_str("pages") {
            Some(spec) if !spec.trim().is_empty() => {
                let idx = common::parse_page_spec(&spec, page_map.len())?;
                idx.into_iter().map(|i| (i + 1) as u32).collect()
            }
            _ => page_map.keys().copied().collect(),
        };
        let total = target_pages.len();
        for (done, number) in target_pages.iter().enumerate() {
            ctx.check_cancel()?;
            let Some(page_id) = page_map.get(number).copied() else {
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
            ctx.report(
                (((done + 1) as f32 / total as f32) * 100.0) as u8,
                format!("rotated {} of {total} page(s)", done + 1),
            );
        }
        let out = common::out_path(ctx, job, "rotated", "pdf")?;
        save(&mut doc, &out)?;
        Ok(vec![out])
    }

    fn watermark(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let mut doc = load(&job.inputs[0])?;
        let text = common::require_param_str(job, "text")?;
        if !text.is_ascii() {
            return Err(EngineError::unsupported(
                "watermark text must be ASCII (built-in Helvetica has no CJK glyphs)",
            ));
        }
        let size = common::clamp_i64(job, "size", 48, 8, 200) as f64;
        let opacity = common::clamp_i64(job, "opacity", 12, 1, 100) as f64 / 100.0;
        let angle_deg = common::clamp_i64(job, "angle", 45, 0, 180) as f64;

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
        let total = pages.len().max(1);
        for (done, (_number, page_id)) in pages.iter().enumerate() {
            ctx.check_cancel()?;
            let media = doc
                .get_dictionary(*page_id)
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

            // 旋转矩阵：围绕页面中心旋转，并把文字起点从中心往左回退半个文本宽度。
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
                .map_err(|e| EngineError::internal(e.to_string()))?;
            doc.add_page_contents(*page_id, stream)
                .map_err(|e| EngineError::internal(e.to_string()))?;

            // 把字体与透明度资源挂到页面 Resources 上。
            let resources_ref = doc
                .get_dictionary(*page_id)
                .ok()
                .and_then(|d| d.get(b"Resources").ok().and_then(|o| o.as_reference().ok()));
            let res_dict: &mut lopdf::Dictionary = match resources_ref {
                Some(rid) => doc
                    .get_dictionary_mut(rid)
                    .map_err(|e| EngineError::internal(e.to_string()))?,
                None => doc
                    .get_dictionary_mut(*page_id)
                    .map_err(|e| EngineError::internal(e.to_string()))?,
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

            ctx.report(
                (((done + 1) as f32 / total as f32) * 100.0) as u8,
                format!("watermarked {} of {total} page(s)", done + 1),
            );
        }

        let out = common::out_path(ctx, job, "watermarked", "pdf")?;
        save(&mut doc, &out)?;
        Ok(vec![out])
    }

    fn compress(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let gs = util::require_tool("gs")?;
        let level = job.param_str("level").unwrap_or_else(|| "ebook".into());
        let preset = match level.as_str() {
            "screen" => "/screen",
            "printer" => "/printer",
            _ => "/ebook",
        };
        let output = common::out_path(ctx, job, "compressed", "pdf")?;
        let args = vec![
            "-sDEVICE=pdfwrite".to_string(),
            "-dCompatibilityLevel=1.6".into(),
            format!("-dPDFSETTINGS={preset}"),
            "-dNOPAUSE".into(),
            "-dQUIET".into(),
            "-dBATCH".into(),
            "-dSAFER".into(),
            format!("-sOutputFile={}", output.to_string_lossy()),
            job.inputs[0].to_string_lossy().to_string(),
        ];
        ctx.report(10, "rewriting with Ghostscript");
        let out = util::run_command(
            &gs,
            &args,
            RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir),
        )?;
        if !out.success() {
            return Err(common::tool_failure(&out));
        }
        let before = util::file_size(&job.inputs[0]);
        let after = util::file_size(&output);
        ctx.report(
            100,
            format!(
                "{} -> {}",
                util::human_bytes(before),
                util::human_bytes(after)
            ),
        );
        if after >= before {
            ctx.note("compressed output is not smaller than the source; keeping it so the user can compare");
        }
        Ok(vec![output])
    }

    fn to_images(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let pdftoppm = util::require_tool("pdftoppm")?;
        let dpi = common::clamp_i64(job, "dpi", 150, 36, 600);
        let format = job.param_str("format").unwrap_or_else(|| "png".into());
        let prefix = ctx.work_dir.join("page");
        let flag = if format == "jpg" { "-jpeg" } else { "-png" };
        let args = vec![
            flag.to_string(),
            "-r".into(),
            dpi.to_string(),
            job.inputs[0].to_string_lossy().to_string(),
            prefix.to_string_lossy().to_string(),
        ];
        ctx.report(5, "rasterizing pages");
        let out = util::run_command(
            &pdftoppm,
            &args,
            RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir),
        )?;
        if !out.success() {
            return Err(common::tool_failure(&out));
        }
        let mut produced: Vec<PathBuf> = std::fs::read_dir(&ctx.work_dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.file_stem()
                    .map(|s| s.to_string_lossy().starts_with("page-"))
                    .unwrap_or(false)
            })
            .collect();
        produced.sort();
        if produced.is_empty() {
            return Err(EngineError::new(
                EngineErrorKind::InvalidOutput,
                "pdftoppm produced no pages",
            ));
        }
        let mut outputs = Vec::new();
        for (idx, temp) in produced.iter().enumerate() {
            let out = common::out_path_indexed(ctx, job, "page", idx + 1, &format)?;
            std::fs::rename(temp, &out)?;
            outputs.push(out);
        }
        ctx.report(100, format!("rendered {} page(s)", outputs.len()));
        Ok(outputs)
    }

    fn to_text(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        // 优先用 poppler 的 pdftotext：它能正确解析子集字体和 CID 编码，
        // 而 lopdf 的 extract_text 在 LibreOffice 生成的 PDF 上常常取不到文字。
        if let Ok(pdftotext) = util::require_tool("pdftotext") {
            let tmp = ctx.work_dir.join("text.txt");
            let args = vec![
                "-layout".to_string(),
                job.inputs[0].to_string_lossy().to_string(),
                tmp.to_string_lossy().to_string(),
            ];
            let run = util::run_command(
                &pdftotext,
                &args,
                RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir),
            )?;
            if run.success() {
                let text = std::fs::read_to_string(&tmp).unwrap_or_default();
                if !text.trim().is_empty() {
                    ctx.report(99, "extracted text layer (pdftotext)".to_string());
                    let out_path = common::out_path(ctx, job, "text", "txt")?;
                    std::fs::write(&out_path, text)?;
                    return Ok(vec![out_path]);
                }
            }
        }

        let doc = load(&job.inputs[0])?;
        let numbers: Vec<u32> = doc.get_pages().keys().copied().collect();
        let mut text = String::new();
        let total = numbers.len().max(1);
        for (idx, n) in numbers.iter().enumerate() {
            ctx.check_cancel()?;
            if let Ok(chunk) = doc.extract_text(&[*n]) {
                text.push_str(&chunk);
                text.push_str("\n\n");
            }
            ctx.report(
                (((idx + 1) as f32 / total as f32) * 100.0).min(99.0) as u8,
                format!("extracted {}/{total} page(s)", idx + 1),
            );
        }
        if text.trim().is_empty() {
            return Err(EngineError::new(
                EngineErrorKind::Unsupported,
                "no text layer found; use OCR for scanned documents",
            ));
        }
        let out = common::out_path(ctx, job, "text", "txt")?;
        std::fs::write(&out, text)?;
        Ok(vec![out])
    }

    fn extract_images(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let pdfimages = util::require_tool("pdfimages")?;
        let prefix = ctx.work_dir.join("img");
        let args = vec![
            "-all".to_string(),
            job.inputs[0].to_string_lossy().to_string(),
            prefix.to_string_lossy().to_string(),
        ];
        let out = util::run_command(
            &pdfimages,
            &args,
            RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir),
        )?;
        if !out.success() {
            return Err(common::tool_failure(&out));
        }
        let mut produced: Vec<PathBuf> = std::fs::read_dir(&ctx.work_dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.file_stem()
                    .map(|s| s.to_string_lossy().starts_with("img-"))
                    .unwrap_or(false)
            })
            .collect();
        produced.sort();
        if produced.is_empty() {
            return Err(EngineError::new(
                EngineErrorKind::InvalidOutput,
                "this PDF contains no embedded bitmaps",
            ));
        }
        let mut outputs = Vec::new();
        for (idx, temp) in produced.iter().enumerate() {
            let ext = temp
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_else(|| "png".into());
            let out = common::out_path_indexed(ctx, job, "image", idx + 1, &ext)?;
            std::fs::rename(temp, &out)?;
            outputs.push(out);
        }
        Ok(outputs)
    }

    fn decrypt(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let password = job.param_str("password").unwrap_or_default();
        let encrypted = load(&job.inputs[0])?.is_encrypted();
        let mut doc = if encrypted {
            if password.trim().is_empty() {
                return Err(EngineError::invalid_input("加密 PDF 需要提供打开密码"));
            }
            // 必须在加载阶段就把密码交给 lopdf：否则加密 PDF 的对象不会被解析进对象表，
            // 事后再解密只能得到空壳文件。加载成功即代表密码正确、内容已解密。
            Document::load_with_password(&job.inputs[0], password.trim()).map_err(|e| {
                EngineError::invalid_input(format!("无法打开 PDF（密码错误或文件损坏）: {e}"))
            })?
        } else {
            ctx.note("document is not encrypted; writing a normalised copy");
            load(&job.inputs[0])?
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
        let out = common::out_path(ctx, job, "unlocked", "pdf")?;
        save(&mut doc, &out)?;
        Ok(vec![out])
    }

    fn encrypt(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let password = common::require_param_str(job, "password")?;
        let owner = job
            .param_str("owner_password")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| password.clone());
        let mut doc = load(&job.inputs[0])?;
        // 加密密钥派生依赖 trailer 的 /ID；部分由其它工具生成的 PDF 没有该条目，
        // 这里补一个 16 字节文件标识，否则 lopdf 会报 MissingFileID。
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
            .map_err(|e| EngineError::internal(format!("encryption setup failed: {e}")))?;
        doc.encrypt(&state)
            .map_err(|e| EngineError::internal(format!("encryption failed: {e}")))?;
        let out = common::out_path(ctx, job, "encrypted", "pdf")?;
        save(&mut doc, &out)?;
        ctx.report(100, "PDF written with password");
        Ok(vec![out])
    }
}

/// 带文档维度的引用映射（合并多个源文档时使用）。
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

/// 把若干 JPEG 图片写成多页 PDF（供图片引擎调用）。
/// `images` 为 (jpeg 路径, 宽, 高)，图片将由调用方保证已是 RGB JPEG。
pub fn images_to_pdf(images: &[(PathBuf, u32, u32)], out: &Path) -> Result<(), EngineError> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut kids: Vec<Object> = Vec::new();

    for (path, w, h) in images {
        let data = std::fs::read(path)?;
        let img_id = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => *w as i64,
                "Height" => *h as i64,
                "ColorSpace" => "DeviceRGB",
                "BitsPerComponent" => 8,
                "Filter" => "DCTDecode",
            },
            data,
        ));

        // A4 页面，图片等比缩放居中。
        let page_w = 595.0f32;
        let page_h = 842.0f32;
        let margin = 24.0f32;
        let scale = ((page_w - 2.0 * margin) / *w as f32).min((page_h - 2.0 * margin) / *h as f32);
        let draw_w = *w as f32 * scale;
        let draw_h = *h as f32 * scale;
        let x = (page_w - draw_w) / 2.0;
        let y = (page_h - draw_h) / 2.0;

        let content = Content {
            operations: vec![
                Operation::new("q", vec![]),
                Operation::new(
                    "cm",
                    vec![
                        Object::Real(draw_w),
                        Object::Real(0.0),
                        Object::Real(0.0),
                        Object::Real(draw_h),
                        Object::Real(x),
                        Object::Real(y),
                    ],
                ),
                Operation::new("Do", vec![Object::Name(b"Im0".to_vec())]),
                Operation::new("Q", vec![]),
            ],
        }
        .encode()
        .map_err(|e| EngineError::internal(e.to_string()))?;
        let content_id = doc.add_object(Stream::new(dictionary! {}, content));

        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => Object::Reference(pages_id),
            "MediaBox" => Object::Array(vec![
                Object::Real(0.0),
                Object::Real(0.0),
                Object::Real(page_w),
                Object::Real(page_h),
            ]),
            "Contents" => Object::Reference(content_id),
            "Resources" => dictionary! {
                "XObject" => dictionary! { "Im0" => Object::Reference(img_id) },
            },
        });
        kids.push(Object::Reference(page_id));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(kids),
            "Count" => images.len() as i64,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    doc.trailer.set("Root", Object::Reference(catalog_id));
    doc.save(out)
        .map_err(|e| EngineError::internal(format!("cannot write PDF: {e}")))?;
    Ok(())
}
