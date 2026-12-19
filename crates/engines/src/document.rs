//! 文档引擎：LibreOffice（Office ↔ PDF）+ Pandoc（Markdown/HTML/ePub 等轻量格式）。
//!
//! “PDF → Word” 采用逐页位图 + OOXML 文档的方式实现，得到的是**当前排版与原件一致、
//! 但文字不可编辑**的 Word：这一点在能力矩阵与验收报告里都会明确标注，绝不说成原生转换。

use crate::common;
use formatferry_core::error::{EngineError, EngineErrorKind};
use formatferry_core::model::*;
use formatferry_core::registry::{Engine, ExecContext, PlannedOp};
use formatferry_core::util::{self, RunOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

const OFFICE_EXTS: &[&str] = &[
    "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "txt", "csv",
];
const PANDOC_EXTS: &[&str] = &[
    "md", "markdown", "html", "htm", "docx", "odt", "rtf", "txt", "epub", "fb2", "org", "rst",
];

pub struct DocumentEngine;

impl DocumentEngine {
    pub fn new() -> Self {
        DocumentEngine
    }

    fn soffice(&self) -> Result<PathBuf, EngineError> {
        util::find_tool("soffice")
            .or_else(|| util::find_tool("libreoffice"))
            .ok_or_else(|| EngineError::tool_missing("LibreOffice (soffice)"))
    }

    fn pandoc(&self) -> Result<PathBuf, EngineError> {
        util::require_tool("pandoc")
    }

    /// 用独立 UserInstallation 目录，避免并发转换时 LibreOffice 单实例锁冲突。
    fn soffice_convert(
        &self,
        ctx: &ExecContext,
        input: &Path,
        target: &str,
        outdir: &Path,
    ) -> Result<PathBuf, EngineError> {
        let soffice = self.soffice()?;
        let profile = ctx.work_dir.join("lo-profile");
        std::fs::create_dir_all(&profile)?;
        let profile_url = format!("file://{}", profile.to_string_lossy().replace('\\', "/"));
        let args = vec![
            format!("-env:UserInstallation={profile_url}"),
            "--headless".into(),
            "--norestore".into(),
            "--nolockcheck".into(),
            "--nodefault".into(),
            "--convert-to".into(),
            target.into(),
            "--outdir".into(),
            outdir.to_string_lossy().to_string(),
            input.to_string_lossy().to_string(),
        ];
        ctx.report(10, format!("LibreOffice → {target}"));
        let out = util::run_command(
            &soffice,
            &args,
            RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir),
        )?;
        if !out.success() {
            return Err(common::tool_failure(&out));
        }
        let produced = std::fs::read_dir(outdir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .find(|p| {
                p.extension()
                    .map(|e| e.to_string_lossy().eq_ignore_ascii_case(target))
                    .unwrap_or(false)
            })
            .ok_or_else(|| {
                EngineError::new(
                    EngineErrorKind::InvalidOutput,
                    format!("LibreOffice reported success but produced no .{target} file"),
                )
            })?;
        Ok(produced)
    }

    fn pandoc_convert(
        &self,
        ctx: &ExecContext,
        input: &Path,
        target: &str,
        output: &Path,
    ) -> Result<(), EngineError> {
        let pandoc = self.pandoc()?;
        let args = vec![
            input.to_string_lossy().to_string(),
            "-o".into(),
            output.to_string_lossy().to_string(),
            "--standalone".into(),
        ];
        ctx.report(20, format!("pandoc → {target}"));
        let out = util::run_command(
            &pandoc,
            &args,
            RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir),
        )?;
        if !out.success() {
            return Err(common::tool_failure(&out));
        }
        Ok(())
    }
}

