//! OCR 引擎：Tesseract。
//!
//! 三条真实路径：
//! * 图片 → 文本；
//! * PDF → 文本（先用 pdftoppm 渲染页面，再逐页识别）；
//! * PDF → 可搜索 PDF（Tesseract 生成带文字层的 PDF，再用 lopdf 合并成一份）。

use crate::common;
use crate::pdf;
use formatferry_core::error::{EngineError, EngineErrorKind};
use formatferry_core::model::*;
use formatferry_core::registry::{Engine, ExecContext, PlannedOp};
use formatferry_core::util::{self, RunOptions};
use lopdf::dictionary;
use std::path::{Path, PathBuf};

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "tif", "tiff", "bmp", "webp"];

pub struct TesseractEngine;

impl TesseractEngine {
    pub fn new() -> Self {
        TesseractEngine
    }

    fn langs(&self) -> Vec<String> {
        let Some(bin) = util::find_tool("tesseract") else {
            return Vec::new();
        };
        let out = util::run_command(
            &bin,
            &["--list-langs".to_string()],
            RunOptions::new(
                std::time::Duration::from_secs(15),
                &std::sync::atomic::AtomicBool::new(false),
            ),
        );
        match out {
            Ok(o) => o
                .stdout
                .lines()
                .skip(1)
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    fn run_tesseract(
        &self,
        ctx: &ExecContext,
        input: &Path,
        out_base: &Path,
        lang: &str,
        format: &str,
        psm: i64,
    ) -> Result<PathBuf, EngineError> {
        let bin = util::require_tool("tesseract")?;
        let mut args = vec![
            input.to_string_lossy().to_string(),
            out_base.to_string_lossy().to_string(),
            "-l".into(),
            lang.into(),
            "--psm".into(),
            psm.to_string(),
        ];
        if format != "txt" {
            args.push(format.into());
        }
        let out = util::run_command(
            &bin,
            &args,
            RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir),
        )?;
        if !out.success() {
            return Err(common::tool_failure(&out));
        }
        let produced = out_base.with_extension(format);
        if !produced.is_file() {
            return Err(EngineError::new(
                EngineErrorKind::InvalidOutput,
                format!("tesseract produced no .{format} output"),
            ));
        }
        Ok(produced)
    }

    fn rasterize(
        &self,
        ctx: &ExecContext,
        input: &Path,
        dpi: i64,
    ) -> Result<Vec<PathBuf>, EngineError> {
        let pdftoppm = util::require_tool("pdftoppm")?;
        let prefix = ctx.work_dir.join("ocr-page");
        let args = vec![
            "-png".to_string(),
            "-r".into(),
            dpi.to_string(),
            input.to_string_lossy().to_string(),
            prefix.to_string_lossy().to_string(),
        ];
        let out = util::run_command(
            &pdftoppm,
            &args,
            RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir),
        )?;
        if !out.success() {
            return Err(common::tool_failure(&out));
        }
        let mut pages: Vec<PathBuf> = std::fs::read_dir(&ctx.work_dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .map(|n| n.to_string_lossy().starts_with("ocr-page-"))
                    .unwrap_or(false)
            })
            .collect();
        pages.sort();
        if pages.is_empty() {
            return Err(EngineError::new(
                EngineErrorKind::InvalidOutput,
                "no pages rendered from PDF",
            ));
        }
        Ok(pages)
    }
}

