use std::io::{Cursor, Write};

use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::BatchInput;

pub fn sample_html_bytes(idx: usize) -> Vec<u8> {
    format!(
        r#"<!doctype html>
<html>
  <head>
    <title>Report {idx}</title>
    <style>body {{ color: #111; }}</style>
    <script>console.log("skip me");</script>
  </head>
  <body>
    <h1>DevBox Quarterly Report {idx}</h1>
    <p>Converted cleanly in <strong>pure Rust</strong> with <em>zero Python runtime</em>.</p>
    <ul>
      <li>Fast HTML to Markdown parsing</li>
      <li>Parallel rayon batch execution</li>
    </ul>
  </body>
</html>"#
    )
    .into_bytes()
}

pub fn sample_docx_bytes(idx: usize) -> Vec<u8> {
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p>
      <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
      <w:r><w:t>Architecture Spec {idx}</w:t></w:r>
    </w:p>
    <w:p>
      <w:r><w:t>Built with </w:t></w:r>
      <w:r><w:rPr><w:b/></w:rPr><w:t>markitdown-rs</w:t></w:r>
      <w:r><w:t> in pure Rust.</w:t></w:r>
    </w:p>
    <w:p>
      <w:pPr><w:numPr/></w:pPr>
      <w:r><w:t>Deterministic XML parsing</w:t></w:r>
    </w:p>
    <w:tbl>
      <w:tr>
        <w:tc><w:p><w:r><w:t>Module</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>Status</w:t></w:r></w:p></w:tc>
      </w:tr>
      <w:tr>
        <w:tc><w:p><w:r><w:t>DOCX Parser</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>Ready</w:t></w:r></w:p></w:tc>
      </w:tr>
    </w:tbl>
  </w:body>
</w:document>"#
    );

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default();
        let _ = zip.start_file("[Content_Types].xml", opts);
        let _ = zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#,
        );
        let _ = zip.start_file("word/document.xml", opts);
        let _ = zip.write_all(xml.as_bytes());
        let _ = zip.finish();
    }
    cursor.into_inner()
}

pub fn sample_xlsx_bytes(idx: usize) -> Vec<u8> {
    let sheet_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
    <row r="1">
      <c r="A1" t="inlineStr"><is><t>Metric</t></is></c>
      <c r="B1" t="inlineStr"><is><t>Value</t></is></c>
    </row>
    <row r="2">
      <c r="A2" t="inlineStr"><is><t>Batch {idx}</t></is></c>
      <c r="B2"><v>{val}</v></c>
    </row>
  </sheetData>
</worksheet>"#,
        val = 100 + idx
    );

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default();
        let _ = zip.start_file("[Content_Types].xml", opts);
        let _ = zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
        );
        let _ = zip.start_file("_rels/.rels", opts);
        let _ = zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
        );
        let _ = zip.start_file("xl/workbook.xml", opts);
        let _ = zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Metrics" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        );
        let _ = zip.start_file("xl/_rels/workbook.xml.rels", opts);
        let _ = zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        );
        let _ = zip.start_file("xl/worksheets/sheet1.xml", opts);
        let _ = zip.write_all(sheet_xml.as_bytes());
        let _ = zip.finish();
    }
    cursor.into_inner()
}

pub fn sample_pdf_bytes(text: &str) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });
    let content = Content {
        operations: vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 12.into()]),
            Operation::new("Td", vec![72.into(), 720.into()]),
            Operation::new("Tj", vec![Object::string_literal(text)]),
            Operation::new("ET", vec![]),
        ],
    };
    let encoded = content.encode().unwrap_or_default();
    let content_id = doc.add_object(Stream::new(dictionary! {}, encoded));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Contents" => content_id,
        "Resources" => resources_id,
    });
    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => vec![page_id.into()],
        "Count" => 1,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let mut out = Vec::new();
    let _ = doc.save_to(&mut out);
    out
}

pub fn generate_mixed_corpus(count: usize) -> Vec<BatchInput> {
    (0..count)
        .map(|i| match i % 4 {
            0 => BatchInput {
                filename: format!("report_{i:03}.html"),
                bytes: sample_html_bytes(i),
            },
            1 => BatchInput {
                filename: format!("spec_{i:03}.docx"),
                bytes: sample_docx_bytes(i),
            },
            2 => BatchInput {
                filename: format!("metrics_{i:03}.xlsx"),
                bytes: sample_xlsx_bytes(i),
            },
            _ => BatchInput {
                filename: format!("brief_{i:03}.pdf"),
                bytes: sample_pdf_bytes(&format!(
                    "DevBox Pure Rust Benchmark Document {i} with reliable PDF text extraction"
                )),
            },
        })
        .collect()
}