impl Default for DocumentEngine {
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
    input_max: usize,
    output_ext: &str,
    params: Vec<ParamSpec>,
    engine: &str,
) -> OperationInfo {
    OperationInfo {
        id: id.into(),
        engine: engine.into(),
        category,
        title_zh: title_zh.into(),
        title_en: title_en.into(),
        input_min: 1,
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

impl Engine for DocumentEngine {
    fn id(&self) -> &'static str {
        "document"
    }

    fn probe(&self) -> EngineProbe {
        let mut tools = Vec::new();
        let mut version = None;
        let mut any = false;
        for (name, args) in [
            ("soffice", vec!["--version"]),
            ("pandoc", vec!["--version"]),
            ("pdftoppm", vec!["-v"]),
        ] {
            match util::find_tool(name) {
                Some(path) => {
                    any = true;
                    let v = util::tool_version(&path, &args);
                    if name == "soffice" {
                        version = v.clone();
                    }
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
        if any {
            let mut probe = EngineProbe::available(tools);
            probe.version = version;
            probe
        } else {
            EngineProbe::missing(
                "soffice",
                "未检测到 LibreOffice 或 Pandoc，Office 文档转换不可用。",
                "Neither LibreOffice nor Pandoc was found; Office document conversion is unavailable.",
            )
        }
    }

    fn operations(&self) -> Vec<OperationInfo> {
        vec![
            note(
                op(
                    "doc.office_to_pdf",
                    Category::Document,
                    "Office 文档转 PDF",
                    "Office to PDF",
                    OFFICE_EXTS,
                    1,
                    "pdf",
                    vec![ParamSpec::choice(
                        "layout",
                        "排版保真",
                        "Layout fidelity",
                        "high",
                        &["high"],
                    )],
                    "document",
                ),
                "由 LibreOffice 排版引擎输出，排版与原件基本一致；特殊字体缺失时会替换字体并导致细微位移。",
                "Rendered by LibreOffice; layout closely matches the original. Missing fonts are substituted and may shift slightly.",
            ),
            note(
                op(
                    "doc.convert",
                    Category::Document,
                    "文档格式互转",
                    "Convert document",
                    PANDOC_EXTS,
                    1,
                    "docx",
                    vec![ParamSpec::choice(
                        "format",
                        "输出格式",
                        "Format",
                        "docx",
                        &["docx", "html", "md", "odt", "epub", "txt"],
                    )],
                    "document",
                ),
                "由 Pandoc 做结构化转换，标题/列表/表格会保留，但复杂排版（分栏、文本框、艺术字）会丢失。",
                "Pandoc performs structural conversion; headings, lists and tables survive, but complex layout (columns, text boxes) is lost.",
            ),
            note(
                op(
                    "doc.text_to_pdf",
                    Category::Document,
                    "文本 / Markdown 转 PDF",
                    "Text to PDF",
                    &["txt", "md", "markdown", "html", "htm", "rtf"],
                    1,
                    "pdf",
                    vec![],
                    "document",
                ),
                "先把文本转成 DOCX 再交给 LibreOffice 排版，因此支持中文与基础样式；不执行网页脚本。",
                "Text is first converted to DOCX and then typeset by LibreOffice, so CJK works; web scripts are not executed.",
            ),
            note(
                op(
                    "ebook.convert",
                    Category::Ebook,
                    "电子书格式转换",
                    "Convert ebook",
                    &["epub", "fb2", "md", "html", "txt"],
                    1,
                    "epub",
                    vec![ParamSpec::choice(
                        "format",
                        "输出格式",
                        "Format",
                        "epub",
                        &["epub", "html", "md", "txt", "docx"],
                    )],
                    "document",
                ),
                "由 Pandoc 重排，目录与章节结构保留；DRM 加密的电子书无法处理。",
                "Repaginated by Pandoc; chapters and TOC survive. DRM-protected ebooks cannot be processed.",
            ),
            note(
                op(
                    "doc.pdf_to_word",
                    Category::Document,
                    "PDF 转 Word（图片版）",
                    "PDF to Word (image based)",
                    &["pdf"],
                    1,
                    "docx",
                    vec![
                        ParamSpec::int("dpi", "渲染分辨率", "Render DPI", 150, 72, 400),
                        ParamSpec::choice("fit", "页面适配", "Fit", "width", &["width", "page"]),
                    ],
                    "document",
                ),
                "重要限制：输出为「每页一张高清图片」的 Word，视觉与原件一致但文字不可编辑、不可搜索。免费引擎无法可靠还原字体、分栏与表格结构，宁可如实说明也不假装原生转换。",
                "Important: the output is a Word file with one high-resolution image per page. It looks identical but text is not editable or searchable. Faithful native reflow needs commercial layout analysis, so this is labelled honestly instead of pretending.",
            ),
            note(
                op(
                    "doc.pdf_to_pptx",
                    Category::Document,
                    "PDF 转 PPT（图片版）",
                    "PDF to PPT (image based)",
                    &["pdf"],
                    1,
                    "pptx",
                    vec![ParamSpec::int("dpi", "渲染分辨率", "Render DPI", 150, 72, 400)],
                    "document",
                ),
                "重要限制：输出为「每页一张高清图片」的 PPTX，视觉与原件一致但文字不可编辑、不可搜索；矢量版（文字/形状可编辑）暂缓提供。",
                "Important: the output is a PPTX with one high-resolution image per slide. It looks identical but text is not editable or searchable. The editable vector version is deferred.",
            ),
        ]
    }

    fn availability(&self, op_id: &str) -> Option<Availability> {
        let needs: &[&str] = match op_id {
            "doc.office_to_pdf" | "doc.text_to_pdf" => &["soffice"],
            "doc.convert" | "ebook.convert" => &["pandoc"],
            "doc.pdf_to_word" | "doc.pdf_to_pptx" => &["pdftoppm"],
            _ => &[],
        };
        for tool in needs {
            if util::find_tool(tool).is_none() {
                return Some(Availability::ToolMissing {
                    tool: (*tool).into(),
                    reason_zh: format!("该操作依赖 {tool}，本机未检测到。"),
                    reason_en: format!("This operation requires {tool}, which was not found."),
                });
            }
        }
        None
    }

    fn planned(&self) -> Vec<PlannedOp> {
        vec![
            PlannedOp {
                info: op(
                    "doc.pdf_to_excel",
                    Category::Document,
                    "PDF 转 Excel（表格识别）",
                    "PDF to Excel (table extraction)",
                    &["pdf"],
                    1,
                    "xlsx",
                    vec![],
                    "document",
                ),
                note_zh: "需要表格版面分析 + 单元格重建，当前仅能提供 PDF→文本/OCR；不做“看起来像 Excel 的图片”。".into(),
                note_en: "Requires table layout analysis and cell reconstruction; only text/OCR extraction is available today.".into(),
            },
            PlannedOp {
                info: op(
                    "doc.pdf_to_ppt",
                    Category::Document,
                    "PDF 转 PPT（矢量版）",
                    "PDF to PPT (vector)",
                    &["pdf"],
                    1,
                    "pptx",
                    vec![],
                    "document",
                ),
                note_zh: "矢量对象逐层还原需要完整 PDF 图形模型映射，暂缓；避免产出错位的假 PPT。".into(),
                note_en: "Vector-level reconstruction is deferred rather than producing misaligned slides.".into(),
            },
        ]
    }

    fn run(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        match job.op.as_str() {
            "doc.office_to_pdf" => {
                let temp_dir = ctx.work_dir.join("lo-out");
                std::fs::create_dir_all(&temp_dir)?;
                let produced = self.soffice_convert(ctx, &job.inputs[0], "pdf", &temp_dir)?;
                let out = common::out_path(ctx, job, "pdf", "pdf")?;
                std::fs::rename(&produced, &out)?;
                ctx.report(100, "converted with LibreOffice");
                Ok(vec![out])
            }
            "doc.text_to_pdf" => {
                // 文本 → DOCX（pandoc）→ PDF（LibreOffice）
                let docx = ctx.work_dir.join("text.docx");
                if self.pandoc().is_ok() {
                    self.pandoc_convert(ctx, &job.inputs[0], "docx", &docx)?;
                } else {
                    plain_text_to_docx(&job.inputs[0], &docx)?;
                }
                let temp_dir = ctx.work_dir.join("lo-out");
                std::fs::create_dir_all(&temp_dir)?;
                let produced = self.soffice_convert(ctx, &docx, "pdf", &temp_dir)?;
                let out = common::out_path(ctx, job, "pdf", "pdf")?;
                std::fs::rename(&produced, &out)?;
                ctx.report(100, "typeset with LibreOffice");
                Ok(vec![out])
            }
            "doc.convert" => {
                let format = job.param_str("format").unwrap_or_else(|| "docx".into());
                let out = common::out_path(ctx, job, "converted", &format)?;
                self.pandoc_convert(ctx, &job.inputs[0], &format, &out)?;
                ctx.report(100, "converted with Pandoc");
                Ok(vec![out])
            }
            "ebook.convert" => {
                let format = job.param_str("format").unwrap_or_else(|| "epub".into());
                let out = common::out_path(ctx, job, "converted", &format)?;
                self.pandoc_convert(ctx, &job.inputs[0], &format, &out)?;
                ctx.report(100, "converted with Pandoc");
                Ok(vec![out])
            }
            "doc.pdf_to_word" => self.pdf_to_word(ctx, job),
            "doc.pdf_to_pptx" => self.pdf_to_pptx(ctx, job),
            other => Err(EngineError::unsupported(format!(
                "document engine has no op {other}"
            ))),
        }
    }
}

impl DocumentEngine {
    fn pdf_to_word(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let pdftoppm = util::require_tool("pdftoppm")?;
        let dpi = common::clamp_i64(job, "dpi", 150, 72, 400);
        let prefix = ctx.work_dir.join("page");
        let args = vec![
            "-png".to_string(),
            "-r".into(),
            dpi.to_string(),
            job.inputs[0].to_string_lossy().to_string(),
            prefix.to_string_lossy().to_string(),
        ];
        ctx.report(5, "rendering PDF pages");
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
                    .map(|n| n.to_string_lossy().starts_with("page-"))
                    .unwrap_or(false)
            })
            .collect();
        pages.sort();
        if pages.is_empty() {
            return Err(EngineError::new(
                EngineErrorKind::InvalidOutput,
                "no pages were rendered",
            ));
        }
        let output = common::out_path(ctx, job, "word", "docx")?;
        images_to_docx(&pages, &output)?;
        ctx.report(
            100,
            format!("wrote {} page image(s) into a Word file", pages.len()),
        );
        Ok(vec![output])
    }

    fn pdf_to_pptx(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let pdftoppm = util::require_tool("pdftoppm")?;
        let dpi = common::clamp_i64(job, "dpi", 150, 72, 400);
        let prefix = ctx.work_dir.join("slide");
        let args = vec![
            "-png".to_string(),
            "-r".into(),
            dpi.to_string(),
            job.inputs[0].to_string_lossy().to_string(),
            prefix.to_string_lossy().to_string(),
        ];
        ctx.report(5, "rendering PDF pages");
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
                    .map(|n| n.to_string_lossy().starts_with("slide-"))
                    .unwrap_or(false)
            })
            .collect();
        pages.sort();
        if pages.is_empty() {
            return Err(EngineError::new(
                EngineErrorKind::InvalidOutput,
                "no pages were rendered",
            ));
        }
        let output = common::out_path(ctx, job, "slides", "pptx")?;
        images_to_pptx(&pages, &output)?;
        ctx.report(
            100,
            format!("wrote {} slide image(s) into a PPTX", pages.len()),
        );
        Ok(vec![output])
    }
}