impl Default for TesseractEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn op(
    id: &str,
    category: Category,
    title_zh: &str,
    title_en: &str,
    input_exts: &[&str],
    input_min: usize,
    input_max: usize,
    output_ext: &str,
    params: Vec<ParamSpec>,
) -> OperationInfo {
    OperationInfo {
        id: id.into(),
        engine: "tesseract".into(),
        category,
        title_zh: title_zh.into(),
        title_en: title_en.into(),
        input_min,
        input_max,
        input_exts: input_exts.iter().map(|s| s.to_string()).collect(),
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

impl Engine for TesseractEngine {
    fn id(&self) -> &'static str {
        "tesseract"
    }

    fn probe(&self) -> EngineProbe {
        let Some(bin) = util::find_tool("tesseract") else {
            return EngineProbe::missing(
                "tesseract",
                "未检测到 Tesseract OCR。安装后需额外下载语言包（如 chi_sim、eng）。",
                "Tesseract OCR was not found. Install it plus language data (e.g. chi_sim, eng).",
            );
        };
        let version = util::tool_version(&bin, &["--version"]);
        let langs = self.langs();
        let mut tools = vec![ToolProbe {
            name: "tesseract".into(),
            path: Some(bin.to_string_lossy().to_string()),
            version: version.clone(),
            ok: true,
        }];
        if !langs.is_empty() {
            tools.push(ToolProbe {
                name: "languages".into(),
                path: None,
                version: Some(langs.join(",")),
                ok: true,
            });
        }
        let mut probe = EngineProbe::available(tools);
        probe.version = version;
        probe
    }

    fn operations(&self) -> Vec<OperationInfo> {
        vec![
            note(
                op(
                    "ocr.image",
                    Category::Ocr,
                    "图片文字识别",
                    "OCR image",
                    IMAGE_EXTS,
                    1,
                    50,
                    "txt",
                    vec![
                        ParamSpec::text("lang", "语言（如 chi_sim+eng）", "Language (e.g. chi_sim+eng)", "eng", 64),
                        ParamSpec::choice("psm", "版面模式", "Page segmentation", "3", &["3", "6", "11"]),
                    ],
                ),
                "识别质量取决于清晰度、倾斜与语言包；每个输入生成一个同名 .txt。",
                "Accuracy depends on sharpness, skew and installed language data; one .txt per input.",
            ),
            note(
                op(
                    "ocr.pdf",
                    Category::Ocr,
                    "PDF 文字识别（扫描件）",
                    "OCR PDF",
                    &["pdf"],
                    1,
                    1,
                    "txt",
                    vec![
                        ParamSpec::text("lang", "语言", "Language", "eng", 64),
                        ParamSpec::int("dpi", "渲染分辨率", "Render DPI", 200, 72, 500),
                    ],
                ),
                "先按 DPI 位图化再逐页识别，结果按页拼接；不做版面还原，表格会丢失列结构。",
                "Pages are rasterized and recognized one by one, then concatenated; table columns are not reconstructed.",
            ),
            note(
                op(
                    "ocr.searchable_pdf",
                    Category::Ocr,
                    "扫描件转可搜索 PDF",
                    "PDF to searchable PDF",
                    &["pdf"],
                    1,
                    1,
                    "pdf",
                    vec![
                        ParamSpec::text("lang", "语言", "Language", "eng", 64),
                        ParamSpec::int("dpi", "渲染分辨率", "Render DPI", 200, 72, 500),
                    ],
                ),
                "输出保留页面图像，并在其上叠加不可见的文字层，可复制与检索；不会修改原页面内容。",
                "Keeps the page images and adds an invisible text layer so text can be selected and searched.",
            ),
        ]
    }

    fn availability(&self, op_id: &str) -> Option<Availability> {
        if util::find_tool("tesseract").is_none() {
            return Some(Availability::ToolMissing {
                tool: "tesseract".into(),
                reason_zh: "需要安装 Tesseract 与语言包".into(),
                reason_en: "Tesseract and language data are required".into(),
            });
        }
        if matches!(op_id, "ocr.pdf" | "ocr.searchable_pdf")
            && util::find_tool("pdftoppm").is_none()
        {
            return Some(Availability::ToolMissing {
                tool: "pdftoppm".into(),
                reason_zh: "PDF 识别需要 Poppler 的 pdftoppm 渲染页面".into(),
                reason_en: "PDF OCR needs poppler's pdftoppm to render pages".into(),
            });
        }
        None
    }

    fn planned(&self) -> Vec<PlannedOp> {
        vec![PlannedOp {
            info: op(
                "ocr.handwriting",
                Category::Ocr,
                "手写体识别",
                "Handwriting recognition",
                IMAGE_EXTS,
                1,
                10,
                "txt",
                vec![],
            ),
            note_zh: "Tesseract 对手写体几乎不可用；需要专门的识别模型，暂不提供以免误导。".into(),
            note_en: "Tesseract performs poorly on handwriting; a dedicated model is required."
                .into(),
        }]
    }

    fn run(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        match job.op.as_str() {
            "ocr.image" => self.image(ctx, job),
            "ocr.pdf" => self.pdf_text(ctx, job),
            "ocr.searchable_pdf" => self.searchable_pdf(ctx, job),
            other => Err(EngineError::unsupported(format!(
                "ocr engine has no op {other}"
            ))),
        }
    }
}

impl TesseractEngine {
    fn image(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let lang = job.param_str("lang").unwrap_or_else(|| "eng".into());
        let psm = job
            .param_str("psm")
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(3);
        let total = job.inputs.len();
        let mut outputs = Vec::new();
        let mut failures = Vec::new();
        for (idx, input) in job.inputs.iter().enumerate() {
            ctx.check_cancel()?;
            let stem = input
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("page{idx}"));
            let base = ctx.work_dir.join(format!("ocr-{idx:03}-{stem}"));
            match self.run_tesseract(ctx, input, &base, &lang, "txt", psm) {
                Ok(temp) => {
                    let out = common::out_path_indexed(ctx, job, "ocr", idx + 1, "txt")?;
                    std::fs::rename(&temp, &out)?;
                    outputs.push(out);
                }
                Err(e) => failures.push(format!("{}: {}", input.display(), e.message)),
            }
            ctx.report(
                (((idx + 1) as f32 / total as f32) * 100.0) as u8,
                format!("recognised {}/{}", idx + 1, total),
            );
        }
        if outputs.is_empty() {
            return Err(EngineError::new(
                EngineErrorKind::ToolFailed,
                format!("all OCR jobs failed: {}", failures.join("; ")),
            ));
        }
        if !failures.is_empty() {
            ctx.note(format!("partial failure: {}", failures.join("; ")));
        }
        Ok(outputs)
    }

    fn pdf_text(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let lang = job.param_str("lang").unwrap_or_else(|| "eng".into());
        let dpi = common::clamp_i64(job, "dpi", 200, 72, 500);
        let pages = self.rasterize(ctx, &job.inputs[0], dpi)?;
        let total = pages.len();
        let mut text = String::new();
        for (idx, page) in pages.iter().enumerate() {
            ctx.check_cancel()?;
            let base = ctx.work_dir.join(format!("ocrpdf-{idx:03}"));
            let produced = self.run_tesseract(ctx, page, &base, &lang, "txt", 3)?;
            let content = std::fs::read_to_string(&produced).unwrap_or_default();
            text.push_str(&format!(
                "--- page {} ---\n{}\n\n",
                idx + 1,
                content.trim_end()
            ));
            ctx.report(
                (((idx + 1) as f32 / total as f32) * 100.0) as u8,
                format!("OCRed page {}/{}", idx + 1, total),
            );
        }
        if text.trim().is_empty() {
            return Err(EngineError::new(
                EngineErrorKind::Unsupported,
                "nothing was recognised on these pages",
            ));
        }
        let out = common::out_path(ctx, job, "ocr", "txt")?;
        std::fs::write(&out, text)?;
        Ok(vec![out])
    }

    fn searchable_pdf(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let lang = job.param_str("lang").unwrap_or_else(|| "eng".into());
        let dpi = common::clamp_i64(job, "dpi", 200, 72, 500);
        let pages = self.rasterize(ctx, &job.inputs[0], dpi)?;
        let total = pages.len();
        let mut page_pdfs: Vec<PathBuf> = Vec::new();
        for (idx, page) in pages.iter().enumerate() {
            ctx.check_cancel()?;
            let base = ctx.work_dir.join(format!("ocrspdf-{idx:03}"));
            let produced = self.run_tesseract(ctx, page, &base, &lang, "pdf", 3)?;
            page_pdfs.push(produced);
            ctx.report(
                (((idx + 1) as f32 / total as f32) * 80.0) as u8,
                format!("OCRed page {}/{}", idx + 1, total),
            );
        }
        // 合并单页 PDF：复用 PDF 引擎的页面复制逻辑。
        let mut merged = lopdf::Document::with_version("1.5");
        let mut all_pages: Vec<lopdf::ObjectId> = Vec::new();
        let mut sources: Vec<lopdf::Document> = Vec::new();
        for path in &page_pdfs {
            let doc = lopdf::Document::load(path)
                .map_err(|e| EngineError::internal(format!("cannot read OCR page PDF: {e}")))?;
            all_pages.extend(doc.get_pages().into_values());
            sources.push(doc);
        }
        // 逐页合并：每个源文档单独构建子集后拼接对象树。
        let mut counter: u32 = 1;
        let pages_id = (counter, 0u16);
        counter += 1;
        let mut kids: Vec<lopdf::Object> = Vec::new();
        for (doc_idx, doc) in sources.iter().enumerate() {
            for (number, page_id) in doc.get_pages() {
                let subset = pdf::build_subset(doc, &[page_id])?;
                // 直接把子集页面字典按引用复制进 merged。
                let subset_pages: Vec<lopdf::ObjectId> = subset.get_pages().into_values().collect();
                let Some(src_page) = subset_pages.first().copied() else {
                    continue;
                };
                copy_page_into(
                    &subset,
                    src_page,
                    &mut merged,
                    pages_id,
                    &mut counter,
                    &mut kids,
                )?;
                let _ = (doc_idx, number);
            }
        }
        merged.objects.insert(
            pages_id,
            lopdf::Object::Dictionary(lopdf::dictionary! {
                "Type" => "Pages",
                "Kids" => lopdf::Object::Array(kids),
                "Count" => all_pages.len() as i64,
            }),
        );
        let catalog_id = merged.add_object(lopdf::dictionary! {
            "Type" => "Catalog",
            "Pages" => lopdf::Object::Reference(pages_id),
        });
        merged
            .trailer
            .set("Root", lopdf::Object::Reference(catalog_id));
        let out = common::out_path(ctx, job, "searchable", "pdf")?;
        merged
            .save(&out)
            .map_err(|e| EngineError::internal(format!("cannot write merged PDF: {e}")))?;
        ctx.report(100, format!("wrote {} page(s)", all_pages.len()));
        Ok(vec![out])
    }
}