// ---------- OOXML 写入 ----------

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn plain_text_to_docx(input: &Path, output: &Path) -> Result<(), EngineError> {
    let raw = std::fs::read(input)?;
    let text = String::from_utf8_lossy(&raw);
    let mut body = String::new();
    for line in text.lines().take(20_000) {
        body.push_str(&format!(
            "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
            xml_escape(line)
        ));
    }
    write_docx_package(&body, &[], output)
}

/// 把每页图片放进独立的段落，页宽自适应 A4 版心。
fn images_to_docx(images: &[PathBuf], output: &Path) -> Result<(), EngineError> {
    const EMU_PER_INCH: u64 = 914_400;
    const USABLE_WIDTH_INCH: f64 = 6.3;
    let max_cx = (USABLE_WIDTH_INCH * EMU_PER_INCH as f64) as u64;

    let mut media: Vec<(String, Vec<u8>)> = Vec::new();
    let mut body = String::new();

    for (idx, path) in images.iter().enumerate() {
        let data = std::fs::read(path)?;
        let (w, h) = png_size(&data).unwrap_or((1240, 1754));
        let ratio = h as f64 / w as f64;
        let cx = max_cx;
        let cy = (cx as f64 * ratio) as u64;
        let name = format!("page{}.png", idx + 1);
        let rid = format!("rId{}", idx + 10);
        body.push_str(&format!(
            "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:drawing>\
             <wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
             <wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{id}\" name=\"Page {n}\"/>\
             <a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
             <pic:pic><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"{name}\"/><pic:cNvPicPr/></pic:nvPicPr>\
             <pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
             <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
             <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>\
             </a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>",
            cx = cx,
            cy = cy,
            id = idx + 1,
            n = idx + 1,
            name = name,
            rid = rid
        ));
        media.push((name, data));
    }

    write_docx_package(&body, &media, output)
}

fn write_docx_package(
    body: &str,
    media: &[(String, Vec<u8>)],
    output: &Path,
) -> Result<(), EngineError> {
    let file = std::fs::File::create(output)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Default Extension=\"png\" ContentType=\"image/png\"/>\
         <Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/>\
         <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
         </Types>".to_string();
    zip.start_file("[Content_Types].xml", opts)
        .map_err(|e| EngineError::internal(e.to_string()))?;
    zip.write_all(content_types.as_bytes())?;

    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
        </Relationships>";
    zip.start_file("_rels/.rels", opts)
        .map_err(|e| EngineError::internal(e.to_string()))?;
    zip.write_all(rels.as_bytes())?;

    let mut doc_rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (idx, (name, _)) in media.iter().enumerate() {
        doc_rels.push_str(&format!(
            "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/{}\"/>",
            idx + 10,
            name
        ));
    }
    doc_rels.push_str("</Relationships>");
    zip.start_file("word/_rels/document.xml.rels", opts)
        .map_err(|e| EngineError::internal(e.to_string()))?;
    zip.write_all(doc_rels.as_bytes())?;

    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
         xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
         xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
         xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
         xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
         <w:body>{}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/>\
         <w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\"/></w:sectPr></w:body></w:document>",
        body
    );
    zip.start_file("word/document.xml", opts)
        .map_err(|e| EngineError::internal(e.to_string()))?;
    zip.write_all(document.as_bytes())?;

    for (name, data) in media {
        zip.start_file(format!("word/media/{name}"), opts)
            .map_err(|e| EngineError::internal(e.to_string()))?;
        zip.write_all(data)?;
    }
    zip.finish()
        .map_err(|e| EngineError::internal(e.to_string()))?;
    Ok(())
}