fn copy_page_into(
    src: &lopdf::Document,
    page_id: lopdf::ObjectId,
    dst: &mut lopdf::Document,
    pages_id: lopdf::ObjectId,
    counter: &mut u32,
    kids: &mut Vec<lopdf::Object>,
) -> Result<(), EngineError> {
    use std::collections::HashMap;
    let mut map: HashMap<lopdf::ObjectId, lopdf::ObjectId> = HashMap::new();
    let new_id = copy_ref(src, page_id, dst, &mut map, counter);
    if let Ok(dict) = dst.get_dictionary_mut(new_id) {
        dict.set("Parent", lopdf::Object::Reference(pages_id));
    }
    kids.push(lopdf::Object::Reference(new_id));
    Ok(())
}

fn copy_ref(
    src: &lopdf::Document,
    id: lopdf::ObjectId,
    dst: &mut lopdf::Document,
    map: &mut std::collections::HashMap<lopdf::ObjectId, lopdf::ObjectId>,
    counter: &mut u32,
) -> lopdf::ObjectId {
    if let Some(existing) = map.get(&id) {
        return *existing;
    }
    let new_id = (*counter, 0u16);
    *counter += 1;
    map.insert(id, new_id);
    if let Ok(obj) = src.get_object(id) {
        let cloned = copy_value(src, obj, dst, map, counter);
        dst.objects.insert(new_id, cloned);
    }
    new_id
}

fn copy_value(
    src: &lopdf::Document,
    obj: &lopdf::Object,
    dst: &mut lopdf::Document,
    map: &mut std::collections::HashMap<lopdf::ObjectId, lopdf::ObjectId>,
    counter: &mut u32,
) -> lopdf::Object {
    use lopdf::Object as O;
    match obj {
        O::Reference(id) => O::Reference(copy_ref(src, *id, dst, map, counter)),
        O::Array(items) => O::Array(
            items
                .iter()
                .map(|o| copy_value(src, o, dst, map, counter))
                .collect(),
        ),
        O::Dictionary(d) => {
            let mut out = lopdf::Dictionary::new();
            for (k, v) in d.iter() {
                out.set(k.clone(), copy_value(src, v, dst, map, counter));
            }
            O::Dictionary(out)
        }
        O::Stream(s) => {
            let mut dict = lopdf::Dictionary::new();
            for (k, v) in s.dict.iter() {
                dict.set(k.clone(), copy_value(src, v, dst, map, counter));
            }
            O::Stream(lopdf::Stream {
                dict,
                content: s.content.clone(),
                allows_compression: s.allows_compression,
                start_position: None,
            })
        }
        other => other.clone(),
    }
}