/// 把每页图片写成独立幻灯片的 PPTX（16:9，图片按比例居中铺满）。
fn images_to_pptx(images: &[PathBuf], output: &Path) -> Result<(), EngineError> {
    const SLIDE_CX: u64 = 12_192_000;
    const SLIDE_CY: u64 = 6_858_000;

    let mut media: Vec<(String, Vec<u8>)> = Vec::new();
    for (idx, path) in images.iter().enumerate() {
        let data = std::fs::read(path)?;
        media.push((format!("page{}.png", idx + 1), data));
    }

    let file = std::fs::File::create(output)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let mut content_types = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Default Extension=\"png\" ContentType=\"image/png\"/>\
         <Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/>\
         <Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/>\
         <Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/>",
    );
    for idx in 1..=media.len() {
        content_types.push_str(&format!(
            "<Override PartName=\"/ppt/slides/slide{idx}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"
        ));
    }
    content_types.push_str("</Types>");
    write_zip(
        &mut zip,
        opts,
        "[Content_Types].xml",
        content_types.as_bytes(),
    )?;

    write_zip(
        &mut zip,
        opts,
        "_rels/.rels",
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"ppt/presentation.xml\"/>\
         </Relationships>".as_bytes(),
    )?;

    let mut sld_ids = String::new();
    let mut pres_rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/>",
    );
    for idx in 1..=media.len() {
        let rid = format!("rId{}", idx + 9);
        sld_ids.push_str(&format!(
            "<p:sldId id=\"{}\" r:id=\"{rid}\"/>",
            255 + idx as u32
        ));
        pres_rels.push_str(&format!(
            "<Relationship Id=\"{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{idx}.xml\"/>"
        ));
    }
    pres_rels.push_str("</Relationships>");

    let presentation = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <p:presentation xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
         <p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst>\
         <p:sldIdLst>{sld_ids}</p:sldIdLst>\
         <p:sldSz cx=\"{SLIDE_CX}\" cy=\"{SLIDE_CY}\" type=\"screen16x9\"/>\
         <p:notesSz cx=\"6858000\" cy=\"9144000\"/>\
         </p:presentation>"
    );
    write_zip(
        &mut zip,
        opts,
        "ppt/presentation.xml",
        presentation.as_bytes(),
    )?;
    write_zip(
        &mut zip,
        opts,
        "ppt/_rels/presentation.xml.rels",
        pres_rels.as_bytes(),
    )?;

    let master = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <p:sldMaster xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
         <p:cSld><p:spTree>\
         <p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
         <p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"12192000\" cy=\"6858000\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"12192000\" cy=\"6858000\"/></a:xfrm></p:grpSpPr>\
         </p:spTree></p:cSld>\
         <p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>\
         <p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst>\
         </p:sldMaster>";
    write_zip(
        &mut zip,
        opts,
        "ppt/slideMasters/slideMaster1.xml",
        master.as_bytes(),
    )?;
    write_zip(
        &mut zip,
        opts,
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/>\
         </Relationships>".as_bytes(),
    )?;

    let layout = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <p:sldLayout xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" type=\"blank\" preserve=\"1\">\
         <p:cSld name=\"Blank\"><p:spTree>\
         <p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
         <p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"12192000\" cy=\"6858000\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"12192000\" cy=\"6858000\"/></a:xfrm></p:grpSpPr>\
         </p:spTree></p:cSld>\
         <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>\
         </p:sldLayout>";
    write_zip(
        &mut zip,
        opts,
        "ppt/slideLayouts/slideLayout1.xml",
        layout.as_bytes(),
    )?;

    for (idx, (name, data)) in media.iter().enumerate() {
        let (w, h) = png_size(data).unwrap_or((1280, 720));
        let ratio = h as f64 / w as f64;
        let (cx, cy) = if ratio > SLIDE_CY as f64 / SLIDE_CX as f64 {
            let cy = SLIDE_CY;
            let cx = (SLIDE_CY as f64 / ratio) as u64;
            (cx, cy)
        } else {
            let cx = SLIDE_CX;
            let cy = (SLIDE_CX as f64 * ratio) as u64;
            (cx, cy)
        };
        let ox = (SLIDE_CX - cx) / 2;
        let oy = (SLIDE_CY - cy) / 2;
        let id = idx + 1;
        let slide = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\">\
             <p:cSld><p:spTree>\
             <p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>\
             <p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{SLIDE_CX}\" cy=\"{SLIDE_CY}\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"{SLIDE_CX}\" cy=\"{SLIDE_CY}\"/></a:xfrm></p:grpSpPr>\
             <p:pic>\
             <p:nvPicPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>\
             <p:blipFill><a:blip r:embed=\"rId1\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>\
             <p:spPr><a:xfrm><a:off x=\"{ox}\" y=\"{oy}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr>\
             </p:pic>\
             </p:spTree></p:cSld>\
             <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>\
             </p:sld>"
        );
        write_zip(
            &mut zip,
            opts,
            &format!("ppt/slides/slide{idx}.xml", idx = idx + 1),
            slide.as_bytes(),
        )?;
        let rels = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
             <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"../media/{name}\"/>\
             <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/>\
             </Relationships>"
        );
        write_zip(
            &mut zip,
            opts,
            &format!("ppt/slides/_rels/slide{idx}.xml.rels", idx = idx + 1),
            rels.as_bytes(),
        )?;
        write_zip(&mut zip, opts, &format!("ppt/media/{name}"), data)?;
    }

    zip.finish()
        .map_err(|e| EngineError::internal(e.to_string()))?;
    Ok(())
}

fn write_zip<W: std::io::Write + std::io::Seek>(
    zip: &mut zip::ZipWriter<W>,
    opts: zip::write::SimpleFileOptions,
    name: &str,
    data: &[u8],
) -> Result<(), EngineError> {
    zip.start_file(name, opts)
        .map_err(|e| EngineError::internal(e.to_string()))?;
    zip.write_all(data)?;
    Ok(())
}

/// 从 PNG 头读取宽高（IHDR）。
fn png_size(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 24 || &data[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
    let h = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
    Some((w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_size_reads_ihdr() {
        let mut head = Vec::new();
        head.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        head.extend_from_slice(&[0, 0, 0, 13]);
        head.extend_from_slice(b"IHDR");
        head.extend_from_slice(&640u32.to_be_bytes());
        head.extend_from_slice(&480u32.to_be_bytes());
        assert_eq!(png_size(&head), Some((640, 480)));
    }
}
