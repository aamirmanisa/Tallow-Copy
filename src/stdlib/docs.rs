//! Document generator — Excel (.xlsx) and Word (.docx) from Tallow data.
//! Uses ZIP + XML (no external office libraries needed).
//!
//! Both XLSX and DOCX are ZIP archives containing XML files conforming to
//! the Office Open XML (OOXML) standard (ECMA-376 / ISO/IEC 29500).

use super::StdlibResult;
use crate::interp::Value;

use std::io::{Cursor, Write as IoWrite};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

// ═══════════════════════════════════════════════════════════════════════════
// XML escaping
// ═══════════════════════════════════════════════════════════════════════════

/// Escape XML special characters in text content.
fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

// ═══════════════════════════════════════════════════════════════════════════
// Column reference helper (A, B, ..., Z, AA, AB, ...)
// ═══════════════════════════════════════════════════════════════════════════

/// Convert a 0-based column index to an Excel column reference (A, B, ..., Z, AA, AB, ...).
fn col_ref(index: usize) -> String {
    let mut result = String::new();
    let mut n = index;
    loop {
        result.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    result
}

/// Convert a 0-based (row, col) pair to an Excel cell reference like "A1", "BC42".
fn cell_ref(row: usize, col: usize) -> String {
    format!("{}{}", col_ref(col), row + 1)
}

/// Parse a cell reference like "A1" into 0-based (row, col).
fn parse_cell_ref(cell: &str) -> Option<(usize, usize)> {
    let mut col_str = String::new();
    let mut row_str = String::new();
    for c in cell.chars() {
        if c.is_ascii_alphabetic() {
            col_str.push(c.to_ascii_uppercase());
        } else if c.is_ascii_digit() {
            row_str.push(c);
        }
    }
    if col_str.is_empty() || row_str.is_empty() {
        return None;
    }
    let mut col: usize = 0;
    for c in col_str.chars() {
        col = col * 26 + (c as usize - 'A' as usize + 1);
    }
    col -= 1; // 0-based
    let row = row_str.parse::<usize>().ok()? - 1; // 0-based
    Some((row, col))
}

// ═══════════════════════════════════════════════════════════════════════════
// Part 1: Excel (.xlsx) Generator
// ═══════════════════════════════════════════════════════════════════════════

/// Cell formatting options for Excel cells.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct CellFormat {
    pub bold: bool,
    pub font_size: Option<u16>,       // in points (11 default)
    pub font_color: Option<String>,   // hex "FF0000" for red
    pub font_name: Option<String>,    // "Arial", "Calibri", etc.
    pub bg_color: Option<String>,     // hex "FFFF00" for yellow
    pub alignment: Option<String>,    // "left", "center", "right"
    pub wrap_text: bool,
    pub number_format: Option<String>, // "$#,##0.00", "0%", "MM/DD/YYYY"
    pub border: Option<String>,       // "thin", "thick", "double", "dashed"
}

/// A single cell value in an Excel spreadsheet.
#[derive(Debug, Clone)]
pub enum ExcelCell {
    Text(String),
    Number(f64),
    Integer(i64),
    Bool(bool),
    Empty,
    /// A formula cell. Excel evaluates the formula when the file opens.
    /// The cached value is always 0.
    Formula(String),
    /// A date cell. The string should be in ISO format (YYYY-MM-DD).
    /// Stored as an Excel serial date number.
    Date(String),
    /// A hyperlink cell: (display_text, url).
    Hyperlink(String, String),
}

/// A single worksheet within an Excel workbook.
#[derive(Debug, Clone)]
pub struct ExcelSheet {
    pub name: String,
    pub rows: Vec<Vec<ExcelCell>>,
    /// Row indices that should use the bold (header) style.
    header_rows: Vec<usize>,
    /// Per-cell formatting: (row, col) -> CellFormat
    pub cell_formats: Vec<((usize, usize), CellFormat)>,
    /// Column widths: (col_index, width)
    pub col_widths: Vec<(usize, f64)>,
    /// Row heights: (row_index, height)
    pub row_heights: Vec<(usize, f64)>,
    /// Freeze panes: freeze rows above this row index
    pub freeze_row: Option<usize>,
    /// Freeze panes: freeze columns left of this col index
    pub freeze_col: Option<usize>,
    /// Merged cell ranges: (start_ref, end_ref) e.g. ("A1", "C1")
    pub merges: Vec<(String, String)>,
    /// Auto-filter range e.g. "A1:F100"
    pub auto_filter: Option<String>,
    /// Hyperlinks: (cell_ref, url)
    pub hyperlinks: Vec<(String, String)>,
}

/// An Excel workbook containing one or more sheets.
#[derive(Debug, Clone)]
pub struct ExcelWorkbook {
    pub sheets: Vec<ExcelSheet>,
}

impl ExcelSheet {
    pub fn new(name: &str) -> Self {
        ExcelSheet {
            name: name.to_string(),
            rows: Vec::new(),
            header_rows: Vec::new(),
            cell_formats: Vec::new(),
            col_widths: Vec::new(),
            row_heights: Vec::new(),
            freeze_row: None,
            freeze_col: None,
            merges: Vec::new(),
            auto_filter: None,
            hyperlinks: Vec::new(),
        }
    }

    /// Add a row of cells.
    pub fn add_row(&mut self, cells: Vec<ExcelCell>) {
        self.rows.push(cells);
    }

    /// Add a header row (bold style). Convenience wrapper that adds a row of
    /// `ExcelCell::Text` values and marks the row as bold.
    pub fn add_header(&mut self, headers: &[&str]) {
        let idx = self.rows.len();
        self.rows
            .push(headers.iter().map(|h| ExcelCell::Text(h.to_string())).collect());
        self.header_rows.push(idx);
    }

    /// Number of rows in this sheet.
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Maximum number of columns across all rows.
    pub fn col_count(&self) -> usize {
        self.rows.iter().map(|r| r.len()).max().unwrap_or(0)
    }

    /// Set formatting for a specific cell.
    pub fn set_cell_format(&mut self, row: usize, col: usize, fmt: CellFormat) {
        // Remove existing format for this cell if any
        self.cell_formats.retain(|((r, c), _)| !(*r == row && *c == col));
        self.cell_formats.push(((row, col), fmt));
    }

    /// Add a formula at a specific row and column.
    pub fn add_formula(&mut self, row: usize, col: usize, formula: &str) {
        // Ensure we have enough rows
        while self.rows.len() <= row {
            self.rows.push(Vec::new());
        }
        // Ensure the row has enough columns
        while self.rows[row].len() <= col {
            self.rows[row].push(ExcelCell::Empty);
        }
        self.rows[row][col] = ExcelCell::Formula(formula.to_string());
    }

    /// Set a cell formula by cell reference (e.g., "A3" = "SUM(A1:A2)").
    pub fn set_cell_formula(&mut self, cell: &str, formula: &str) {
        if let Some((row, col)) = parse_cell_ref(cell) {
            self.add_formula(row, col, formula);
        }
    }
}

impl ExcelWorkbook {
    pub fn new() -> Self {
        ExcelWorkbook { sheets: Vec::new() }
    }

    /// Add a new sheet and return a mutable reference to it.
    pub fn add_sheet(&mut self, name: &str) -> &mut ExcelSheet {
        self.sheets.push(ExcelSheet::new(name));
        self.sheets.last_mut().unwrap()
    }

    /// Save the workbook to a file.
    pub fn save(&self, path: &str) -> Result<(), String> {
        let bytes = self.to_bytes()?;
        std::fs::write(path, bytes).map_err(|e| format!("docs.excel_save: {e}"))
    }

    /// Generate the XLSX file as an in-memory byte vector.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let buf = Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(buf);
        let opts = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        // Collect shared strings across all sheets.
        let mut shared_strings: Vec<String> = Vec::new();
        let mut string_index = std::collections::HashMap::<String, usize>::new();

        for sheet in &self.sheets {
            for row in &sheet.rows {
                for cell in row {
                    match cell {
                        ExcelCell::Text(s) => {
                            if !string_index.contains_key(s) {
                                string_index.insert(s.clone(), shared_strings.len());
                                shared_strings.push(s.clone());
                            }
                        }
                        ExcelCell::Hyperlink(text, _) => {
                            if !string_index.contains_key(text) {
                                string_index.insert(text.clone(), shared_strings.len());
                                shared_strings.push(text.clone());
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        // ── Build dynamic styles ──
        // Collect all unique CellFormat combinations used across all sheets.
        let mut format_registry: Vec<CellFormat> = Vec::new();
        // Map from (sheet_idx, row, col) -> style index
        let mut cell_style_map = std::collections::HashMap::<(usize, usize, usize), usize>::new();

        // Style 0: Normal, Style 1: Bold (header)
        // Custom styles start at index 2.

        // Also collect unique number formats. Built-in format IDs:
        // 0 = General, 1 = "0", 2 = "0.00", 3 = "#,##0", 4 = "#,##0.00",
        // 9 = "0%", 10 = "0.00%", 14 = "MM/DD/YYYY", 11 = "0.00E+00"
        // Custom formats start at 164.
        let mut custom_num_fmts: Vec<String> = Vec::new();
        let mut num_fmt_map = std::collections::HashMap::<String, u32>::new();

        // Pre-register built-in number formats
        let builtin_fmts: &[(&str, u32)] = &[
            ("0", 1),
            ("0.00", 2),
            ("#,##0", 3),
            ("#,##0.00", 4),
            ("$#,##0.00", 4), // close enough to built-in 4
            ("0%", 9),
            ("0.00%", 10),
            ("0.00E+00", 11),
            ("MM/DD/YYYY", 14),
            ("mm/dd/yyyy", 14),
        ];
        for (fmt_str, id) in builtin_fmts {
            num_fmt_map.insert(fmt_str.to_string(), *id);
        }

        // Date format for Date cells
        let _date_num_fmt_id: u32 = 14; // MM/DD/YYYY built-in

        for (si, sheet) in self.sheets.iter().enumerate() {
            for &((row, col), ref fmt) in &sheet.cell_formats {
                // Register number format if custom
                if let Some(ref nf) = fmt.number_format {
                    if !num_fmt_map.contains_key(nf) {
                        let id = 164 + custom_num_fmts.len() as u32;
                        num_fmt_map.insert(nf.clone(), id);
                        custom_num_fmts.push(nf.clone());
                    }
                }
                // Find or insert format
                let pos = format_registry.iter().position(|f| f == fmt);
                let idx = match pos {
                    Some(i) => i + 2, // offset by 2 (Normal + Bold)
                    None => {
                        format_registry.push(fmt.clone());
                        format_registry.len() + 1 // offset by 2, but len is already +1
                    }
                };
                cell_style_map.insert((si, row, col), idx);
            }
        }

        // ── [Content_Types].xml ──
        let mut ct = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
             <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
             <Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
             <Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>\
             <Override PartName=\"/xl/sharedStrings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml\"/>"
        );
        for (i, _) in self.sheets.iter().enumerate() {
            ct.push_str(&format!(
                "<Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>",
                i + 1
            ));
        }
        ct.push_str("</Types>");

        zip.start_file("[Content_Types].xml", opts)
            .map_err(|e| format!("docs.xlsx: zip error: {e}"))?;
        zip.write_all(ct.as_bytes())
            .map_err(|e| format!("docs.xlsx: write error: {e}"))?;

        // ── _rels/.rels ──
        let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
            <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
            <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
            </Relationships>";

        zip.start_file("_rels/.rels", opts)
            .map_err(|e| format!("docs.xlsx: zip error: {e}"))?;
        zip.write_all(rels.as_bytes())
            .map_err(|e| format!("docs.xlsx: write error: {e}"))?;

        // ── xl/_rels/workbook.xml.rels ──
        let mut wb_rels = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">"
        );
        for (i, _) in self.sheets.iter().enumerate() {
            wb_rels.push_str(&format!(
                "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{}.xml\"/>",
                i + 1, i + 1
            ));
        }
        wb_rels.push_str(&format!(
            "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>",
            self.sheets.len() + 1
        ));
        wb_rels.push_str(&format!(
            "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings\" Target=\"sharedStrings.xml\"/>",
            self.sheets.len() + 2
        ));
        wb_rels.push_str("</Relationships>");

        zip.start_file("xl/_rels/workbook.xml.rels", opts)
            .map_err(|e| format!("docs.xlsx: zip error: {e}"))?;
        zip.write_all(wb_rels.as_bytes())
            .map_err(|e| format!("docs.xlsx: write error: {e}"))?;

        // ── xl/workbook.xml ──
        let mut wb = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
             xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
             <sheets>"
        );
        for (i, sheet) in self.sheets.iter().enumerate() {
            wb.push_str(&format!(
                "<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>",
                xml_escape(&sheet.name),
                i + 1,
                i + 1
            ));
        }
        wb.push_str("</sheets></workbook>");

        zip.start_file("xl/workbook.xml", opts)
            .map_err(|e| format!("docs.xlsx: zip error: {e}"))?;
        zip.write_all(wb.as_bytes())
            .map_err(|e| format!("docs.xlsx: write error: {e}"))?;

        // ── xl/styles.xml (dynamic) ──
        let styles = build_xlsx_styles(&format_registry, &custom_num_fmts, &num_fmt_map);

        zip.start_file("xl/styles.xml", opts)
            .map_err(|e| format!("docs.xlsx: zip error: {e}"))?;
        zip.write_all(styles.as_bytes())
            .map_err(|e| format!("docs.xlsx: write error: {e}"))?;

        // ── xl/sharedStrings.xml ──
        let mut ss = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <sst xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
             count=\"{}\" uniqueCount=\"{}\">",
            shared_strings.len(),
            shared_strings.len()
        );
        for s in &shared_strings {
            ss.push_str(&format!("<si><t>{}</t></si>", xml_escape(s)));
        }
        ss.push_str("</sst>");

        zip.start_file("xl/sharedStrings.xml", opts)
            .map_err(|e| format!("docs.xlsx: zip error: {e}"))?;
        zip.write_all(ss.as_bytes())
            .map_err(|e| format!("docs.xlsx: write error: {e}"))?;

        // ── xl/worksheets/sheetN.xml + rels ──
        for (si, sheet) in self.sheets.iter().enumerate() {
            // Collect hyperlinks for this sheet (from cells + sheet.hyperlinks)
            let mut sheet_hyperlinks: Vec<(String, String)> = sheet.hyperlinks.clone();
            for (ri, row) in sheet.rows.iter().enumerate() {
                for (ci, cell) in row.iter().enumerate() {
                    if let ExcelCell::Hyperlink(_, url) = cell {
                        let cr = cell_ref(ri, ci);
                        sheet_hyperlinks.push((cr, url.clone()));
                    }
                }
            }

            // Build sheet rels if there are hyperlinks
            if !sheet_hyperlinks.is_empty() {
                let mut sheet_rels = String::from(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
                     <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">"
                );
                for (hi, (_, url)) in sheet_hyperlinks.iter().enumerate() {
                    sheet_rels.push_str(&format!(
                        "<Relationship Id=\"hId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>",
                        hi + 1, xml_escape(url)
                    ));
                }
                sheet_rels.push_str("</Relationships>");

                zip.start_file(format!("xl/worksheets/_rels/sheet{}.xml.rels", si + 1), opts)
                    .map_err(|e| format!("docs.xlsx: zip error: {e}"))?;
                zip.write_all(sheet_rels.as_bytes())
                    .map_err(|e| format!("docs.xlsx: write error: {e}"))?;
            }

            // Build row height map
            let row_ht_map: std::collections::HashMap<usize, f64> =
                sheet.row_heights.iter().cloned().collect();

            let mut ws = String::from(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
                 <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
                 xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">"
            );

            // ── sheetViews with freeze panes ──
            if sheet.freeze_row.is_some() || sheet.freeze_col.is_some() {
                let fr = sheet.freeze_row.unwrap_or(0);
                let fc = sheet.freeze_col.unwrap_or(0);
                let top_left = cell_ref(fr, fc);
                ws.push_str("<sheetViews><sheetView tabSelected=\"1\" workbookViewId=\"0\">");
                ws.push_str(&format!(
                    "<pane{}{}{}state=\"frozen\"/>",
                    if fc > 0 { format!(" xSplit=\"{}\"", fc) } else { String::new() },
                    if fr > 0 { format!(" ySplit=\"{}\"", fr) } else { String::new() },
                    format!(" topLeftCell=\"{}\" ", top_left),
                ));
                ws.push_str("</sheetView></sheetViews>");
            }

            // ── cols (column widths) ──
            if !sheet.col_widths.is_empty() {
                ws.push_str("<cols>");
                for &(col_idx, width) in &sheet.col_widths {
                    let col_num = col_idx + 1; // 1-based
                    ws.push_str(&format!(
                        "<col min=\"{}\" max=\"{}\" width=\"{:.2}\" customWidth=\"1\"/>",
                        col_num, col_num, width
                    ));
                }
                ws.push_str("</cols>");
            }

            ws.push_str("<sheetData>");

            for (ri, row) in sheet.rows.iter().enumerate() {
                // Check for custom row height
                if let Some(&ht) = row_ht_map.get(&ri) {
                    ws.push_str(&format!(
                        "<row r=\"{}\" ht=\"{:.2}\" customHeight=\"1\">",
                        ri + 1, ht
                    ));
                } else {
                    ws.push_str(&format!("<row r=\"{}\">", ri + 1));
                }

                let is_header = sheet.header_rows.contains(&ri);

                for (ci, cell) in row.iter().enumerate() {
                    let cr = cell_ref(ri, ci);

                    // Determine style: check cell_style_map first, then header
                    let style_id = if let Some(&sid) = cell_style_map.get(&(si, ri, ci)) {
                        sid
                    } else if is_header {
                        1
                    } else {
                        // Check if this is a Date cell — needs date format style
                        if matches!(cell, ExcelCell::Date(_)) {
                            // Find or create a date style — we'll use a special index
                            // The date style is always the last format_registry entry + 2
                            // Actually, we need a dedicated style for date cells.
                            // We'll handle this below when emitting — use numFmtId=14 inline
                            // For now, style 0 and we rely on the date num fmt.
                            0
                        } else {
                            0
                        }
                    };

                    let style_attr = if style_id > 0 {
                        format!(" s=\"{}\"", style_id)
                    } else {
                        String::new()
                    };

                    match cell {
                        ExcelCell::Text(s) => {
                            let idx = string_index[s];
                            ws.push_str(&format!(
                                "<c r=\"{}\" t=\"s\"{}><v>{}</v></c>",
                                cr, style_attr, idx
                            ));
                        }
                        ExcelCell::Number(n) => {
                            ws.push_str(&format!(
                                "<c r=\"{}\"{}><v>{}</v></c>",
                                cr, style_attr, n
                            ));
                        }
                        ExcelCell::Integer(n) => {
                            ws.push_str(&format!(
                                "<c r=\"{}\"{}><v>{}</v></c>",
                                cr, style_attr, n
                            ));
                        }
                        ExcelCell::Bool(b) => {
                            ws.push_str(&format!(
                                "<c r=\"{}\" t=\"b\"{}><v>{}</v></c>",
                                cr,
                                style_attr,
                                if *b { 1 } else { 0 }
                            ));
                        }
                        ExcelCell::Empty => {
                            // Omit empty cells entirely — Excel handles missing cells.
                        }
                        ExcelCell::Formula(formula) => {
                            // No cached value — Excel calculates on open.
                            // Omitting <v> tells Excel the formula result is unknown.
                            ws.push_str(&format!(
                                "<c r=\"{}\" t=\"str\"{}><f>{}</f></c>",
                                cr, style_attr, xml_escape(formula)
                            ));
                        }
                        ExcelCell::Date(date_str) => {
                            let serial = date_to_serial(date_str);
                            // Use date numFmtId=14 style. We need a style with numFmtId=14.
                            // Check if we have one already assigned, otherwise use inline.
                            // We add date style at a known index during style building.
                            let date_style_id = format_registry.len() + 2; // date style is appended last
                            ws.push_str(&format!(
                                "<c r=\"{}\" s=\"{}\"><v>{}</v></c>",
                                cr, date_style_id, serial
                            ));
                        }
                        ExcelCell::Hyperlink(text, _url) => {
                            let idx = string_index[text];
                            // The cell holds the display text as a shared string.
                            // The actual URL link is established by the <hyperlinks>
                            // section below, which maps this cell ref to an r:id
                            // that points to the external URL in the rels file.
                            ws.push_str(&format!(
                                "<c r=\"{}\" t=\"s\"{}><v>{}</v></c>",
                                cr, style_attr, idx
                            ));
                        }
                    }
                }

                ws.push_str("</row>");
            }

            ws.push_str("</sheetData>");

            // ── Merge cells ──
            if !sheet.merges.is_empty() {
                ws.push_str(&format!("<mergeCells count=\"{}\">", sheet.merges.len()));
                for (start, end) in &sheet.merges {
                    ws.push_str(&format!("<mergeCell ref=\"{}:{}\"/>", start, end));
                }
                ws.push_str("</mergeCells>");
            }

            // ── Auto filter ──
            if let Some(ref range) = sheet.auto_filter {
                ws.push_str(&format!("<autoFilter ref=\"{}\"/>", xml_escape(range)));
            }

            // ── Hyperlinks ──
            if !sheet_hyperlinks.is_empty() {
                ws.push_str("<hyperlinks>");
                for (hi, (cr, _)) in sheet_hyperlinks.iter().enumerate() {
                    ws.push_str(&format!(
                        "<hyperlink ref=\"{}\" r:id=\"hId{}\"/>",
                        cr, hi + 1
                    ));
                }
                ws.push_str("</hyperlinks>");
            }

            ws.push_str("</worksheet>");

            zip.start_file(format!("xl/worksheets/sheet{}.xml", si + 1), opts)
                .map_err(|e| format!("docs.xlsx: zip error: {e}"))?;
            zip.write_all(ws.as_bytes())
                .map_err(|e| format!("docs.xlsx: write error: {e}"))?;
        }

        let cursor = zip
            .finish()
            .map_err(|e| format!("docs.xlsx: zip finish error: {e}"))?;
        Ok(cursor.into_inner())
    }
}

/// Convert an ISO date string (YYYY-MM-DD) to an Excel serial date number.
/// Excel serial date: 1 = 1900-01-01, with the Lotus 1-2-3 leap year bug
/// (1900 is treated as a leap year, so dates from 1900-03-01 onward are offset by 1).
fn date_to_serial(date_str: &str) -> i64 {
    let parts: Vec<&str> = date_str.split('-').collect();
    if parts.len() != 3 {
        return 0;
    }
    let year: i64 = parts[0].parse().unwrap_or(1900);
    let month: i64 = parts[1].parse().unwrap_or(1);
    let day: i64 = parts[2].parse().unwrap_or(1);

    // Calculate days from 1900-01-01 using a simplified algorithm
    // This handles the Excel leap year bug (Feb 29, 1900 doesn't exist but Excel counts it)
    let mut serial: i64 = 0;

    // Years
    for y in 1900..year {
        if is_leap_year(y) {
            serial += 366;
        } else {
            serial += 365;
        }
    }

    // Months in current year
    let days_in_month = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    for m in 1..month {
        serial += days_in_month[(m - 1) as usize] as i64;
        if m == 2 && is_leap_year(year) {
            serial += 1;
        }
    }

    // Days
    serial += day;

    // Excel Lotus bug: add 1 for dates after Feb 28, 1900
    if serial > 59 {
        serial += 1;
    }

    serial
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Build a dynamic styles.xml for Excel based on the formats used.
fn build_xlsx_styles(
    format_registry: &[CellFormat],
    custom_num_fmts: &[String],
    num_fmt_map: &std::collections::HashMap<String, u32>,
) -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">"
    );

    // ── numFmts (custom number formats) ──
    if !custom_num_fmts.is_empty() {
        s.push_str(&format!("<numFmts count=\"{}\">", custom_num_fmts.len()));
        for nf in custom_num_fmts {
            let id = num_fmt_map[nf];
            s.push_str(&format!(
                "<numFmt numFmtId=\"{}\" formatCode=\"{}\"/>",
                id, xml_escape(nf)
            ));
        }
        s.push_str("</numFmts>");
    }

    // ── fonts ──
    // Font 0: Normal (Calibri 11)
    // Font 1: Bold (Calibri 11)
    // Fonts 2+: custom fonts from format_registry
    let mut fonts_xml = Vec::new();
    fonts_xml.push("<font><sz val=\"11\"/><name val=\"Calibri\"/></font>".to_string());
    fonts_xml.push("<font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font>".to_string());

    // Track which fonts we've already added to dedup
    let mut font_idx_map: Vec<usize> = Vec::new(); // for each format in registry, which font index

    for fmt in format_registry {
        let font_size = fmt.font_size.unwrap_or(11);
        let font_name = fmt.font_name.as_deref().unwrap_or("Calibri");
        let mut font_xml = String::from("<font>");
        if fmt.bold {
            font_xml.push_str("<b/>");
        }
        font_xml.push_str(&format!("<sz val=\"{}\"/>", font_size));
        if let Some(ref color) = fmt.font_color {
            font_xml.push_str(&format!("<color rgb=\"FF{}\"/>", color));
        }
        font_xml.push_str(&format!("<name val=\"{}\"/>", xml_escape(font_name)));
        font_xml.push_str("</font>");

        // Check if this font already exists
        if let Some(pos) = fonts_xml.iter().position(|f| f == &font_xml) {
            font_idx_map.push(pos);
        } else {
            font_idx_map.push(fonts_xml.len());
            fonts_xml.push(font_xml);
        }
    }

    s.push_str(&format!("<fonts count=\"{}\">", fonts_xml.len()));
    for f in &fonts_xml {
        s.push_str(f);
    }
    s.push_str("</fonts>");

    // ── fills ──
    // Fill 0: none, Fill 1: gray125 (required by Excel)
    // Fills 2+: custom bg colors
    let mut fills_xml = Vec::new();
    fills_xml.push("<fill><patternFill patternType=\"none\"/></fill>".to_string());
    fills_xml.push("<fill><patternFill patternType=\"gray125\"/></fill>".to_string());

    let mut fill_idx_map: Vec<usize> = Vec::new();

    for fmt in format_registry {
        if let Some(ref bg) = fmt.bg_color {
            let fill_xml = format!(
                "<fill><patternFill patternType=\"solid\"><fgColor rgb=\"FF{}\"/></patternFill></fill>",
                bg
            );
            if let Some(pos) = fills_xml.iter().position(|f| f == &fill_xml) {
                fill_idx_map.push(pos);
            } else {
                fill_idx_map.push(fills_xml.len());
                fills_xml.push(fill_xml);
            }
        } else {
            fill_idx_map.push(0);
        }
    }

    s.push_str(&format!("<fills count=\"{}\">", fills_xml.len()));
    for f in &fills_xml {
        s.push_str(f);
    }
    s.push_str("</fills>");

    // ── borders ──
    // Border 0: none
    // Borders 1+: custom borders
    let mut borders_xml = Vec::new();
    borders_xml.push("<border><left/><right/><top/><bottom/><diagonal/></border>".to_string());

    let mut border_idx_map: Vec<usize> = Vec::new();

    for fmt in format_registry {
        if let Some(ref border_style) = fmt.border {
            let bs = match border_style.as_str() {
                "thick" => "thick",
                "double" => "double",
                "dashed" => "dashed",
                "thin" | _ => "thin",
            };
            let border_xml = format!(
                "<border>\
                 <left style=\"{bs}\"><color auto=\"1\"/></left>\
                 <right style=\"{bs}\"><color auto=\"1\"/></right>\
                 <top style=\"{bs}\"><color auto=\"1\"/></top>\
                 <bottom style=\"{bs}\"><color auto=\"1\"/></bottom>\
                 <diagonal/></border>"
            );
            if let Some(pos) = borders_xml.iter().position(|b| b == &border_xml) {
                border_idx_map.push(pos);
            } else {
                border_idx_map.push(borders_xml.len());
                borders_xml.push(border_xml);
            }
        } else {
            border_idx_map.push(0);
        }
    }

    s.push_str(&format!("<borders count=\"{}\">", borders_xml.len()));
    for b in &borders_xml {
        s.push_str(b);
    }
    s.push_str("</borders>");

    // ── cellStyleXfs ──
    s.push_str(
        "<cellStyleXfs count=\"1\">\
         <xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/>\
         </cellStyleXfs>"
    );

    // ── cellXfs ──
    // xf 0: Normal
    // xf 1: Bold (header)
    // xf 2+: custom formats
    // xf last: date format
    let total_xf = 2 + format_registry.len() + 1; // +1 for date style
    s.push_str(&format!("<cellXfs count=\"{}\">", total_xf));

    // xf 0: Normal
    s.push_str("<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>");
    // xf 1: Bold (header)
    s.push_str("<xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/>");

    // xf 2+: custom formats
    for (i, fmt) in format_registry.iter().enumerate() {
        let font_id = font_idx_map[i];
        let fill_id = fill_idx_map[i];
        let border_id = border_idx_map[i];
        let num_fmt_id = fmt.number_format.as_ref()
            .and_then(|nf| num_fmt_map.get(nf))
            .copied()
            .unwrap_or(0);

        let mut apply_attrs = String::new();
        if font_id > 0 || fmt.bold || fmt.font_size.is_some() || fmt.font_color.is_some() || fmt.font_name.is_some() {
            apply_attrs.push_str(" applyFont=\"1\"");
        }
        if fill_id > 0 {
            apply_attrs.push_str(" applyFill=\"1\"");
        }
        if border_id > 0 {
            apply_attrs.push_str(" applyBorder=\"1\"");
        }
        if num_fmt_id > 0 {
            apply_attrs.push_str(" applyNumberFormat=\"1\"");
        }
        if fmt.alignment.is_some() || fmt.wrap_text {
            apply_attrs.push_str(" applyAlignment=\"1\"");
        }

        if fmt.alignment.is_some() || fmt.wrap_text {
            let mut align_attrs = String::new();
            if let Some(ref align) = fmt.alignment {
                align_attrs.push_str(&format!(" horizontal=\"{}\"", align));
            }
            if fmt.wrap_text {
                align_attrs.push_str(" wrapText=\"1\"");
            }
            s.push_str(&format!(
                "<xf numFmtId=\"{}\" fontId=\"{}\" fillId=\"{}\" borderId=\"{}\" xfId=\"0\"{}>\
                 <alignment{}/></xf>",
                num_fmt_id, font_id, fill_id, border_id, apply_attrs, align_attrs
            ));
        } else {
            s.push_str(&format!(
                "<xf numFmtId=\"{}\" fontId=\"{}\" fillId=\"{}\" borderId=\"{}\" xfId=\"0\"{}/>\n",
                num_fmt_id, font_id, fill_id, border_id, apply_attrs
            ));
        }
    }

    // Date style (always last xf)
    s.push_str(&format!(
        "<xf numFmtId=\"{}\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>",
        14 // MM/DD/YYYY built-in
    ));

    s.push_str("</cellXfs>");
    s.push_str("</styleSheet>");
    s
}

// ── Excel convenience functions ──

/// Create an Excel workbook from CSV content.
///
/// Parses comma-separated values and puts them into a single sheet. Numeric
/// values are stored as numbers; everything else as text.
pub fn create_excel_from_csv(csv_content: &str, sheet_name: &str) -> Result<Vec<u8>, String> {
    let mut wb = ExcelWorkbook::new();
    let sheet = wb.add_sheet(sheet_name);

    for line in csv_content.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let cells: Vec<ExcelCell> = parse_csv_line(line)
            .into_iter()
            .map(|field| {
                let trimmed = field.trim();
                if trimmed.is_empty() {
                    ExcelCell::Empty
                } else if let Ok(i) = trimmed.parse::<i64>() {
                    ExcelCell::Integer(i)
                } else if let Ok(f) = trimmed.parse::<f64>() {
                    ExcelCell::Number(f)
                } else if trimmed.eq_ignore_ascii_case("true") || trimmed.eq_ignore_ascii_case("false") {
                    ExcelCell::Bool(trimmed.eq_ignore_ascii_case("true"))
                } else {
                    ExcelCell::Text(field.to_string())
                }
            })
            .collect();
        sheet.add_row(cells);
    }

    wb.to_bytes()
}

/// Parse a single CSV line, respecting quoted fields.
fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    // Escaped quote
                    chars.next();
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current.push(c);
            }
        } else {
            match c {
                '"' => in_quotes = true,
                ',' => {
                    fields.push(std::mem::take(&mut current));
                }
                _ => current.push(c),
            }
        }
    }
    fields.push(current);
    fields
}

/// Create an Excel workbook from a JSON array of objects.
///
/// Each object becomes a row. Keys from the first object become column headers.
pub fn create_excel_from_json(json_array: &str, sheet_name: &str) -> Result<Vec<u8>, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(json_array).map_err(|e| format!("docs.json_to_excel: {e}"))?;

    let arr = parsed
        .as_array()
        .ok_or_else(|| "docs.json_to_excel: input must be a JSON array".to_string())?;

    if arr.is_empty() {
        let mut wb = ExcelWorkbook::new();
        wb.add_sheet(sheet_name);
        return wb.to_bytes();
    }

    // Collect all keys from the first object to use as headers.
    let headers: Vec<String> = if let Some(obj) = arr[0].as_object() {
        obj.keys().cloned().collect()
    } else {
        return Err("docs.json_to_excel: array elements must be objects".to_string());
    };

    let mut wb = ExcelWorkbook::new();
    let sheet = wb.add_sheet(sheet_name);

    let header_refs: Vec<&str> = headers.iter().map(|s| s.as_str()).collect();
    sheet.add_header(&header_refs);

    for item in arr {
        let obj = item
            .as_object()
            .ok_or_else(|| "docs.json_to_excel: all elements must be objects".to_string())?;
        let cells: Vec<ExcelCell> = headers
            .iter()
            .map(|key| match obj.get(key) {
                None | Some(serde_json::Value::Null) => ExcelCell::Empty,
                Some(serde_json::Value::Bool(b)) => ExcelCell::Bool(*b),
                Some(serde_json::Value::Number(n)) => {
                    if let Some(i) = n.as_i64() {
                        ExcelCell::Integer(i)
                    } else if let Some(f) = n.as_f64() {
                        ExcelCell::Number(f)
                    } else {
                        ExcelCell::Text(n.to_string())
                    }
                }
                Some(serde_json::Value::String(s)) => ExcelCell::Text(s.clone()),
                Some(other) => ExcelCell::Text(other.to_string()),
            })
            .collect();
        sheet.add_row(cells);
    }

    wb.to_bytes()
}

/// Create a multi-section Excel report.
///
/// Each section becomes a block with a title row followed by the section's data
/// rows, all within a single sheet called "Report".
pub fn create_excel_report(
    title: &str,
    sections: &[(String, Vec<Vec<String>>)],
) -> Result<Vec<u8>, String> {
    let mut wb = ExcelWorkbook::new();
    let sheet = wb.add_sheet("Report");

    // Title row
    sheet.add_header(&[title]);
    // Blank row
    sheet.add_row(vec![ExcelCell::Empty]);

    for (section_title, rows) in sections {
        // Section header
        sheet.add_header(&[section_title.as_str()]);
        for row in rows {
            let cells: Vec<ExcelCell> = row.iter().map(|s| ExcelCell::Text(s.clone())).collect();
            sheet.add_row(cells);
        }
        // Blank separator row
        sheet.add_row(vec![ExcelCell::Empty]);
    }

    wb.to_bytes()
}

// ═══════════════════════════════════════════════════════════════════════════
// Part 2: Word (.docx) Generator
// ═══════════════════════════════════════════════════════════════════════════

/// A table within a Word document.
#[derive(Debug, Clone)]
pub struct DocTable {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// An element within a Word document body.
#[derive(Debug, Clone)]
pub enum DocElement {
    Heading(String, u8),
    Paragraph(String),
    Bold(String),
    Italic(String),
    Underline(String),
    Strikethrough(String),
    Superscript(String),
    Subscript(String),
    Aligned(String, String), // (text, alignment: "left"/"center"/"right"/"justify")
    BulletList(Vec<String>),
    NumberedList(Vec<String>),
    /// Nested bullet list: each item is (indent_level, text). Level 0 = top-level.
    NestedBulletList(Vec<(u8, String)>),
    /// Nested numbered list: each item is (indent_level, text). Level 0 = top-level.
    NestedNumberedList(Vec<(u8, String)>),
    Table(DocTable),
    PageBreak,
    HorizontalRule,
    /// A hyperlink: (display_text, url).
    Link(String, String),
    /// An embedded image.
    Image {
        data: Vec<u8>,
        width_cm: f64,
        height_cm: f64,
        alt_text: String,
    },
    /// Table of Contents (auto-generated from headings).
    TableOfContents,
}

/// A Word document composed of sequential elements.
#[derive(Debug, Clone)]
pub struct WordDocument {
    pub elements: Vec<DocElement>,
    /// Page width in twips (12240 = 8.5 inches).
    pub page_width: u32,
    /// Page height in twips (15840 = 11 inches).
    pub page_height: u32,
    /// Top margin in twips (1440 = 1 inch).
    pub margin_top: u32,
    /// Bottom margin in twips.
    pub margin_bottom: u32,
    /// Left margin in twips.
    pub margin_left: u32,
    /// Right margin in twips.
    pub margin_right: u32,
    /// Header text (appears at top of every page).
    pub header_text: Option<String>,
    /// Footer text (appears at bottom of every page).
    pub footer_text: Option<String>,
}

impl WordDocument {
    pub fn new() -> Self {
        WordDocument {
            elements: Vec::new(),
            page_width: 12240,   // 8.5 inches
            page_height: 15840,  // 11 inches
            margin_top: 1440,    // 1 inch
            margin_bottom: 1440,
            margin_left: 1440,
            margin_right: 1440,
            header_text: None,
            footer_text: None,
        }
    }

    pub fn add_heading(&mut self, text: &str, level: u8) {
        let level = level.clamp(1, 6);
        self.elements.push(DocElement::Heading(text.to_string(), level));
    }

    pub fn add_paragraph(&mut self, text: &str) {
        self.elements.push(DocElement::Paragraph(text.to_string()));
    }

    pub fn add_bold(&mut self, text: &str) {
        self.elements.push(DocElement::Bold(text.to_string()));
    }

    pub fn add_italic(&mut self, text: &str) {
        self.elements.push(DocElement::Italic(text.to_string()));
    }

    pub fn add_underline(&mut self, text: &str) {
        self.elements.push(DocElement::Underline(text.to_string()));
    }

    pub fn add_strikethrough(&mut self, text: &str) {
        self.elements.push(DocElement::Strikethrough(text.to_string()));
    }

    pub fn add_superscript(&mut self, text: &str) {
        self.elements.push(DocElement::Superscript(text.to_string()));
    }

    pub fn add_subscript(&mut self, text: &str) {
        self.elements.push(DocElement::Subscript(text.to_string()));
    }

    pub fn add_aligned(&mut self, text: &str, alignment: &str) {
        self.elements.push(DocElement::Aligned(text.to_string(), alignment.to_string()));
    }

    pub fn add_table(&mut self, headers: &[&str], rows: &[Vec<String>]) {
        self.elements.push(DocElement::Table(DocTable {
            headers: headers.iter().map(|h| h.to_string()).collect(),
            rows: rows.to_vec(),
        }));
    }

    pub fn add_bullet_list(&mut self, items: &[&str]) {
        self.elements.push(DocElement::BulletList(
            items.iter().map(|s| s.to_string()).collect(),
        ));
    }

    pub fn add_numbered_list(&mut self, items: &[&str]) {
        self.elements.push(DocElement::NumberedList(
            items.iter().map(|s| s.to_string()).collect(),
        ));
    }

    pub fn add_nested_bullet_list(&mut self, items: &[(u8, String)]) {
        self.elements.push(DocElement::NestedBulletList(items.to_vec()));
    }

    pub fn add_nested_numbered_list(&mut self, items: &[(u8, String)]) {
        self.elements.push(DocElement::NestedNumberedList(items.to_vec()));
    }

    pub fn add_page_break(&mut self) {
        self.elements.push(DocElement::PageBreak);
    }

    pub fn add_horizontal_rule(&mut self) {
        self.elements.push(DocElement::HorizontalRule);
    }

    pub fn add_link(&mut self, text: &str, url: &str) {
        self.elements.push(DocElement::Link(text.to_string(), url.to_string()));
    }

    pub fn add_image(&mut self, data: Vec<u8>, width_cm: f64, height_cm: f64, alt_text: &str) {
        self.elements.push(DocElement::Image {
            data,
            width_cm,
            height_cm,
            alt_text: alt_text.to_string(),
        });
    }

    pub fn add_table_of_contents(&mut self) {
        self.elements.push(DocElement::TableOfContents);
    }

    /// Save the document to a file.
    pub fn save(&self, path: &str) -> Result<(), String> {
        let bytes = self.to_bytes()?;
        std::fs::write(path, bytes).map_err(|e| format!("docs.word_save: {e}"))
    }

    /// Generate the DOCX file as an in-memory byte vector.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let buf = Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(buf);
        let opts = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        // Collect all images and links for relationship tracking
        let mut images: Vec<(&[u8], String)> = Vec::new(); // (data, content_type)
        let mut links: Vec<String> = Vec::new(); // urls

        for elem in &self.elements {
            match elem {
                DocElement::Image { data, alt_text: _, .. } => {
                    // Detect image type from magic bytes
                    let ct = if data.starts_with(b"\x89PNG") {
                        "image/png"
                    } else if data.starts_with(b"\xFF\xD8") {
                        "image/jpeg"
                    } else if data.starts_with(b"GIF") {
                        "image/gif"
                    } else {
                        "image/png" // default
                    };
                    images.push((data, ct.to_string()));
                }
                DocElement::Link(_, url) => {
                    links.push(url.clone());
                }
                _ => {}
            }
        }

        let has_header = self.header_text.is_some();
        let has_footer = self.footer_text.is_some();

        // ── [Content_Types].xml ──
        let mut content_types = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
            <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
            <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
            <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
            <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
            <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
            <Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>"
        );

        if has_header {
            content_types.push_str(
                "<Override PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/>"
            );
        }
        if has_footer {
            content_types.push_str(
                "<Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>"
            );
        }

        // Image content types
        let mut has_png = false;
        let mut has_jpeg = false;
        let mut has_gif = false;
        for (_, ct) in &images {
            match ct.as_str() {
                "image/png" => has_png = true,
                "image/jpeg" => has_jpeg = true,
                "image/gif" => has_gif = true,
                _ => {}
            }
        }
        if has_png {
            content_types.push_str("<Default Extension=\"png\" ContentType=\"image/png\"/>");
        }
        if has_jpeg {
            content_types.push_str("<Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/>");
        }
        if has_gif {
            content_types.push_str("<Default Extension=\"gif\" ContentType=\"image/gif\"/>");
        }

        content_types.push_str("</Types>");

        zip.start_file("[Content_Types].xml", opts)
            .map_err(|e| format!("docs.docx: zip error: {e}"))?;
        zip.write_all(content_types.as_bytes())
            .map_err(|e| format!("docs.docx: write error: {e}"))?;

        // ── _rels/.rels ──
        let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
            <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
            <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
            </Relationships>";

        zip.start_file("_rels/.rels", opts)
            .map_err(|e| format!("docs.docx: zip error: {e}"))?;
        zip.write_all(rels.as_bytes())
            .map_err(|e| format!("docs.docx: write error: {e}"))?;

        // ── word/_rels/document.xml.rels ──
        let mut doc_rels = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
            <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
            <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
            <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>"
        );

        let mut next_rid = 3;

        // Header/footer rels
        let header_rid;
        let footer_rid;
        if has_header {
            header_rid = next_rid;
            doc_rels.push_str(&format!(
                "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/header\" Target=\"header1.xml\"/>",
                header_rid
            ));
            next_rid += 1;
        } else {
            header_rid = 0;
        }
        if has_footer {
            footer_rid = next_rid;
            doc_rels.push_str(&format!(
                "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer1.xml\"/>",
                footer_rid
            ));
            next_rid += 1;
        } else {
            footer_rid = 0;
        }

        // Image rels
        let mut image_rids = Vec::new();
        for (ii, (_, ct)) in images.iter().enumerate() {
            let ext = match ct.as_str() {
                "image/jpeg" => "jpeg",
                "image/gif" => "gif",
                _ => "png",
            };
            let rid = next_rid;
            doc_rels.push_str(&format!(
                "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image{}.{}\"/>",
                rid, ii + 1, ext
            ));
            image_rids.push(rid);
            next_rid += 1;
        }

        // Link rels
        let mut link_rids = Vec::new();
        for url in &links {
            let rid = next_rid;
            doc_rels.push_str(&format!(
                "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>",
                rid, xml_escape(url)
            ));
            link_rids.push(rid);
            next_rid += 1;
        }

        doc_rels.push_str("</Relationships>");

        zip.start_file("word/_rels/document.xml.rels", opts)
            .map_err(|e| format!("docs.docx: zip error: {e}"))?;
        zip.write_all(doc_rels.as_bytes())
            .map_err(|e| format!("docs.docx: write error: {e}"))?;

        // ── word/numbering.xml ──
        let numbering = build_docx_numbering();

        zip.start_file("word/numbering.xml", opts)
            .map_err(|e| format!("docs.docx: zip error: {e}"))?;
        zip.write_all(numbering.as_bytes())
            .map_err(|e| format!("docs.docx: write error: {e}"))?;

        // ── word/styles.xml ──
        let styles = build_docx_styles();

        zip.start_file("word/styles.xml", opts)
            .map_err(|e| format!("docs.docx: zip error: {e}"))?;
        zip.write_all(styles.as_bytes())
            .map_err(|e| format!("docs.docx: write error: {e}"))?;

        // ── word/header1.xml ──
        if let Some(ref header_text) = self.header_text {
            let header_xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
                 <w:hdr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
                 <w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr>\
                 <w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>\
                 </w:hdr>",
                xml_escape(header_text)
            );
            zip.start_file("word/header1.xml", opts)
                .map_err(|e| format!("docs.docx: zip error: {e}"))?;
            zip.write_all(header_xml.as_bytes())
                .map_err(|e| format!("docs.docx: write error: {e}"))?;
        }

        // ── word/footer1.xml ──
        if let Some(ref footer_text) = self.footer_text {
            let footer_xml = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
                 <w:ftr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
                 <w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr>\
                 <w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>\
                 <w:r><w:t xml:space=\"preserve\"> - Page </w:t></w:r>\
                 <w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
                 <w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r>\
                 <w:r><w:fldChar w:fldCharType=\"end\"/></w:r>\
                 </w:p></w:ftr>",
                xml_escape(footer_text)
            );
            zip.start_file("word/footer1.xml", opts)
                .map_err(|e| format!("docs.docx: zip error: {e}"))?;
            zip.write_all(footer_xml.as_bytes())
                .map_err(|e| format!("docs.docx: write error: {e}"))?;
        }

        // ── word/media/imageN.ext ──
        for (ii, (data, ct)) in images.iter().enumerate() {
            let ext = match ct.as_str() {
                "image/jpeg" => "jpeg",
                "image/gif" => "gif",
                _ => "png",
            };
            zip.start_file(format!("word/media/image{}.{}", ii + 1, ext), opts)
                .map_err(|e| format!("docs.docx: zip error: {e}"))?;
            zip.write_all(data)
                .map_err(|e| format!("docs.docx: write error: {e}"))?;
        }

        // ── word/document.xml ──
        let document = self.build_document_xml(header_rid, footer_rid, &image_rids, &link_rids);

        zip.start_file("word/document.xml", opts)
            .map_err(|e| format!("docs.docx: zip error: {e}"))?;
        zip.write_all(document.as_bytes())
            .map_err(|e| format!("docs.docx: write error: {e}"))?;

        let cursor = zip
            .finish()
            .map_err(|e| format!("docs.docx: zip finish error: {e}"))?;
        Ok(cursor.into_inner())
    }

    /// Build the `word/document.xml` content from self.elements.
    fn build_document_xml(
        &self,
        header_rid: usize,
        footer_rid: usize,
        image_rids: &[usize],
        link_rids: &[usize],
    ) -> String {
        let mut body = String::new();
        let mut image_counter = 0usize;
        let mut link_counter = 0usize;

        for elem in &self.elements {
            match elem {
                DocElement::Heading(text, level) => {
                    body.push_str(&format!(
                        "<w:p><w:pPr><w:pStyle w:val=\"Heading{}\"/></w:pPr>\
                         <w:r><w:t>{}</w:t></w:r></w:p>",
                        level,
                        xml_escape(text)
                    ));
                }
                DocElement::Paragraph(text) => {
                    body.push_str(&format!(
                        "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                        xml_escape(text)
                    ));
                }
                DocElement::Bold(text) => {
                    body.push_str(&format!(
                        "<w:p><w:r><w:rPr><w:b/></w:rPr>\
                         <w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                        xml_escape(text)
                    ));
                }
                DocElement::Italic(text) => {
                    body.push_str(&format!(
                        "<w:p><w:r><w:rPr><w:i/></w:rPr>\
                         <w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                        xml_escape(text)
                    ));
                }
                DocElement::Underline(text) => {
                    body.push_str(&format!(
                        "<w:p><w:r><w:rPr><w:u w:val=\"single\"/></w:rPr>\
                         <w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                        xml_escape(text)
                    ));
                }
                DocElement::Strikethrough(text) => {
                    body.push_str(&format!(
                        "<w:p><w:r><w:rPr><w:strike/></w:rPr>\
                         <w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                        xml_escape(text)
                    ));
                }
                DocElement::Superscript(text) => {
                    body.push_str(&format!(
                        "<w:p><w:r><w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr>\
                         <w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                        xml_escape(text)
                    ));
                }
                DocElement::Subscript(text) => {
                    body.push_str(&format!(
                        "<w:p><w:r><w:rPr><w:vertAlign w:val=\"subscript\"/></w:rPr>\
                         <w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                        xml_escape(text)
                    ));
                }
                DocElement::Aligned(text, alignment) => {
                    let jc = match alignment.as_str() {
                        "center" => "center",
                        "right" => "right",
                        "justify" => "both",
                        _ => "left",
                    };
                    body.push_str(&format!(
                        "<w:p><w:pPr><w:jc w:val=\"{}\"/></w:pPr>\
                         <w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                        jc, xml_escape(text)
                    ));
                }
                DocElement::BulletList(items) => {
                    for item in items {
                        body.push_str(&format!(
                            "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/>\
                             <w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr>\
                             </w:pPr>\
                             <w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                            xml_escape(item)
                        ));
                    }
                }
                DocElement::NumberedList(items) => {
                    for item in items {
                        body.push_str(&format!(
                            "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/>\
                             <w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"2\"/></w:numPr>\
                             </w:pPr>\
                             <w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                            xml_escape(item)
                        ));
                    }
                }
                DocElement::NestedBulletList(items) => {
                    for (level, text) in items {
                        body.push_str(&format!(
                            "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/>\
                             <w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"1\"/></w:numPr>\
                             </w:pPr>\
                             <w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                            level, xml_escape(text)
                        ));
                    }
                }
                DocElement::NestedNumberedList(items) => {
                    for (level, text) in items {
                        body.push_str(&format!(
                            "<w:p><w:pPr><w:pStyle w:val=\"ListParagraph\"/>\
                             <w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"2\"/></w:numPr>\
                             </w:pPr>\
                             <w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                            level, xml_escape(text)
                        ));
                    }
                }
                DocElement::Table(table) => {
                    body.push_str("<w:tbl>\
                        <w:tblPr>\
                        <w:tblStyle w:val=\"TableGrid\"/>\
                        <w:tblW w:w=\"0\" w:type=\"auto\"/>\
                        <w:tblBorders>\
                        <w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
                        <w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
                        <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
                        <w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
                        <w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
                        <w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
                        </w:tblBorders>\
                        </w:tblPr>");

                    // Header row
                    if !table.headers.is_empty() {
                        body.push_str("<w:tr>");
                        for hdr in &table.headers {
                            body.push_str(&format!(
                                "<w:tc><w:p><w:r><w:rPr><w:b/></w:rPr>\
                                 <w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:tc>",
                                xml_escape(hdr)
                            ));
                        }
                        body.push_str("</w:tr>");
                    }

                    // Data rows
                    for row in &table.rows {
                        body.push_str("<w:tr>");
                        for cell in row {
                            body.push_str(&format!(
                                "<w:tc><w:p><w:r>\
                                 <w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:tc>",
                                xml_escape(cell)
                            ));
                        }
                        body.push_str("</w:tr>");
                    }

                    body.push_str("</w:tbl>");
                }
                DocElement::PageBreak => {
                    // A page break character forces a new page within the current
                    // section. We follow it with an empty paragraph that carries
                    // a <w:sectPr> to begin a new section (nextPage type).
                    // This lets Word treat content after the break as an
                    // independent section with its own page-layout settings.
                    body.push_str(
                        "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>\
                         <w:p><w:pPr><w:sectPr>\
                         <w:type w:val=\"nextPage\"/>\
                         </w:sectPr></w:pPr></w:p>",
                    );
                }
                DocElement::HorizontalRule => {
                    body.push_str(
                        "<w:p><w:pPr><w:pBdr>\
                         <w:bottom w:val=\"single\" w:sz=\"12\" w:space=\"1\" w:color=\"000000\"/>\
                         </w:pBdr></w:pPr></w:p>",
                    );
                }
                DocElement::Link(text, _url) => {
                    if link_counter < link_rids.len() {
                        let rid = link_rids[link_counter];
                        body.push_str(&format!(
                            "<w:p><w:hyperlink r:id=\"rId{}\">\
                             <w:r><w:rPr><w:rStyle w:val=\"Hyperlink\"/>\
                             <w:color w:val=\"0563C1\"/><w:u w:val=\"single\"/></w:rPr>\
                             <w:t xml:space=\"preserve\">{}</w:t></w:r>\
                             </w:hyperlink></w:p>",
                            rid, xml_escape(text)
                        ));
                        link_counter += 1;
                    }
                }
                DocElement::Image { width_cm, height_cm, alt_text, .. } => {
                    if image_counter < image_rids.len() {
                        let rid = image_rids[image_counter];
                        // Convert cm to EMUs (1 cm = 360000 EMUs)
                        let cx = (*width_cm * 360000.0) as i64;
                        let cy = (*height_cm * 360000.0) as i64;
                        let img_id = image_counter + 1;

                        body.push_str(&format!(
                            "<w:p><w:r><w:drawing>\
                             <wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" \
                             xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\">\
                             <wp:extent cx=\"{}\" cy=\"{}\"/>\
                             <wp:docPr id=\"{}\" name=\"Image{}\" descr=\"{}\"/>\
                             <a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">\
                             <a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
                             <pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
                             <pic:nvPicPr><pic:cNvPr id=\"{}\" name=\"Image{}\"/><pic:cNvPicPr/></pic:nvPicPr>\
                             <pic:blipFill>\
                             <a:blip r:embed=\"rId{}\"/>\
                             <a:stretch><a:fillRect/></a:stretch>\
                             </pic:blipFill>\
                             <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>\
                             <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr>\
                             </pic:pic>\
                             </a:graphicData>\
                             </a:graphic>\
                             </wp:inline>\
                             </w:drawing></w:r></w:p>",
                            cx, cy, img_id, img_id, xml_escape(alt_text),
                            img_id, img_id,
                            rid,
                            cx, cy
                        ));
                        image_counter += 1;
                    }
                }
                DocElement::TableOfContents => {
                    // TOC complex field — all fldChar/instrText runs must live inside
                    // one <w:p>. Word re-calculates the TOC on open / Ctrl+A F9.
                    // \o "1-3" = include outline levels 1-3
                    // \h        = make entries hyperlinks
                    // \z        = hide tab leaders in Web Layout view
                    // \u        = use applied paragraph outline level
                    body.push_str(
                        "<w:p>\
                         <w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
                         <w:r><w:instrText xml:space=\"preserve\"> TOC \\o &quot;1-3&quot; \\h \\z \\u </w:instrText></w:r>\
                         <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r>\
                         <w:r><w:t>[Table of Contents - Update to populate]</w:t></w:r>\
                         <w:r><w:fldChar w:fldCharType=\"end\"/></w:r>\
                         </w:p>"
                    );
                }
            }
        }

        // ── Section properties (page size, margins, header/footer references) ──
        let mut sect_pr = String::from("<w:sectPr>");
        if header_rid > 0 {
            sect_pr.push_str(&format!(
                "<w:headerReference w:type=\"default\" r:id=\"rId{}\"/>",
                header_rid
            ));
        }
        if footer_rid > 0 {
            sect_pr.push_str(&format!(
                "<w:footerReference w:type=\"default\" r:id=\"rId{}\"/>",
                footer_rid
            ));
        }
        sect_pr.push_str(&format!(
            "<w:pgSz w:w=\"{}\" w:h=\"{}\"/>",
            self.page_width, self.page_height
        ));
        sect_pr.push_str(&format!(
            "<w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" \
             w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>",
            self.margin_top, self.margin_right, self.margin_bottom, self.margin_left
        ));
        sect_pr.push_str("</w:sectPr>");

        body.push_str(&sect_pr);

        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
             <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
             xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
             xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
             xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
             xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
             <w:body>{}</w:body></w:document>",
            body
        )
    }
}

/// Build the `word/numbering.xml` content with support for nested lists (levels 0-8).
fn build_docx_numbering() -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">"
    );

    // Abstract numbering 0: bullet list with 9 levels
    s.push_str("<w:abstractNum w:abstractNumId=\"0\">");
    let bullet_chars = [
        "\u{2022}", // bullet
        "\u{25E6}", // white bullet
        "\u{25AA}", // small black square
        "\u{2022}", // bullet
        "\u{25E6}", // white bullet
        "\u{25AA}", // small black square
        "\u{2022}", // bullet
        "\u{25E6}", // white bullet
        "\u{25AA}", // small black square
    ];
    for lvl in 0..9u8 {
        let indent = (lvl as u32 + 1) * 720;
        s.push_str(&format!(
            "<w:lvl w:ilvl=\"{}\">\
             <w:start w:val=\"1\"/>\
             <w:numFmt w:val=\"bullet\"/>\
             <w:lvlText w:val=\"{}\"/>\
             <w:lvlJc w:val=\"left\"/>\
             <w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr>\
             </w:lvl>",
            lvl, bullet_chars[lvl as usize], indent
        ));
    }
    s.push_str("</w:abstractNum>");

    // Abstract numbering 1: decimal numbered list with 9 levels
    s.push_str("<w:abstractNum w:abstractNumId=\"1\">");
    let num_fmts = ["decimal", "lowerLetter", "lowerRoman", "decimal", "lowerLetter",
                    "lowerRoman", "decimal", "lowerLetter", "lowerRoman"];
    for lvl in 0..9u8 {
        let indent = (lvl as u32 + 1) * 720;
        let fmt_text = match num_fmts[lvl as usize] {
            "lowerLetter" => format!("%{})", lvl + 1),
            "lowerRoman" => format!("(%{}.)", lvl + 1),
            _ => format!("%{}.", lvl + 1),
        };
        s.push_str(&format!(
            "<w:lvl w:ilvl=\"{}\">\
             <w:start w:val=\"1\"/>\
             <w:numFmt w:val=\"{}\"/>\
             <w:lvlText w:val=\"{}\"/>\
             <w:lvlJc w:val=\"left\"/>\
             <w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr>\
             </w:lvl>",
            lvl, num_fmts[lvl as usize], fmt_text, indent
        ));
    }
    s.push_str("</w:abstractNum>");

    s.push_str(
        "<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>\
         <w:num w:numId=\"2\"><w:abstractNumId w:val=\"1\"/></w:num>"
    );

    s.push_str("</w:numbering>");
    s
}

/// Build the `word/styles.xml` content with standard OOXML styles.
fn build_docx_styles() -> String {
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">"
    );

    // Default document run properties
    s.push_str(
        "<w:docDefaults><w:rPrDefault><w:rPr>\
         <w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\"/>\
         <w:sz w:val=\"22\"/>\
         </w:rPr></w:rPrDefault></w:docDefaults>"
    );

    // Normal style
    s.push_str(
        "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\">\
         <w:name w:val=\"Normal\"/>\
         <w:qFormat/>\
         </w:style>"
    );

    // Heading styles 1-6
    let heading_sizes = [32, 26, 24, 22, 20, 18]; // half-points
    for (i, size) in heading_sizes.iter().enumerate() {
        let level = i + 1;
        s.push_str(&format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"Heading{level}\">\
             <w:name w:val=\"heading {level}\"/>\
             <w:basedOn w:val=\"Normal\"/>\
             <w:qFormat/>\
             <w:pPr><w:spacing w:before=\"240\" w:after=\"120\"/>\
             <w:outlineLvl w:val=\"{outline}\"/></w:pPr>\
             <w:rPr><w:b/><w:sz w:val=\"{size}\"/></w:rPr>\
             </w:style>",
            outline = level - 1,
        ));
    }

    // Bold character style
    s.push_str(
        "<w:style w:type=\"character\" w:styleId=\"Bold\">\
         <w:name w:val=\"Bold\"/>\
         <w:rPr><w:b/></w:rPr>\
         </w:style>"
    );

    // Italic character style
    s.push_str(
        "<w:style w:type=\"character\" w:styleId=\"Italic\">\
         <w:name w:val=\"Italic\"/>\
         <w:rPr><w:i/></w:rPr>\
         </w:style>"
    );

    // Hyperlink character style
    s.push_str(
        "<w:style w:type=\"character\" w:styleId=\"Hyperlink\">\
         <w:name w:val=\"Hyperlink\"/>\
         <w:rPr><w:color w:val=\"0563C1\"/><w:u w:val=\"single\"/></w:rPr>\
         </w:style>"
    );

    // ListParagraph style
    s.push_str(
        "<w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\">\
         <w:name w:val=\"List Paragraph\"/>\
         <w:basedOn w:val=\"Normal\"/>\
         <w:qFormat/>\
         <w:pPr><w:ind w:left=\"720\"/></w:pPr>\
         </w:style>"
    );

    // TableGrid style
    s.push_str(
        "<w:style w:type=\"table\" w:styleId=\"TableGrid\">\
         <w:name w:val=\"Table Grid\"/>\
         <w:tblPr>\
         <w:tblBorders>\
         <w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
         <w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
         <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
         <w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
         <w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
         <w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
         </w:tblBorders>\
         </w:tblPr>\
         </w:style>"
    );

    s.push_str("</w:styles>");
    s
}

// ── Word convenience functions ──

/// Create a Word document from title + sections (each section has a title and body text).
pub fn create_word_report(
    title: &str,
    sections: &[(String, String)],
) -> Result<Vec<u8>, String> {
    let mut doc = WordDocument::new();
    doc.add_heading(title, 1);

    for (section_title, body) in sections {
        doc.add_heading(section_title, 2);
        doc.add_paragraph(body);
    }

    doc.to_bytes()
}

/// Create a Word document from a subset of Markdown.
///
/// Supports: `#`-`######` headings, `**bold**`, `*italic*`, `__underline__`,
/// `~~strikethrough~~`, `- ` bullet lists, `1. ` numbered lists, `---` horizontal
/// rules, `[text](url)` links, and plain paragraphs.
/// Tables and images are not supported in this simplified parser.
pub fn create_word_from_markdown(markdown: &str) -> Result<Vec<u8>, String> {
    let mut doc = WordDocument::new();
    let lines: Vec<&str> = markdown.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Horizontal rule
        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            doc.add_horizontal_rule();
            i += 1;
            continue;
        }

        // Page break (non-standard: ===)
        if trimmed == "===" {
            doc.add_page_break();
            i += 1;
            continue;
        }

        // Headings
        if trimmed.starts_with('#') {
            let level = trimmed.chars().take_while(|c| *c == '#').count() as u8;
            let text = trimmed[level as usize..].trim();
            doc.add_heading(text, level);
            i += 1;
            continue;
        }

        // Bullet list: collect consecutive lines starting with "- " or "* "
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            let mut items = Vec::new();
            while i < lines.len() {
                let lt = lines[i].trim();
                if let Some(rest) = lt.strip_prefix("- ").or_else(|| lt.strip_prefix("* ")) {
                    items.push(rest.to_string());
                    i += 1;
                } else {
                    break;
                }
            }
            let refs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
            doc.add_bullet_list(&refs);
            continue;
        }

        // Numbered list: collect consecutive lines matching N. pattern
        if trimmed.len() > 2 && trimmed.chars().next().unwrap_or(' ').is_ascii_digit() {
            if let Some(dot_pos) = trimmed.find(". ") {
                let prefix = &trimmed[..dot_pos];
                if prefix.chars().all(|c| c.is_ascii_digit()) {
                    let mut items = Vec::new();
                    while i < lines.len() {
                        let lt = lines[i].trim();
                        if let Some(dp) = lt.find(". ") {
                            let pfx = &lt[..dp];
                            if pfx.chars().all(|c| c.is_ascii_digit()) {
                                items.push(lt[dp + 2..].to_string());
                                i += 1;
                                continue;
                            }
                        }
                        break;
                    }
                    let refs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
                    doc.add_numbered_list(&refs);
                    continue;
                }
            }
        }

        // Strikethrough paragraph: ~~text~~
        if trimmed.starts_with("~~") && trimmed.ends_with("~~") && trimmed.len() > 4 {
            doc.add_strikethrough(&trimmed[2..trimmed.len() - 2]);
            i += 1;
            continue;
        }

        // Underline paragraph: __text__
        if trimmed.starts_with("__") && trimmed.ends_with("__") && trimmed.len() > 4 {
            doc.add_underline(&trimmed[2..trimmed.len() - 2]);
            i += 1;
            continue;
        }

        // Bold paragraph: **text**
        if trimmed.starts_with("**") && trimmed.ends_with("**") && trimmed.len() > 4 {
            doc.add_bold(&trimmed[2..trimmed.len() - 2]);
            i += 1;
            continue;
        }

        // Italic paragraph: *text*
        if trimmed.starts_with('*') && trimmed.ends_with('*') && !trimmed.starts_with("**") && trimmed.len() > 2 {
            doc.add_italic(&trimmed[1..trimmed.len() - 1]);
            i += 1;
            continue;
        }

        // Link: [text](url) — entire line is a link
        if trimmed.starts_with('[') && trimmed.contains("](") && trimmed.ends_with(')') {
            if let Some(bracket_end) = trimmed.find("](") {
                let text = &trimmed[1..bracket_end];
                let url = &trimmed[bracket_end + 2..trimmed.len() - 1];
                doc.add_link(text, url);
                i += 1;
                continue;
            }
        }

        // Plain paragraph
        doc.add_paragraph(trimmed);
        i += 1;
    }

    doc.to_bytes()
}

// ═══════════════════════════════════════════════════════════════════════════
// Part 3: Dispatch Integration
// ═══════════════════════════════════════════════════════════════════════════

/// Dispatch a `tallow.docs.*` function call.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        // ── Excel ──
        "excel_create" => Some(dispatch_excel_create(args)),
        "excel_add_sheet" => Some(dispatch_excel_add_sheet(args)),
        "excel_add_header" => Some(dispatch_excel_add_header(args)),
        "excel_add_row" => Some(dispatch_excel_add_row(args)),
        "excel_add_formula" => Some(dispatch_excel_add_formula(args)),
        "excel_set_cell_format" => Some(dispatch_excel_set_cell_format(args)),
        "excel_set_col_width" => Some(dispatch_excel_set_col_width(args)),
        "excel_set_row_height" => Some(dispatch_excel_set_row_height(args)),
        "excel_freeze_panes" => Some(dispatch_excel_freeze_panes(args)),
        "excel_merge_cells" => Some(dispatch_excel_merge_cells(args)),
        "excel_auto_filter" => Some(dispatch_excel_auto_filter(args)),
        "excel_add_hyperlink" => Some(dispatch_excel_add_hyperlink(args)),
        "excel_save" => Some(dispatch_excel_save(args)),
        "excel_to_bytes" => Some(dispatch_excel_to_bytes(args)),

        // ── Word ──
        "word_create" => Some(dispatch_word_create(args)),
        "word_add_heading" => Some(dispatch_word_add_heading(args)),
        "word_add_paragraph" => Some(dispatch_word_add_paragraph(args)),
        "word_add_bold" => Some(dispatch_word_add_bold(args)),
        "word_add_italic" => Some(dispatch_word_add_italic(args)),
        "word_add_underline" => Some(dispatch_word_add_underline(args)),
        "word_add_strikethrough" => Some(dispatch_word_add_strikethrough(args)),
        "word_add_superscript" => Some(dispatch_word_add_superscript(args)),
        "word_add_subscript" => Some(dispatch_word_add_subscript(args)),
        "word_add_aligned" => Some(dispatch_word_add_aligned(args)),
        "word_add_table" => Some(dispatch_word_add_table(args)),
        "word_add_bullet_list" => Some(dispatch_word_add_bullet_list(args)),
        "word_add_numbered_list" => Some(dispatch_word_add_numbered_list(args)),
        "word_add_page_break" => Some(dispatch_word_add_page_break(args)),
        "word_add_link" => Some(dispatch_word_add_link(args)),
        "word_add_image" => Some(dispatch_word_add_image(args)),
        "word_add_toc" => Some(dispatch_word_add_toc(args)),
        "word_set_margins" => Some(dispatch_word_set_margins(args)),
        "word_set_page_size" => Some(dispatch_word_set_page_size(args)),
        "word_set_header" => Some(dispatch_word_set_header(args)),
        "word_set_footer" => Some(dispatch_word_set_footer(args)),
        "word_save" => Some(dispatch_word_save(args)),
        "word_to_bytes" => Some(dispatch_word_to_bytes(args)),

        // ── Convenience ──
        "csv_to_excel" => Some(dispatch_csv_to_excel(args)),
        "json_to_excel" => Some(dispatch_json_to_excel(args)),
        "excel_report" => Some(dispatch_excel_report(args)),
        "markdown_to_word" => Some(dispatch_markdown_to_word(args)),
        "word_report" => Some(dispatch_word_report(args)),

        _ => None,
    }
}

/// Dispatch a method call on a docs object.
pub fn dispatch_method(_object: &Value, _method: &str, _args: Vec<Value>) -> Option<StdlibResult> {
    None
}

// ── Helper: convert Value to a Vec<String> ──

fn value_to_string_vec(val: &Value) -> Vec<String> {
    match val {
        Value::Array(items) => items.iter().map(|v| v.as_string()).collect(),
        _ => vec![val.as_string()],
    }
}

fn value_to_string_vec_vec(val: &Value) -> Vec<Vec<String>> {
    match val {
        Value::Array(items) => items.iter().map(value_to_string_vec).collect(),
        _ => vec![value_to_string_vec(val)],
    }
}

fn require_string(args: &[Value], index: usize, fn_name: &str) -> Result<String, String> {
    args.get(index)
        .map(|v| v.as_string())
        .ok_or_else(|| format!("docs.{fn_name}: missing string argument at position {index}"))
}

fn b64_encode(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

// ── Excel dispatch functions ──

/// `docs.excel_create()` -> ExcelWorkbook as a struct
fn dispatch_excel_create(_args: Vec<Value>) -> StdlibResult {
    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(vec![]))],
    })
}

/// `docs.excel_add_sheet(workbook, name)` -> updated workbook
fn dispatch_excel_add_sheet(args: Vec<Value>) -> StdlibResult {
    let name = require_string(&args, 1, "excel_add_sheet")?;
    let wb = args.first().ok_or("docs.excel_add_sheet: missing workbook")?;

    let mut sheets = extract_sheets(wb);
    sheets.push(Value::Struct {
        name: "ExcelSheet".to_string(),
        fields: vec![
            ("name".to_string(), Value::String(name)),
            ("rows".to_string(), Value::Array(vec![])),
            ("header_rows".to_string(), Value::Array(vec![])),
            ("cell_formats".to_string(), Value::Array(vec![])),
            ("col_widths".to_string(), Value::Array(vec![])),
            ("row_heights".to_string(), Value::Array(vec![])),
            ("freeze_row".to_string(), Value::Nil),
            ("freeze_col".to_string(), Value::Nil),
            ("merges".to_string(), Value::Array(vec![])),
            ("auto_filter".to_string(), Value::Nil),
            ("hyperlinks".to_string(), Value::Array(vec![])),
        ],
    });

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_add_header(workbook, sheet_index, headers_array)` -> updated workbook
fn dispatch_excel_add_header(args: Vec<Value>) -> StdlibResult {
    let sheet_idx = args.get(1).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let headers = args.get(2).map(value_to_string_vec).unwrap_or_default();

    let wb = args.first().ok_or("docs.excel_add_header: missing workbook")?;
    let mut sheets = extract_sheets(wb);

    if sheet_idx >= sheets.len() {
        return Err(format!("docs.excel_add_header: sheet index {sheet_idx} out of range"));
    }

    // Get current rows and header_rows from the sheet
    if let Value::Struct { fields, .. } = &mut sheets[sheet_idx] {
        let row_idx = get_rows(fields).len();
        // Add the row
        let row_value = Value::Array(
            headers.iter().map(|h| Value::String(h.clone())).collect(),
        );
        push_row(fields, row_value);
        // Mark as header row
        push_header_row(fields, Value::Int(row_idx as i128));
    }

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_add_row(workbook, sheet_index, cells_array)` -> updated workbook
fn dispatch_excel_add_row(args: Vec<Value>) -> StdlibResult {
    let sheet_idx = args.get(1).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let cells = args.get(2).cloned().unwrap_or(Value::Array(vec![]));

    let wb = args.first().ok_or("docs.excel_add_row: missing workbook")?;
    let mut sheets = extract_sheets(wb);

    if sheet_idx >= sheets.len() {
        return Err(format!("docs.excel_add_row: sheet index {sheet_idx} out of range"));
    }

    if let Value::Struct { fields, .. } = &mut sheets[sheet_idx] {
        let row_value = match &cells {
            Value::Array(items) => Value::Array(items.clone()),
            _ => Value::Array(vec![cells]),
        };
        push_row(fields, row_value);
    }

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_add_formula(workbook, sheet_index, cell_ref, formula)` -> updated workbook
fn dispatch_excel_add_formula(args: Vec<Value>) -> StdlibResult {
    let sheet_idx = args.get(1).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let cell = require_string(&args, 2, "excel_add_formula")?;
    let formula = require_string(&args, 3, "excel_add_formula")?;

    let wb = args.first().ok_or("docs.excel_add_formula: missing workbook")?;
    let mut sheets = extract_sheets(wb);

    if sheet_idx >= sheets.len() {
        return Err(format!("docs.excel_add_formula: sheet index {sheet_idx} out of range"));
    }

    // Parse cell ref to row/col
    let (row, col) = parse_cell_ref(&cell)
        .ok_or_else(|| format!("docs.excel_add_formula: invalid cell ref '{cell}'"))?;

    if let Value::Struct { fields, .. } = &mut sheets[sheet_idx] {
        // Ensure enough rows exist
        let current_rows = get_rows(fields);
        let needed = row + 1;
        if current_rows.len() < needed {
            for _ in current_rows.len()..needed {
                push_row(fields, Value::Array(vec![]));
            }
        }

        // Set the cell value with a formula marker
        // We store formulas as a struct with type="formula"
        for (k, v) in fields.iter_mut() {
            if k == "rows" {
                if let Value::Array(rows) = v {
                    if row < rows.len() {
                        if let Value::Array(cells) = &mut rows[row] {
                            while cells.len() <= col {
                                cells.push(Value::Nil);
                            }
                            cells[col] = Value::Struct {
                                name: "Formula".to_string(),
                                fields: vec![("formula".to_string(), Value::String(formula.clone()))],
                            };
                        }
                    }
                }
                break;
            }
        }
    }

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_set_cell_format(workbook, sheet_index, row, col, format_struct)` -> updated workbook
fn dispatch_excel_set_cell_format(args: Vec<Value>) -> StdlibResult {
    let sheet_idx = args.get(1).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let row = args.get(2).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let col = args.get(3).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let fmt_val = args.get(4).cloned().unwrap_or(Value::Nil);

    let wb = args.first().ok_or("docs.excel_set_cell_format: missing workbook")?;
    let mut sheets = extract_sheets(wb);

    if sheet_idx >= sheets.len() {
        return Err(format!("docs.excel_set_cell_format: sheet index {sheet_idx} out of range"));
    }

    // Store the format as a struct in cell_formats
    if let Value::Struct { fields, .. } = &mut sheets[sheet_idx] {
        let fmt_entry = Value::Array(vec![
            Value::Int(row as i128),
            Value::Int(col as i128),
            fmt_val,
        ]);
        for (k, v) in fields.iter_mut() {
            if k == "cell_formats" {
                if let Value::Array(fmts) = v {
                    fmts.push(fmt_entry);
                }
                break;
            }
        }
    }

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_set_col_width(workbook, sheet_index, col, width)` -> updated workbook
fn dispatch_excel_set_col_width(args: Vec<Value>) -> StdlibResult {
    let sheet_idx = args.get(1).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let col = args.get(2).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let width = args.get(3).map(|v| match v { Value::Float(f) => *f, Value::Int(i) => *i as f64, _ => v.as_string().parse::<f64>().unwrap_or(10.0) }).unwrap_or(10.0);

    let wb = args.first().ok_or("docs.excel_set_col_width: missing workbook")?;
    let mut sheets = extract_sheets(wb);

    if sheet_idx >= sheets.len() {
        return Err(format!("docs.excel_set_col_width: sheet index {sheet_idx} out of range"));
    }

    if let Value::Struct { fields, .. } = &mut sheets[sheet_idx] {
        let entry = Value::Array(vec![Value::Int(col as i128), Value::Float(width)]);
        for (k, v) in fields.iter_mut() {
            if k == "col_widths" {
                if let Value::Array(widths) = v {
                    widths.push(entry);
                }
                break;
            }
        }
    }

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_set_row_height(workbook, sheet_index, row, height)` -> updated workbook
fn dispatch_excel_set_row_height(args: Vec<Value>) -> StdlibResult {
    let sheet_idx = args.get(1).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let row = args.get(2).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let height = args.get(3).map(|v| match v { Value::Float(f) => *f, Value::Int(i) => *i as f64, _ => v.as_string().parse::<f64>().unwrap_or(15.0) }).unwrap_or(15.0);

    let wb = args.first().ok_or("docs.excel_set_row_height: missing workbook")?;
    let mut sheets = extract_sheets(wb);

    if sheet_idx >= sheets.len() {
        return Err(format!("docs.excel_set_row_height: sheet index {sheet_idx} out of range"));
    }

    if let Value::Struct { fields, .. } = &mut sheets[sheet_idx] {
        let entry = Value::Array(vec![Value::Int(row as i128), Value::Float(height)]);
        for (k, v) in fields.iter_mut() {
            if k == "row_heights" {
                if let Value::Array(heights) = v {
                    heights.push(entry);
                }
                break;
            }
        }
    }

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_freeze_panes(workbook, sheet_index, freeze_row, freeze_col)` -> updated workbook
fn dispatch_excel_freeze_panes(args: Vec<Value>) -> StdlibResult {
    let sheet_idx = args.get(1).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let fr = args.get(2).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let fc = args.get(3).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);

    let wb = args.first().ok_or("docs.excel_freeze_panes: missing workbook")?;
    let mut sheets = extract_sheets(wb);

    if sheet_idx >= sheets.len() {
        return Err(format!("docs.excel_freeze_panes: sheet index {sheet_idx} out of range"));
    }

    if let Value::Struct { fields, .. } = &mut sheets[sheet_idx] {
        for (k, v) in fields.iter_mut() {
            if k == "freeze_row" {
                *v = if fr > 0 { Value::Int(fr as i128) } else { Value::Nil };
            }
            if k == "freeze_col" {
                *v = if fc > 0 { Value::Int(fc as i128) } else { Value::Nil };
            }
        }
    }

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_merge_cells(workbook, sheet_index, start_ref, end_ref)` -> updated workbook
fn dispatch_excel_merge_cells(args: Vec<Value>) -> StdlibResult {
    let sheet_idx = args.get(1).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let start = require_string(&args, 2, "excel_merge_cells")?;
    let end = require_string(&args, 3, "excel_merge_cells")?;

    let wb = args.first().ok_or("docs.excel_merge_cells: missing workbook")?;
    let mut sheets = extract_sheets(wb);

    if sheet_idx >= sheets.len() {
        return Err(format!("docs.excel_merge_cells: sheet index {sheet_idx} out of range"));
    }

    if let Value::Struct { fields, .. } = &mut sheets[sheet_idx] {
        let merge = Value::Array(vec![Value::String(start), Value::String(end)]);
        for (k, v) in fields.iter_mut() {
            if k == "merges" {
                if let Value::Array(merges) = v {
                    merges.push(merge);
                }
                break;
            }
        }
    }

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_auto_filter(workbook, sheet_index, range)` -> updated workbook
fn dispatch_excel_auto_filter(args: Vec<Value>) -> StdlibResult {
    let sheet_idx = args.get(1).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let range = require_string(&args, 2, "excel_auto_filter")?;

    let wb = args.first().ok_or("docs.excel_auto_filter: missing workbook")?;
    let mut sheets = extract_sheets(wb);

    if sheet_idx >= sheets.len() {
        return Err(format!("docs.excel_auto_filter: sheet index {sheet_idx} out of range"));
    }

    if let Value::Struct { fields, .. } = &mut sheets[sheet_idx] {
        for (k, v) in fields.iter_mut() {
            if k == "auto_filter" {
                *v = Value::String(range.clone());
                break;
            }
        }
    }

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_add_hyperlink(workbook, sheet_index, cell_ref, display_text, url)` -> updated workbook
fn dispatch_excel_add_hyperlink(args: Vec<Value>) -> StdlibResult {
    let sheet_idx = args.get(1).map(|v| v.as_string().parse::<usize>().unwrap_or(0)).unwrap_or(0);
    let cell = require_string(&args, 2, "excel_add_hyperlink")?;
    let display = require_string(&args, 3, "excel_add_hyperlink")?;
    let url = require_string(&args, 4, "excel_add_hyperlink")?;

    let wb = args.first().ok_or("docs.excel_add_hyperlink: missing workbook")?;
    let mut sheets = extract_sheets(wb);

    if sheet_idx >= sheets.len() {
        return Err(format!("docs.excel_add_hyperlink: sheet index {sheet_idx} out of range"));
    }

    // Set the cell text and add hyperlink
    let (row, col) = parse_cell_ref(&cell)
        .ok_or_else(|| format!("docs.excel_add_hyperlink: invalid cell ref '{cell}'"))?;

    if let Value::Struct { fields, .. } = &mut sheets[sheet_idx] {
        // Ensure enough rows
        let current_rows_len = get_rows(fields).len();
        if current_rows_len <= row {
            for _ in current_rows_len..=row {
                push_row(fields, Value::Array(vec![]));
            }
        }

        // Set cell text
        for (k, v) in fields.iter_mut() {
            if k == "rows" {
                if let Value::Array(rows) = v {
                    if row < rows.len() {
                        if let Value::Array(cells) = &mut rows[row] {
                            while cells.len() <= col {
                                cells.push(Value::Nil);
                            }
                            cells[col] = Value::String(display.clone());
                        }
                    }
                }
            }
            if k == "hyperlinks" {
                if let Value::Array(links) = v {
                    links.push(Value::Array(vec![
                        Value::String(cell.clone()),
                        Value::String(url.clone()),
                    ]));
                }
            }
        }
    }

    Ok(Value::Struct {
        name: "ExcelWorkbook".to_string(),
        fields: vec![("sheets".to_string(), Value::Array(sheets))],
    })
}

/// `docs.excel_save(workbook, path)` -> Ok or Err
fn dispatch_excel_save(args: Vec<Value>) -> StdlibResult {
    let path = require_string(&args, 1, "excel_save")?;
    let wb = args.first().ok_or("docs.excel_save: missing workbook")?;
    let workbook = value_to_excel_workbook(wb)?;
    workbook.save(&path)?;
    Ok(Value::String(format!("saved to {path}")))
}

/// `docs.excel_to_bytes(workbook)` -> base64 string
fn dispatch_excel_to_bytes(args: Vec<Value>) -> StdlibResult {
    let wb = args.first().ok_or("docs.excel_to_bytes: missing workbook")?;
    let workbook = value_to_excel_workbook(wb)?;
    let bytes = workbook.to_bytes()?;
    Ok(Value::String(b64_encode(&bytes)))
}

// ── Word dispatch functions ──

/// `docs.word_create()` -> WordDocument as a struct
fn dispatch_word_create(_args: Vec<Value>) -> StdlibResult {
    Ok(Value::Struct {
        name: "WordDocument".to_string(),
        fields: vec![
            ("elements".to_string(), Value::Array(vec![])),
            ("page_width".to_string(), Value::Int(12240)),
            ("page_height".to_string(), Value::Int(15840)),
            ("margin_top".to_string(), Value::Int(1440)),
            ("margin_bottom".to_string(), Value::Int(1440)),
            ("margin_left".to_string(), Value::Int(1440)),
            ("margin_right".to_string(), Value::Int(1440)),
            ("header_text".to_string(), Value::Nil),
            ("footer_text".to_string(), Value::Nil),
        ],
    })
}

/// `docs.word_add_heading(doc, text, level)` -> updated doc
fn dispatch_word_add_heading(args: Vec<Value>) -> StdlibResult {
    let text = require_string(&args, 1, "word_add_heading")?;
    let level = args.get(2).map(|v| v.as_string().parse::<u8>().unwrap_or(1)).unwrap_or(1);

    let doc = args.first().ok_or("docs.word_add_heading: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("heading".to_string())),
            ("text".to_string(), Value::String(text)),
            ("level".to_string(), Value::Int(level as i128)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_paragraph(doc, text)` -> updated doc
fn dispatch_word_add_paragraph(args: Vec<Value>) -> StdlibResult {
    let text = require_string(&args, 1, "word_add_paragraph")?;
    let doc = args.first().ok_or("docs.word_add_paragraph: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("paragraph".to_string())),
            ("text".to_string(), Value::String(text)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_bold(doc, text)` -> updated doc
fn dispatch_word_add_bold(args: Vec<Value>) -> StdlibResult {
    let text = require_string(&args, 1, "word_add_bold")?;
    let doc = args.first().ok_or("docs.word_add_bold: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("bold".to_string())),
            ("text".to_string(), Value::String(text)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_italic(doc, text)` -> updated doc
fn dispatch_word_add_italic(args: Vec<Value>) -> StdlibResult {
    let text = require_string(&args, 1, "word_add_italic")?;
    let doc = args.first().ok_or("docs.word_add_italic: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("italic".to_string())),
            ("text".to_string(), Value::String(text)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_underline(doc, text)` -> updated doc
fn dispatch_word_add_underline(args: Vec<Value>) -> StdlibResult {
    let text = require_string(&args, 1, "word_add_underline")?;
    let doc = args.first().ok_or("docs.word_add_underline: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("underline".to_string())),
            ("text".to_string(), Value::String(text)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_strikethrough(doc, text)` -> updated doc
fn dispatch_word_add_strikethrough(args: Vec<Value>) -> StdlibResult {
    let text = require_string(&args, 1, "word_add_strikethrough")?;
    let doc = args.first().ok_or("docs.word_add_strikethrough: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("strikethrough".to_string())),
            ("text".to_string(), Value::String(text)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_superscript(doc, text)` -> updated doc
fn dispatch_word_add_superscript(args: Vec<Value>) -> StdlibResult {
    let text = require_string(&args, 1, "word_add_superscript")?;
    let doc = args.first().ok_or("docs.word_add_superscript: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("superscript".to_string())),
            ("text".to_string(), Value::String(text)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_subscript(doc, text)` -> updated doc
fn dispatch_word_add_subscript(args: Vec<Value>) -> StdlibResult {
    let text = require_string(&args, 1, "word_add_subscript")?;
    let doc = args.first().ok_or("docs.word_add_subscript: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("subscript".to_string())),
            ("text".to_string(), Value::String(text)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_aligned(doc, text, alignment)` -> updated doc
fn dispatch_word_add_aligned(args: Vec<Value>) -> StdlibResult {
    let text = require_string(&args, 1, "word_add_aligned")?;
    let alignment = require_string(&args, 2, "word_add_aligned")?;
    let doc = args.first().ok_or("docs.word_add_aligned: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("aligned".to_string())),
            ("text".to_string(), Value::String(text)),
            ("alignment".to_string(), Value::String(alignment)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_table(doc, headers_array, rows_array)` -> updated doc
fn dispatch_word_add_table(args: Vec<Value>) -> StdlibResult {
    let doc = args.first().ok_or("docs.word_add_table: missing document")?;
    let headers = args.get(1).map(value_to_string_vec).unwrap_or_default();
    let rows = args.get(2).map(value_to_string_vec_vec).unwrap_or_default();

    let mut elements = extract_elements(doc);

    let rows_value = Value::Array(
        rows.into_iter()
            .map(|r| Value::Array(r.into_iter().map(Value::String).collect()))
            .collect(),
    );

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("table".to_string())),
            (
                "headers".to_string(),
                Value::Array(headers.into_iter().map(Value::String).collect()),
            ),
            ("rows".to_string(), rows_value),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_bullet_list(doc, items_array)` -> updated doc
fn dispatch_word_add_bullet_list(args: Vec<Value>) -> StdlibResult {
    let doc = args.first().ok_or("docs.word_add_bullet_list: missing document")?;
    let items = args.get(1).map(value_to_string_vec).unwrap_or_default();
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("bullet_list".to_string())),
            (
                "items".to_string(),
                Value::Array(items.into_iter().map(Value::String).collect()),
            ),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_numbered_list(doc, items_array)` -> updated doc
fn dispatch_word_add_numbered_list(args: Vec<Value>) -> StdlibResult {
    let doc = args.first().ok_or("docs.word_add_numbered_list: missing document")?;
    let items = args.get(1).map(value_to_string_vec).unwrap_or_default();
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("numbered_list".to_string())),
            (
                "items".to_string(),
                Value::Array(items.into_iter().map(Value::String).collect()),
            ),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_page_break(doc)` -> updated doc
fn dispatch_word_add_page_break(args: Vec<Value>) -> StdlibResult {
    let doc = args.first().ok_or("docs.word_add_page_break: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![("type".to_string(), Value::String("page_break".to_string()))],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_link(doc, text, url)` -> updated doc
fn dispatch_word_add_link(args: Vec<Value>) -> StdlibResult {
    let text = require_string(&args, 1, "word_add_link")?;
    let url = require_string(&args, 2, "word_add_link")?;
    let doc = args.first().ok_or("docs.word_add_link: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("link".to_string())),
            ("text".to_string(), Value::String(text)),
            ("url".to_string(), Value::String(url)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_image(doc, base64_data, width_cm, height_cm, alt_text)` -> updated doc
fn dispatch_word_add_image(args: Vec<Value>) -> StdlibResult {
    let data_b64 = require_string(&args, 1, "word_add_image")?;
    let width = args.get(2).map(|v| match v { Value::Float(f) => *f, Value::Int(i) => *i as f64, _ => v.as_string().parse::<f64>().unwrap_or(10.0) }).unwrap_or(10.0);
    let height = args.get(3).map(|v| match v { Value::Float(f) => *f, Value::Int(i) => *i as f64, _ => v.as_string().parse::<f64>().unwrap_or(10.0) }).unwrap_or(10.0);
    let alt = args.get(4).map(|v| v.as_string()).unwrap_or_default();

    let doc = args.first().ok_or("docs.word_add_image: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![
            ("type".to_string(), Value::String("image".to_string())),
            ("data".to_string(), Value::String(data_b64)),
            ("width_cm".to_string(), Value::Float(width)),
            ("height_cm".to_string(), Value::Float(height)),
            ("alt_text".to_string(), Value::String(alt)),
        ],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_add_toc(doc)` -> updated doc
fn dispatch_word_add_toc(args: Vec<Value>) -> StdlibResult {
    let doc = args.first().ok_or("docs.word_add_toc: missing document")?;
    let mut elements = extract_elements(doc);

    elements.push(Value::Struct {
        name: "DocElement".to_string(),
        fields: vec![("type".to_string(), Value::String("toc".to_string()))],
    });

    Ok(rebuild_word_doc(doc, elements))
}

/// `docs.word_set_margins(doc, top, right, bottom, left)` -> updated doc
fn dispatch_word_set_margins(args: Vec<Value>) -> StdlibResult {
    let doc = args.first().ok_or("docs.word_set_margins: missing document")?;
    let top = args.get(1).map(|v| v.as_string().parse::<i128>().unwrap_or(1440)).unwrap_or(1440);
    let right = args.get(2).map(|v| v.as_string().parse::<i128>().unwrap_or(1440)).unwrap_or(1440);
    let bottom = args.get(3).map(|v| v.as_string().parse::<i128>().unwrap_or(1440)).unwrap_or(1440);
    let left = args.get(4).map(|v| v.as_string().parse::<i128>().unwrap_or(1440)).unwrap_or(1440);

    let elements = extract_elements(doc);
    let mut new_doc = rebuild_word_doc(doc, elements);
    if let Value::Struct { fields, .. } = &mut new_doc {
        for (k, v) in fields.iter_mut() {
            match k.as_str() {
                "margin_top" => *v = Value::Int(top),
                "margin_right" => *v = Value::Int(right),
                "margin_bottom" => *v = Value::Int(bottom),
                "margin_left" => *v = Value::Int(left),
                _ => {}
            }
        }
    }
    Ok(new_doc)
}

/// `docs.word_set_page_size(doc, width, height)` -> updated doc
fn dispatch_word_set_page_size(args: Vec<Value>) -> StdlibResult {
    let doc = args.first().ok_or("docs.word_set_page_size: missing document")?;
    let width = args.get(1).map(|v| v.as_string().parse::<i128>().unwrap_or(12240)).unwrap_or(12240);
    let height = args.get(2).map(|v| v.as_string().parse::<i128>().unwrap_or(15840)).unwrap_or(15840);

    let elements = extract_elements(doc);
    let mut new_doc = rebuild_word_doc(doc, elements);
    if let Value::Struct { fields, .. } = &mut new_doc {
        for (k, v) in fields.iter_mut() {
            match k.as_str() {
                "page_width" => *v = Value::Int(width),
                "page_height" => *v = Value::Int(height),
                _ => {}
            }
        }
    }
    Ok(new_doc)
}

/// `docs.word_set_header(doc, text)` -> updated doc
fn dispatch_word_set_header(args: Vec<Value>) -> StdlibResult {
    let doc = args.first().ok_or("docs.word_set_header: missing document")?;
    let text = require_string(&args, 1, "word_set_header")?;

    let elements = extract_elements(doc);
    let mut new_doc = rebuild_word_doc(doc, elements);
    if let Value::Struct { fields, .. } = &mut new_doc {
        for (k, v) in fields.iter_mut() {
            if k == "header_text" {
                *v = Value::String(text.clone());
            }
        }
    }
    Ok(new_doc)
}

/// `docs.word_set_footer(doc, text)` -> updated doc
fn dispatch_word_set_footer(args: Vec<Value>) -> StdlibResult {
    let doc = args.first().ok_or("docs.word_set_footer: missing document")?;
    let text = require_string(&args, 1, "word_set_footer")?;

    let elements = extract_elements(doc);
    let mut new_doc = rebuild_word_doc(doc, elements);
    if let Value::Struct { fields, .. } = &mut new_doc {
        for (k, v) in fields.iter_mut() {
            if k == "footer_text" {
                *v = Value::String(text.clone());
            }
        }
    }
    Ok(new_doc)
}

/// `docs.word_save(doc, path)` -> Ok or Err
fn dispatch_word_save(args: Vec<Value>) -> StdlibResult {
    let path = require_string(&args, 1, "word_save")?;
    let doc_val = args.first().ok_or("docs.word_save: missing document")?;
    let doc = value_to_word_document(doc_val)?;
    doc.save(&path)?;
    Ok(Value::String(format!("saved to {path}")))
}

/// `docs.word_to_bytes(doc)` -> base64 string
fn dispatch_word_to_bytes(args: Vec<Value>) -> StdlibResult {
    let doc_val = args.first().ok_or("docs.word_to_bytes: missing document")?;
    let doc = value_to_word_document(doc_val)?;
    let bytes = doc.to_bytes()?;
    Ok(Value::String(b64_encode(&bytes)))
}

/// `docs.csv_to_excel(csv_string, sheet_name)` -> base64 xlsx bytes
fn dispatch_csv_to_excel(args: Vec<Value>) -> StdlibResult {
    let csv = require_string(&args, 0, "csv_to_excel")?;
    let name = args.get(1).map(|v| v.as_string()).unwrap_or_else(|| "Sheet1".to_string());
    let bytes = create_excel_from_csv(&csv, &name)?;
    Ok(Value::String(b64_encode(&bytes)))
}

/// `docs.json_to_excel(json_array_string, sheet_name)` -> base64 xlsx bytes
fn dispatch_json_to_excel(args: Vec<Value>) -> StdlibResult {
    let json = require_string(&args, 0, "json_to_excel")?;
    let name = args.get(1).map(|v| v.as_string()).unwrap_or_else(|| "Sheet1".to_string());
    let bytes = create_excel_from_json(&json, &name)?;
    Ok(Value::String(b64_encode(&bytes)))
}

/// `docs.excel_report(title, sections)` -> base64 xlsx bytes
fn dispatch_excel_report(args: Vec<Value>) -> StdlibResult {
    let title = require_string(&args, 0, "excel_report")?;
    let sections_val = args.get(1).ok_or("docs.excel_report: missing sections")?;

    let sections: Vec<(String, Vec<Vec<String>>)> = match sections_val {
        Value::Array(items) => {
            items
                .iter()
                .map(|item| match item {
                    Value::Array(pair) if pair.len() >= 2 => {
                        let name = pair[0].as_string();
                        let rows = value_to_string_vec_vec(&pair[1]);
                        (name, rows)
                    }
                    Value::Struct { fields, .. } => {
                        let name = fields
                            .iter()
                            .find(|(k, _)| k == "name" || k == "title")
                            .map(|(_, v)| v.as_string())
                            .unwrap_or_default();
                        let rows = fields
                            .iter()
                            .find(|(k, _)| k == "rows" || k == "data")
                            .map(|(_, v)| value_to_string_vec_vec(v))
                            .unwrap_or_default();
                        (name, rows)
                    }
                    _ => (item.as_string(), vec![]),
                })
                .collect()
        }
        _ => return Err("docs.excel_report: sections must be an array".to_string()),
    };

    let bytes = create_excel_report(&title, &sections)?;
    Ok(Value::String(b64_encode(&bytes)))
}

/// `docs.markdown_to_word(markdown_string)` -> base64 docx bytes
fn dispatch_markdown_to_word(args: Vec<Value>) -> StdlibResult {
    let md = require_string(&args, 0, "markdown_to_word")?;
    let bytes = create_word_from_markdown(&md)?;
    Ok(Value::String(b64_encode(&bytes)))
}

/// `docs.word_report(title, sections)` -> base64 docx bytes
fn dispatch_word_report(args: Vec<Value>) -> StdlibResult {
    let title = require_string(&args, 0, "word_report")?;
    let sections_val = args.get(1).ok_or("docs.word_report: missing sections")?;

    let sections: Vec<(String, String)> = match sections_val {
        Value::Array(items) => {
            items
                .iter()
                .map(|item| match item {
                    Value::Array(pair) if pair.len() >= 2 => {
                        (pair[0].as_string(), pair[1].as_string())
                    }
                    _ => (item.as_string(), String::new()),
                })
                .collect()
        }
        _ => return Err("docs.word_report: sections must be an array".to_string()),
    };

    let bytes = create_word_report(&title, &sections)?;
    Ok(Value::String(b64_encode(&bytes)))
}

// ═══════════════════════════════════════════════════════════════════════════
// Value <-> native type converters
// ═══════════════════════════════════════════════════════════════════════════

/// Extract the `sheets` array from an ExcelWorkbook Value.
fn extract_sheets(val: &Value) -> Vec<Value> {
    if let Value::Struct { fields, .. } = val {
        for (k, v) in fields {
            if k == "sheets" {
                if let Value::Array(items) = v {
                    return items.clone();
                }
            }
        }
    }
    vec![]
}

/// Extract the `elements` array from a WordDocument Value.
fn extract_elements(val: &Value) -> Vec<Value> {
    if let Value::Struct { fields, .. } = val {
        for (k, v) in fields {
            if k == "elements" {
                if let Value::Array(items) = v {
                    return items.clone();
                }
            }
        }
    }
    vec![]
}

/// Rebuild a WordDocument Value with new elements, preserving page settings.
fn rebuild_word_doc(original: &Value, elements: Vec<Value>) -> Value {
    let mut fields = vec![("elements".to_string(), Value::Array(elements))];

    if let Value::Struct { fields: orig_fields, .. } = original {
        for (k, v) in orig_fields {
            if k != "elements" {
                fields.push((k.clone(), v.clone()));
            }
        }
    } else {
        // defaults
        fields.push(("page_width".to_string(), Value::Int(12240)));
        fields.push(("page_height".to_string(), Value::Int(15840)));
        fields.push(("margin_top".to_string(), Value::Int(1440)));
        fields.push(("margin_bottom".to_string(), Value::Int(1440)));
        fields.push(("margin_left".to_string(), Value::Int(1440)));
        fields.push(("margin_right".to_string(), Value::Int(1440)));
        fields.push(("header_text".to_string(), Value::Nil));
        fields.push(("footer_text".to_string(), Value::Nil));
    }

    Value::Struct {
        name: "WordDocument".to_string(),
        fields,
    }
}

/// Get rows from sheet fields (read-only reference for counting).
fn get_rows(fields: &[(String, Value)]) -> Vec<Value> {
    for (k, v) in fields {
        if k == "rows" {
            if let Value::Array(items) = v {
                return items.clone();
            }
        }
    }
    vec![]
}

/// Push a row to the sheet fields.
fn push_row(fields: &mut Vec<(String, Value)>, row: Value) {
    for (k, v) in fields.iter_mut() {
        if k == "rows" {
            if let Value::Array(items) = v {
                items.push(row);
                return;
            }
        }
    }
}

/// Push a header row index to the sheet fields.
fn push_header_row(fields: &mut Vec<(String, Value)>, idx: Value) {
    for (k, v) in fields.iter_mut() {
        if k == "header_rows" {
            if let Value::Array(items) = v {
                items.push(idx);
                return;
            }
        }
    }
}

/// Convert a CellFormat Value struct to a native CellFormat.
fn value_to_cell_format(val: &Value) -> CellFormat {
    let mut fmt = CellFormat::default();
    if let Value::Struct { fields, .. } = val {
        for (k, v) in fields {
            match k.as_str() {
                "bold" => fmt.bold = matches!(v, Value::Bool(true)),
                "font_size" => if let Value::Int(n) = v { fmt.font_size = Some(*n as u16); },
                "font_color" => if let Value::String(s) = v { fmt.font_color = Some(s.clone()); },
                "font_name" => if let Value::String(s) = v { fmt.font_name = Some(s.clone()); },
                "bg_color" => if let Value::String(s) = v { fmt.bg_color = Some(s.clone()); },
                "alignment" => if let Value::String(s) = v { fmt.alignment = Some(s.clone()); },
                "wrap_text" => fmt.wrap_text = matches!(v, Value::Bool(true)),
                "number_format" => if let Value::String(s) = v { fmt.number_format = Some(s.clone()); },
                "border" => if let Value::String(s) = v { fmt.border = Some(s.clone()); },
                _ => {}
            }
        }
    }
    // Also handle Map-based formats
    if let Value::Map(pairs) = val {
        for (k, v) in pairs {
            let key = k.as_string();
            match key.as_str() {
                "bold" => fmt.bold = matches!(v, Value::Bool(true)),
                "font_size" => if let Value::Int(n) = v { fmt.font_size = Some(*n as u16); },
                "font_color" => if let Value::String(s) = v { fmt.font_color = Some(s.clone()); },
                "font_name" => if let Value::String(s) = v { fmt.font_name = Some(s.clone()); },
                "bg_color" => if let Value::String(s) = v { fmt.bg_color = Some(s.clone()); },
                "alignment" => if let Value::String(s) = v { fmt.alignment = Some(s.clone()); },
                "wrap_text" => fmt.wrap_text = matches!(v, Value::Bool(true)),
                "number_format" => if let Value::String(s) = v { fmt.number_format = Some(s.clone()); },
                "border" => if let Value::String(s) = v { fmt.border = Some(s.clone()); },
                _ => {}
            }
        }
    }
    fmt
}

/// Convert a Value-based ExcelWorkbook into a native ExcelWorkbook.
fn value_to_excel_workbook(val: &Value) -> Result<ExcelWorkbook, String> {
    let sheets = extract_sheets(val);
    let mut wb = ExcelWorkbook::new();

    for sheet_val in &sheets {
        if let Value::Struct { fields, .. } = sheet_val {
            let name = fields
                .iter()
                .find(|(k, _)| k == "name")
                .map(|(_, v)| v.as_string())
                .unwrap_or_else(|| "Sheet".to_string());

            let rows_val = fields
                .iter()
                .find(|(k, _)| k == "rows")
                .map(|(_, v)| v.clone())
                .unwrap_or(Value::Array(vec![]));

            let header_rows_val = fields
                .iter()
                .find(|(k, _)| k == "header_rows")
                .map(|(_, v)| v.clone())
                .unwrap_or(Value::Array(vec![]));

            let mut sheet = ExcelSheet::new(&name);

            // Parse header row indices
            if let Value::Array(indices) = &header_rows_val {
                for idx in indices {
                    if let Value::Int(i) = idx {
                        sheet.header_rows.push(*i as usize);
                    }
                }
            }

            // Parse rows
            if let Value::Array(rows) = &rows_val {
                for row in rows {
                    if let Value::Array(cells) = row {
                        let excel_cells: Vec<ExcelCell> = cells
                            .iter()
                            .map(|cell| match cell {
                                Value::Nil => ExcelCell::Empty,
                                Value::Bool(b) => ExcelCell::Bool(*b),
                                Value::Int(n) => ExcelCell::Integer(*n as i64),
                                Value::Float(f) => ExcelCell::Number(*f),
                                Value::String(s) => ExcelCell::Text(s.clone()),
                                Value::Struct { name, fields, .. } if name == "Formula" => {
                                    let formula = fields
                                        .iter()
                                        .find(|(k, _)| k == "formula")
                                        .map(|(_, v)| v.as_string())
                                        .unwrap_or_default();
                                    ExcelCell::Formula(formula)
                                }
                                _ => ExcelCell::Text(cell.as_string()),
                            })
                            .collect();
                        sheet.add_row(excel_cells);
                    }
                }
            }

            // Parse cell_formats
            if let Some((_, fmts_val)) = fields.iter().find(|(k, _)| k == "cell_formats") {
                if let Value::Array(fmts) = fmts_val {
                    for fmt_entry in fmts {
                        if let Value::Array(parts) = fmt_entry {
                            if parts.len() >= 3 {
                                let row = match &parts[0] { Value::Int(n) => *n as usize, _ => 0 };
                                let col = match &parts[1] { Value::Int(n) => *n as usize, _ => 0 };
                                let fmt = value_to_cell_format(&parts[2]);
                                sheet.set_cell_format(row, col, fmt);
                            }
                        }
                    }
                }
            }

            // Parse col_widths
            if let Some((_, cw_val)) = fields.iter().find(|(k, _)| k == "col_widths") {
                if let Value::Array(cws) = cw_val {
                    for cw in cws {
                        if let Value::Array(pair) = cw {
                            if pair.len() >= 2 {
                                let col = match &pair[0] { Value::Int(n) => *n as usize, _ => 0 };
                                let width = match &pair[1] { Value::Float(f) => *f, Value::Int(n) => *n as f64, _ => 10.0 };
                                sheet.col_widths.push((col, width));
                            }
                        }
                    }
                }
            }

            // Parse row_heights
            if let Some((_, rh_val)) = fields.iter().find(|(k, _)| k == "row_heights") {
                if let Value::Array(rhs) = rh_val {
                    for rh in rhs {
                        if let Value::Array(pair) = rh {
                            if pair.len() >= 2 {
                                let row = match &pair[0] { Value::Int(n) => *n as usize, _ => 0 };
                                let height = match &pair[1] { Value::Float(f) => *f, Value::Int(n) => *n as f64, _ => 15.0 };
                                sheet.row_heights.push((row, height));
                            }
                        }
                    }
                }
            }

            // Parse freeze_row/freeze_col
            if let Some((_, fr_val)) = fields.iter().find(|(k, _)| k == "freeze_row") {
                if let Value::Int(n) = fr_val {
                    sheet.freeze_row = Some(*n as usize);
                }
            }
            if let Some((_, fc_val)) = fields.iter().find(|(k, _)| k == "freeze_col") {
                if let Value::Int(n) = fc_val {
                    sheet.freeze_col = Some(*n as usize);
                }
            }

            // Parse merges
            if let Some((_, merges_val)) = fields.iter().find(|(k, _)| k == "merges") {
                if let Value::Array(merges) = merges_val {
                    for merge in merges {
                        if let Value::Array(pair) = merge {
                            if pair.len() >= 2 {
                                sheet.merges.push((pair[0].as_string(), pair[1].as_string()));
                            }
                        }
                    }
                }
            }

            // Parse auto_filter
            if let Some((_, af_val)) = fields.iter().find(|(k, _)| k == "auto_filter") {
                if let Value::String(range) = af_val {
                    sheet.auto_filter = Some(range.clone());
                }
            }

            // Parse hyperlinks
            if let Some((_, hl_val)) = fields.iter().find(|(k, _)| k == "hyperlinks") {
                if let Value::Array(hls) = hl_val {
                    for hl in hls {
                        if let Value::Array(pair) = hl {
                            if pair.len() >= 2 {
                                sheet.hyperlinks.push((pair[0].as_string(), pair[1].as_string()));
                            }
                        }
                    }
                }
            }

            wb.sheets.push(sheet);
        }
    }

    Ok(wb)
}

/// Convert a Value-based WordDocument into a native WordDocument.
fn value_to_word_document(val: &Value) -> Result<WordDocument, String> {
    let elements = extract_elements(val);
    let mut doc = WordDocument::new();

    // Extract page settings
    if let Value::Struct { fields, .. } = val {
        for (k, v) in fields {
            match k.as_str() {
                "page_width" => if let Value::Int(n) = v { doc.page_width = *n as u32; },
                "page_height" => if let Value::Int(n) = v { doc.page_height = *n as u32; },
                "margin_top" => if let Value::Int(n) = v { doc.margin_top = *n as u32; },
                "margin_bottom" => if let Value::Int(n) = v { doc.margin_bottom = *n as u32; },
                "margin_left" => if let Value::Int(n) = v { doc.margin_left = *n as u32; },
                "margin_right" => if let Value::Int(n) = v { doc.margin_right = *n as u32; },
                "header_text" => if let Value::String(s) = v { doc.header_text = Some(s.clone()); },
                "footer_text" => if let Value::String(s) = v { doc.footer_text = Some(s.clone()); },
                _ => {}
            }
        }
    }

    for elem_val in &elements {
        if let Value::Struct { fields, .. } = elem_val {
            let elem_type = fields
                .iter()
                .find(|(k, _)| k == "type")
                .map(|(_, v)| v.as_string())
                .unwrap_or_default();

            let text = fields
                .iter()
                .find(|(k, _)| k == "text")
                .map(|(_, v)| v.as_string())
                .unwrap_or_default();

            match elem_type.as_str() {
                "heading" => {
                    let level = fields
                        .iter()
                        .find(|(k, _)| k == "level")
                        .and_then(|(_, v)| match v {
                            Value::Int(n) => Some(*n as u8),
                            _ => v.as_string().parse::<u8>().ok(),
                        })
                        .unwrap_or(1);
                    doc.add_heading(&text, level);
                }
                "paragraph" => doc.add_paragraph(&text),
                "bold" => doc.add_bold(&text),
                "italic" => doc.add_italic(&text),
                "underline" => doc.add_underline(&text),
                "strikethrough" => doc.add_strikethrough(&text),
                "superscript" => doc.add_superscript(&text),
                "subscript" => doc.add_subscript(&text),
                "aligned" => {
                    let alignment = fields
                        .iter()
                        .find(|(k, _)| k == "alignment")
                        .map(|(_, v)| v.as_string())
                        .unwrap_or_else(|| "left".to_string());
                    doc.add_aligned(&text, &alignment);
                }
                "bullet_list" => {
                    let items = fields
                        .iter()
                        .find(|(k, _)| k == "items")
                        .map(|(_, v)| value_to_string_vec(v))
                        .unwrap_or_default();
                    let refs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
                    doc.add_bullet_list(&refs);
                }
                "numbered_list" => {
                    let items = fields
                        .iter()
                        .find(|(k, _)| k == "items")
                        .map(|(_, v)| value_to_string_vec(v))
                        .unwrap_or_default();
                    let refs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
                    doc.add_numbered_list(&refs);
                }
                "table" => {
                    let headers = fields
                        .iter()
                        .find(|(k, _)| k == "headers")
                        .map(|(_, v)| value_to_string_vec(v))
                        .unwrap_or_default();
                    let rows = fields
                        .iter()
                        .find(|(k, _)| k == "rows")
                        .map(|(_, v)| value_to_string_vec_vec(v))
                        .unwrap_or_default();
                    let header_refs: Vec<&str> = headers.iter().map(|s| s.as_str()).collect();
                    doc.add_table(&header_refs, &rows);
                }
                "page_break" => doc.add_page_break(),
                "horizontal_rule" => doc.add_horizontal_rule(),
                "link" => {
                    let url = fields
                        .iter()
                        .find(|(k, _)| k == "url")
                        .map(|(_, v)| v.as_string())
                        .unwrap_or_default();
                    doc.add_link(&text, &url);
                }
                "image" => {
                    let data_b64 = fields
                        .iter()
                        .find(|(k, _)| k == "data")
                        .map(|(_, v)| v.as_string())
                        .unwrap_or_default();
                    let width = fields
                        .iter()
                        .find(|(k, _)| k == "width_cm")
                        .and_then(|(_, v)| match v {
                            Value::Float(f) => Some(*f),
                            Value::Int(n) => Some(*n as f64),
                            _ => v.as_string().parse::<f64>().ok(),
                        })
                        .unwrap_or(10.0);
                    let height = fields
                        .iter()
                        .find(|(k, _)| k == "height_cm")
                        .and_then(|(_, v)| match v {
                            Value::Float(f) => Some(*f),
                            Value::Int(n) => Some(*n as f64),
                            _ => v.as_string().parse::<f64>().ok(),
                        })
                        .unwrap_or(10.0);
                    let alt = fields
                        .iter()
                        .find(|(k, _)| k == "alt_text")
                        .map(|(_, v)| v.as_string())
                        .unwrap_or_default();
                    // Decode base64 to bytes
                    use base64::Engine;
                    let data = base64::engine::general_purpose::STANDARD
                        .decode(&data_b64)
                        .unwrap_or_default();
                    doc.add_image(data, width, height, &alt);
                }
                "toc" => doc.add_table_of_contents(),
                _ => {} // unknown element type — skip
            }
        }
    }

    Ok(doc)
}

// ═══════════════════════════════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    // ── Column reference tests ──

    #[test]
    fn test_col_ref_single_letters() {
        assert_eq!(col_ref(0), "A");
        assert_eq!(col_ref(1), "B");
        assert_eq!(col_ref(25), "Z");
    }

    #[test]
    fn test_col_ref_double_letters() {
        assert_eq!(col_ref(26), "AA");
        assert_eq!(col_ref(27), "AB");
        assert_eq!(col_ref(51), "AZ");
        assert_eq!(col_ref(52), "BA");
        assert_eq!(col_ref(701), "ZZ");
    }

    #[test]
    fn test_col_ref_triple_letters() {
        assert_eq!(col_ref(702), "AAA");
    }

    #[test]
    fn test_cell_ref() {
        assert_eq!(cell_ref(0, 0), "A1");
        assert_eq!(cell_ref(9, 2), "C10");
        assert_eq!(cell_ref(0, 26), "AA1");
    }

    #[test]
    fn test_parse_cell_ref() {
        assert_eq!(parse_cell_ref("A1"), Some((0, 0)));
        assert_eq!(parse_cell_ref("C10"), Some((9, 2)));
        assert_eq!(parse_cell_ref("AA1"), Some((0, 26)));
        assert_eq!(parse_cell_ref("B3"), Some((2, 1)));
        assert_eq!(parse_cell_ref(""), None);
    }

    // ── Excel tests ──

    #[test]
    fn test_empty_workbook() {
        let wb = ExcelWorkbook::new();
        assert!(wb.sheets.is_empty());
    }

    #[test]
    fn test_add_sheet() {
        let mut wb = ExcelWorkbook::new();
        wb.add_sheet("Sales");
        wb.add_sheet("Inventory");
        assert_eq!(wb.sheets.len(), 2);
        assert_eq!(wb.sheets[0].name, "Sales");
        assert_eq!(wb.sheets[1].name, "Inventory");
    }

    #[test]
    fn test_add_rows() {
        let mut sheet = ExcelSheet::new("Data");
        sheet.add_row(vec![
            ExcelCell::Text("hello".to_string()),
            ExcelCell::Number(3.14),
            ExcelCell::Integer(42),
            ExcelCell::Bool(true),
            ExcelCell::Empty,
        ]);
        assert_eq!(sheet.row_count(), 1);
        assert_eq!(sheet.col_count(), 5);
    }

    #[test]
    fn test_add_header() {
        let mut sheet = ExcelSheet::new("Report");
        sheet.add_header(&["Name", "Value", "Count"]);
        assert_eq!(sheet.row_count(), 1);
        assert_eq!(sheet.col_count(), 3);
        assert!(sheet.header_rows.contains(&0));
    }

    #[test]
    fn test_xlsx_generation() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Test");
        sheet.add_header(&["Name", "Age", "Active"]);
        sheet.add_row(vec![
            ExcelCell::Text("Alice".to_string()),
            ExcelCell::Integer(30),
            ExcelCell::Bool(true),
        ]);
        sheet.add_row(vec![
            ExcelCell::Text("Bob".to_string()),
            ExcelCell::Integer(25),
            ExcelCell::Bool(false),
        ]);

        let bytes = wb.to_bytes().expect("xlsx generation should succeed");
        // Verify it's a valid ZIP (PK header)
        assert!(bytes.len() > 100, "xlsx should have substantial content");
        assert_eq!(&bytes[0..2], b"PK", "xlsx must start with PK (ZIP magic)");

        // Verify we can read it back as a zip
        let reader = Cursor::new(&bytes);
        let archive = zip::ZipArchive::new(reader).expect("should be valid ZIP");
        let expected_files = [
            "[Content_Types].xml",
            "_rels/.rels",
            "xl/workbook.xml",
            "xl/_rels/workbook.xml.rels",
            "xl/styles.xml",
            "xl/sharedStrings.xml",
            "xl/worksheets/sheet1.xml",
        ];
        for name in &expected_files {
            assert!(
                archive.file_names().any(|f| f == *name),
                "xlsx should contain {name}"
            );
        }
    }

    #[test]
    fn test_xlsx_xml_escaping() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Test");
        sheet.add_row(vec![
            ExcelCell::Text("a < b & c > d \"e\" 'f'".to_string()),
        ]);

        let bytes = wb.to_bytes().expect("xlsx with special chars should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        // Read sharedStrings.xml and verify escaping
        let mut ss_content = String::new();
        {
            use std::io::Read;
            let mut file = archive
                .by_name("xl/sharedStrings.xml")
                .expect("sharedStrings.xml must exist");
            file.read_to_string(&mut ss_content).unwrap();
        }
        assert!(ss_content.contains("a &lt; b &amp; c &gt; d &quot;e&quot; &apos;f&apos;"));
    }

    #[test]
    fn test_csv_to_excel() {
        let csv = "Name,Age,Score\nAlice,30,95.5\nBob,25,88.0";
        let bytes = create_excel_from_csv(csv, "Import").expect("csv_to_excel should succeed");
        assert_eq!(&bytes[0..2], b"PK");
    }

    #[test]
    fn test_csv_quoted_fields() {
        let csv = "Name,Description\n\"Smith, John\",\"He said \"\"hello\"\"\"";
        let bytes = create_excel_from_csv(csv, "Quoted").expect("quoted csv should succeed");
        assert_eq!(&bytes[0..2], b"PK");
    }

    #[test]
    fn test_json_to_excel() {
        let json = r#"[
            {"name": "Alice", "age": 30, "active": true},
            {"name": "Bob", "age": 25, "active": false}
        ]"#;
        let bytes =
            create_excel_from_json(json, "People").expect("json_to_excel should succeed");
        assert_eq!(&bytes[0..2], b"PK");
    }

    #[test]
    fn test_json_to_excel_empty_array() {
        let json = "[]";
        let bytes =
            create_excel_from_json(json, "Empty").expect("empty json should succeed");
        assert_eq!(&bytes[0..2], b"PK");
    }

    #[test]
    fn test_excel_report() {
        let sections = vec![
            (
                "Sales".to_string(),
                vec![
                    vec!["Q1".to_string(), "100".to_string()],
                    vec!["Q2".to_string(), "200".to_string()],
                ],
            ),
            (
                "Expenses".to_string(),
                vec![vec!["Rent".to_string(), "500".to_string()]],
            ),
        ];
        let bytes = create_excel_report("Annual Report", &sections)
            .expect("excel_report should succeed");
        assert_eq!(&bytes[0..2], b"PK");
    }

    // ── Excel new feature tests ──

    #[test]
    fn test_excel_formula() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Formulas");
        sheet.add_row(vec![ExcelCell::Integer(10)]);
        sheet.add_row(vec![ExcelCell::Integer(20)]);
        sheet.add_row(vec![ExcelCell::Formula("SUM(A1:A2)".to_string())]);

        let bytes = wb.to_bytes().expect("formula xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut sheet_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/worksheets/sheet1.xml").unwrap();
            file.read_to_string(&mut sheet_content).unwrap();
        }
        assert!(sheet_content.contains("<f>SUM(A1:A2)</f>"), "should contain formula");
        // No cached <v> — Excel recalculates on open (Gap 9 fix)
        assert!(!sheet_content.contains("<v>0</v>"), "should NOT contain cached value — forces Excel to recalculate");
    }

    #[test]
    fn test_excel_add_formula_method() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Test");
        sheet.add_row(vec![ExcelCell::Integer(5)]);
        sheet.add_row(vec![ExcelCell::Integer(15)]);
        sheet.add_formula(2, 0, "SUM(A1:A2)");

        assert_eq!(sheet.row_count(), 3);
        if let ExcelCell::Formula(f) = &sheet.rows[2][0] {
            assert_eq!(f, "SUM(A1:A2)");
        } else {
            panic!("expected Formula cell");
        }
    }

    #[test]
    fn test_excel_set_cell_formula() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Test");
        sheet.add_row(vec![ExcelCell::Integer(1)]);
        sheet.add_row(vec![ExcelCell::Integer(2)]);
        sheet.set_cell_formula("A3", "A1+A2");

        assert_eq!(sheet.row_count(), 3);
        if let ExcelCell::Formula(f) = &sheet.rows[2][0] {
            assert_eq!(f, "A1+A2");
        } else {
            panic!("expected Formula cell");
        }
    }

    #[test]
    fn test_excel_date_cell() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Dates");
        sheet.add_row(vec![ExcelCell::Date("2024-01-15".to_string())]);

        let bytes = wb.to_bytes().expect("date xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut sheet_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/worksheets/sheet1.xml").unwrap();
            file.read_to_string(&mut sheet_content).unwrap();
        }
        // Should contain a numeric value (serial date) not a text value
        assert!(sheet_content.contains("<v>"), "should contain a value element");
        // The date style should reference numFmtId=14
        let mut styles_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/styles.xml").unwrap();
            file.read_to_string(&mut styles_content).unwrap();
        }
        assert!(styles_content.contains("numFmtId=\"14\""), "should have date number format");
    }

    #[test]
    fn test_excel_hyperlink() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Links");
        sheet.add_row(vec![ExcelCell::Hyperlink(
            "Click here".to_string(),
            "https://example.com".to_string(),
        )]);

        let bytes = wb.to_bytes().expect("hyperlink xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut sheet_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/worksheets/sheet1.xml").unwrap();
            file.read_to_string(&mut sheet_content).unwrap();
        }
        assert!(sheet_content.contains("<hyperlinks>"), "should contain hyperlinks section");
    }

    #[test]
    fn test_excel_merge_cells() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Merge");
        sheet.add_row(vec![
            ExcelCell::Text("Merged Title".to_string()),
            ExcelCell::Empty,
            ExcelCell::Empty,
        ]);
        sheet.merges.push(("A1".to_string(), "C1".to_string()));

        let bytes = wb.to_bytes().expect("merge xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut sheet_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/worksheets/sheet1.xml").unwrap();
            file.read_to_string(&mut sheet_content).unwrap();
        }
        assert!(sheet_content.contains("<mergeCells"), "should contain mergeCells");
        assert!(sheet_content.contains("A1:C1"), "should contain merge range");
    }

    #[test]
    fn test_excel_auto_filter() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Filter");
        sheet.add_header(&["Name", "Age"]);
        sheet.add_row(vec![ExcelCell::Text("Alice".to_string()), ExcelCell::Integer(30)]);
        sheet.auto_filter = Some("A1:B2".to_string());

        let bytes = wb.to_bytes().expect("autofilter xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut sheet_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/worksheets/sheet1.xml").unwrap();
            file.read_to_string(&mut sheet_content).unwrap();
        }
        assert!(sheet_content.contains("<autoFilter ref=\"A1:B2\"/>"), "should contain autoFilter");
    }

    #[test]
    fn test_excel_freeze_panes() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Freeze");
        sheet.add_header(&["Col1", "Col2"]);
        sheet.add_row(vec![ExcelCell::Integer(1), ExcelCell::Integer(2)]);
        sheet.freeze_row = Some(1);

        let bytes = wb.to_bytes().expect("freeze panes xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut sheet_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/worksheets/sheet1.xml").unwrap();
            file.read_to_string(&mut sheet_content).unwrap();
        }
        assert!(sheet_content.contains("<pane"), "should contain pane element");
        assert!(sheet_content.contains("frozen"), "should have frozen state");
    }

    #[test]
    fn test_excel_col_width_row_height() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Sizing");
        sheet.add_row(vec![ExcelCell::Text("Wide column".to_string())]);
        sheet.col_widths.push((0, 25.0));
        sheet.row_heights.push((0, 30.0));

        let bytes = wb.to_bytes().expect("sizing xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut sheet_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/worksheets/sheet1.xml").unwrap();
            file.read_to_string(&mut sheet_content).unwrap();
        }
        assert!(sheet_content.contains("<cols>"), "should contain cols element");
        assert!(sheet_content.contains("width=\"25.00\""), "should have column width");
        assert!(sheet_content.contains("ht=\"30.00\""), "should have row height");
        assert!(sheet_content.contains("customHeight=\"1\""), "should have customHeight");
    }

    #[test]
    fn test_excel_cell_format() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Formatted");
        sheet.add_row(vec![ExcelCell::Text("Red bold".to_string())]);
        sheet.set_cell_format(0, 0, CellFormat {
            bold: true,
            font_color: Some("FF0000".to_string()),
            font_size: Some(14),
            ..Default::default()
        });

        let bytes = wb.to_bytes().expect("formatted xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut styles_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/styles.xml").unwrap();
            file.read_to_string(&mut styles_content).unwrap();
        }
        assert!(styles_content.contains("<b/>"), "should have bold in font");
        assert!(styles_content.contains("FFFF0000"), "should have red font color");
        assert!(styles_content.contains("val=\"14\""), "should have font size 14");
    }

    #[test]
    fn test_excel_number_format() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("NumFmt");
        sheet.add_row(vec![ExcelCell::Number(1234.56)]);
        sheet.set_cell_format(0, 0, CellFormat {
            number_format: Some("$#,##0.00".to_string()),
            ..Default::default()
        });

        let bytes = wb.to_bytes().expect("numfmt xlsx should succeed");
        assert_eq!(&bytes[0..2], b"PK");
    }

    #[test]
    fn test_excel_border() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Borders");
        sheet.add_row(vec![ExcelCell::Text("Bordered".to_string())]);
        sheet.set_cell_format(0, 0, CellFormat {
            border: Some("thin".to_string()),
            ..Default::default()
        });

        let bytes = wb.to_bytes().expect("border xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut styles_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/styles.xml").unwrap();
            file.read_to_string(&mut styles_content).unwrap();
        }
        assert!(styles_content.contains("style=\"thin\""), "should have thin border style");
    }

    #[test]
    fn test_excel_bg_color() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("BgColor");
        sheet.add_row(vec![ExcelCell::Text("Yellow bg".to_string())]);
        sheet.set_cell_format(0, 0, CellFormat {
            bg_color: Some("FFFF00".to_string()),
            ..Default::default()
        });

        let bytes = wb.to_bytes().expect("bgcolor xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut styles_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/styles.xml").unwrap();
            file.read_to_string(&mut styles_content).unwrap();
        }
        assert!(styles_content.contains("FFFFFF00"), "should have yellow fill color");
    }

    #[test]
    fn test_excel_alignment_wrap() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Align");
        sheet.add_row(vec![ExcelCell::Text("Centered".to_string())]);
        sheet.set_cell_format(0, 0, CellFormat {
            alignment: Some("center".to_string()),
            wrap_text: true,
            ..Default::default()
        });

        let bytes = wb.to_bytes().expect("alignment xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut styles_content = String::new();
        {
            use std::io::Read;
            let mut file = archive.by_name("xl/styles.xml").unwrap();
            file.read_to_string(&mut styles_content).unwrap();
        }
        assert!(styles_content.contains("horizontal=\"center\""), "should have center alignment");
        assert!(styles_content.contains("wrapText=\"1\""), "should have wrap text");
    }

    // ── Word tests ──

    #[test]
    fn test_empty_word_document() {
        let doc = WordDocument::new();
        assert!(doc.elements.is_empty());
    }

    #[test]
    fn test_word_add_elements() {
        let mut doc = WordDocument::new();
        doc.add_heading("Title", 1);
        doc.add_paragraph("Some text");
        doc.add_bold("Bold text");
        doc.add_italic("Italic text");
        doc.add_bullet_list(&["item 1", "item 2"]);
        doc.add_numbered_list(&["first", "second"]);
        doc.add_page_break();
        doc.add_horizontal_rule();
        assert_eq!(doc.elements.len(), 8);
    }

    #[test]
    fn test_word_add_table() {
        let mut doc = WordDocument::new();
        doc.add_table(
            &["Header A", "Header B"],
            &[
                vec!["r1c1".to_string(), "r1c2".to_string()],
                vec!["r2c1".to_string(), "r2c2".to_string()],
            ],
        );
        assert_eq!(doc.elements.len(), 1);
        if let DocElement::Table(ref t) = doc.elements[0] {
            assert_eq!(t.headers.len(), 2);
            assert_eq!(t.rows.len(), 2);
        } else {
            panic!("expected Table element");
        }
    }

    #[test]
    fn test_docx_generation() {
        let mut doc = WordDocument::new();
        doc.add_heading("Test Document", 1);
        doc.add_paragraph("This is a paragraph.");
        doc.add_bold("Bold text here.");
        doc.add_table(
            &["Col1", "Col2"],
            &[vec!["a".to_string(), "b".to_string()]],
        );
        doc.add_bullet_list(&["bullet one", "bullet two"]);

        let bytes = doc.to_bytes().expect("docx generation should succeed");
        assert!(bytes.len() > 100, "docx should have substantial content");
        assert_eq!(&bytes[0..2], b"PK", "docx must start with PK (ZIP magic)");

        // Verify ZIP structure
        let reader = Cursor::new(&bytes);
        let archive = zip::ZipArchive::new(reader).expect("should be valid ZIP");
        let expected_files = [
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "word/styles.xml",
            "word/numbering.xml",
        ];
        for name in &expected_files {
            assert!(
                archive.file_names().any(|f| f == *name),
                "docx should contain {name}"
            );
        }
    }

    #[test]
    fn test_docx_xml_escaping() {
        let mut doc = WordDocument::new();
        doc.add_paragraph("5 < 10 & 20 > 15 \"quoted\" 'apos'");

        let bytes = doc.to_bytes().expect("docx with special chars should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut doc_content = String::new();
        {
            use std::io::Read;
            let mut file = archive
                .by_name("word/document.xml")
                .expect("document.xml must exist");
            file.read_to_string(&mut doc_content).unwrap();
        }
        assert!(doc_content.contains("5 &lt; 10 &amp; 20 &gt; 15 &quot;quoted&quot; &apos;apos&apos;"));
    }

    #[test]
    fn test_word_report() {
        let sections = vec![
            ("Introduction".to_string(), "This is the intro.".to_string()),
            ("Conclusion".to_string(), "This is the conclusion.".to_string()),
        ];
        let bytes = create_word_report("My Report", &sections)
            .expect("word_report should succeed");
        assert_eq!(&bytes[0..2], b"PK");
    }

    #[test]
    fn test_markdown_to_word() {
        let md = "# Main Title\n\n\
                  ## Section One\n\n\
                  This is a paragraph.\n\n\
                  **Bold statement**\n\n\
                  *Italic note*\n\n\
                  - bullet one\n\
                  - bullet two\n\n\
                  1. first\n\
                  2. second\n\n\
                  ---\n\n\
                  Another paragraph.";
        let bytes = create_word_from_markdown(md).expect("markdown_to_word should succeed");
        assert_eq!(&bytes[0..2], b"PK");

        // Verify the content has the expected elements
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut doc_content = String::new();
        {
            use std::io::Read;
            let mut file = archive
                .by_name("word/document.xml")
                .expect("document.xml must exist");
            file.read_to_string(&mut doc_content).unwrap();
        }
        assert!(doc_content.contains("Heading1"), "should have Heading1 style");
        assert!(doc_content.contains("Heading2"), "should have Heading2 style");
        assert!(doc_content.contains("Main Title"), "should have title text");
        assert!(doc_content.contains("<w:b/>"), "should have bold runs");
        assert!(doc_content.contains("<w:i/>"), "should have italic runs");
        assert!(doc_content.contains("numId"), "should have list numbering");
    }

    #[test]
    fn test_xlsx_multiple_sheets() {
        let mut wb = ExcelWorkbook::new();
        let s1 = wb.add_sheet("Sheet1");
        s1.add_row(vec![ExcelCell::Text("a".to_string())]);
        let s2 = wb.add_sheet("Sheet2");
        s2.add_row(vec![ExcelCell::Integer(42)]);
        let s3 = wb.add_sheet("Sheet3");
        s3.add_row(vec![ExcelCell::Number(3.14)]);

        let bytes = wb.to_bytes().expect("multi-sheet xlsx should succeed");
        let reader = Cursor::new(&bytes);
        let archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        for i in 1..=3 {
            let name = format!("xl/worksheets/sheet{i}.xml");
            assert!(
                archive.file_names().any(|f| f == name),
                "should contain {name}"
            );
        }
    }

    #[test]
    fn test_xlsx_shared_strings_dedup() {
        let mut wb = ExcelWorkbook::new();
        let sheet = wb.add_sheet("Test");
        // Add the same string multiple times
        sheet.add_row(vec![
            ExcelCell::Text("hello".to_string()),
            ExcelCell::Text("world".to_string()),
            ExcelCell::Text("hello".to_string()), // duplicate
        ]);

        let bytes = wb.to_bytes().expect("dedup test should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        let mut ss_content = String::new();
        {
            use std::io::Read;
            let mut file = archive
                .by_name("xl/sharedStrings.xml")
                .expect("sharedStrings.xml must exist");
            file.read_to_string(&mut ss_content).unwrap();
        }
        // "hello" should appear only once as <si><t>hello</t></si>
        let count = ss_content.matches("<si><t>hello</t></si>").count();
        assert_eq!(count, 1, "shared strings should deduplicate 'hello'");
    }

    // ── Word new feature tests ──

    #[test]
    fn test_word_underline() {
        let mut doc = WordDocument::new();
        doc.add_underline("Underlined text");

        let bytes = doc.to_bytes().expect("underline docx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("<w:u w:val=\"single\"/>"), "should have underline");
        assert!(content.contains("Underlined text"), "should have text");
    }

    #[test]
    fn test_word_strikethrough() {
        let mut doc = WordDocument::new();
        doc.add_strikethrough("Struck text");

        let bytes = doc.to_bytes().expect("strikethrough docx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("<w:strike/>"), "should have strikethrough");
    }

    #[test]
    fn test_word_superscript_subscript() {
        let mut doc = WordDocument::new();
        doc.add_superscript("sup");
        doc.add_subscript("sub");

        let bytes = doc.to_bytes().expect("super/subscript docx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("vertAlign w:val=\"superscript\""), "should have superscript");
        assert!(content.contains("vertAlign w:val=\"subscript\""), "should have subscript");
    }

    #[test]
    fn test_word_aligned() {
        let mut doc = WordDocument::new();
        doc.add_aligned("Centered text", "center");
        doc.add_aligned("Right text", "right");
        doc.add_aligned("Justified text", "justify");

        let bytes = doc.to_bytes().expect("aligned docx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("w:jc w:val=\"center\""), "should have center alignment");
        assert!(content.contains("w:jc w:val=\"right\""), "should have right alignment");
        assert!(content.contains("w:jc w:val=\"both\""), "should have justify alignment (both)");
    }

    #[test]
    fn test_word_page_margins() {
        let mut doc = WordDocument::new();
        doc.margin_top = 720;
        doc.margin_bottom = 720;
        doc.margin_left = 1080;
        doc.margin_right = 1080;
        doc.add_paragraph("Custom margins");

        let bytes = doc.to_bytes().expect("margins docx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("w:top=\"720\""), "should have top margin 720");
        assert!(content.contains("w:bottom=\"720\""), "should have bottom margin 720");
        assert!(content.contains("w:left=\"1080\""), "should have left margin 1080");
    }

    #[test]
    fn test_word_page_size() {
        let mut doc = WordDocument::new();
        doc.page_width = 15840;  // 11 inches (landscape)
        doc.page_height = 12240; // 8.5 inches
        doc.add_paragraph("Landscape page");

        let bytes = doc.to_bytes().expect("page size docx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("w:w=\"15840\""), "should have page width 15840");
        assert!(content.contains("w:h=\"12240\""), "should have page height 12240");
    }

    #[test]
    fn test_word_header_footer() {
        let mut doc = WordDocument::new();
        doc.header_text = Some("My Document Header".to_string());
        doc.footer_text = Some("My Document Footer".to_string());
        doc.add_paragraph("Body content");

        let bytes = doc.to_bytes().expect("header/footer docx should succeed");
        let reader = Cursor::new(&bytes);
        let archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        assert!(archive.file_names().any(|f| f == "word/header1.xml"), "should have header file");
        assert!(archive.file_names().any(|f| f == "word/footer1.xml"), "should have footer file");

        // Read header
        let reader2 = Cursor::new(&bytes);
        let mut archive2 = zip::ZipArchive::new(reader2).unwrap();
        let mut header_content = String::new();
        {
            use std::io::Read;
            let mut f = archive2.by_name("word/header1.xml").unwrap();
            f.read_to_string(&mut header_content).unwrap();
        }
        assert!(header_content.contains("My Document Header"), "header should contain text");

        let reader3 = Cursor::new(&bytes);
        let mut archive3 = zip::ZipArchive::new(reader3).unwrap();
        let mut footer_content = String::new();
        {
            use std::io::Read;
            let mut f = archive3.by_name("word/footer1.xml").unwrap();
            f.read_to_string(&mut footer_content).unwrap();
        }
        assert!(footer_content.contains("My Document Footer"), "footer should contain text");
        assert!(footer_content.contains("PAGE"), "footer should contain page number field");
    }

    #[test]
    fn test_word_link() {
        let mut doc = WordDocument::new();
        doc.add_link("Visit Example", "https://example.com");

        let bytes = doc.to_bytes().expect("link docx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("hyperlink"), "should contain hyperlink element");
        assert!(content.contains("Visit Example"), "should contain display text");

        let reader2 = Cursor::new(&bytes);
        let mut archive2 = zip::ZipArchive::new(reader2).unwrap();
        let mut rels_content = String::new();
        {
            use std::io::Read;
            let mut f = archive2.by_name("word/_rels/document.xml.rels").unwrap();
            f.read_to_string(&mut rels_content).unwrap();
        }
        assert!(rels_content.contains("https://example.com"), "rels should contain URL");
    }

    #[test]
    fn test_word_image() {
        let mut doc = WordDocument::new();
        // Create a minimal 1x1 PNG
        let png_data: Vec<u8> = vec![
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, // PNG magic
            0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, // IHDR chunk
            0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
            0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
            0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41,
            0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
            0x00, 0x00, 0x02, 0x00, 0x01, 0xE2, 0x21, 0xBC,
            0x33, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
            0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        doc.add_image(png_data, 5.0, 3.0, "Test image");

        let bytes = doc.to_bytes().expect("image docx should succeed");
        let reader = Cursor::new(&bytes);
        let archive = zip::ZipArchive::new(reader).expect("valid ZIP");

        assert!(archive.file_names().any(|f| f == "word/media/image1.png"), "should have image file");

        let reader2 = Cursor::new(&bytes);
        let mut archive2 = zip::ZipArchive::new(reader2).unwrap();
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive2.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("w:drawing"), "should contain drawing element");
        assert!(content.contains("a:blip"), "should contain blip (image reference)");
        assert!(content.contains("Test image"), "should contain alt text");
    }

    #[test]
    fn test_word_toc() {
        let mut doc = WordDocument::new();
        doc.add_table_of_contents();
        doc.add_heading("Chapter 1", 1);
        doc.add_paragraph("Content here.");

        let bytes = doc.to_bytes().expect("toc docx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("TOC"), "should contain TOC field code");
    }

    #[test]
    fn test_word_nested_bullet_list() {
        let mut doc = WordDocument::new();
        doc.add_nested_bullet_list(&[
            (0, "Top level".to_string()),
            (1, "Sub item".to_string()),
            (2, "Sub-sub item".to_string()),
            (0, "Back to top".to_string()),
        ]);

        let bytes = doc.to_bytes().expect("nested bullet docx should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("w:ilvl w:val=\"0\""), "should have level 0");
        assert!(content.contains("w:ilvl w:val=\"1\""), "should have level 1");
        assert!(content.contains("w:ilvl w:val=\"2\""), "should have level 2");
    }

    #[test]
    fn test_markdown_strikethrough_underline_link() {
        let md = "~~struck~~\n\n__underlined__\n\n[Google](https://google.com)";
        let bytes = create_word_from_markdown(md).expect("markdown extras should succeed");
        let reader = Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(reader).expect("valid ZIP");
        let mut content = String::new();
        {
            use std::io::Read;
            let mut f = archive.by_name("word/document.xml").unwrap();
            f.read_to_string(&mut content).unwrap();
        }
        assert!(content.contains("<w:strike/>"), "should have strikethrough from markdown");
        assert!(content.contains("<w:u w:val=\"single\"/>"), "should have underline from markdown");
        assert!(content.contains("hyperlink"), "should have hyperlink from markdown");
    }

    // ── Dispatch tests ──

    #[test]
    fn test_dispatch_unknown_returns_none() {
        let result = dispatch("unknown_function", vec![]);
        assert!(result.is_none());
    }

    #[test]
    fn test_dispatch_excel_create() {
        let result = dispatch("excel_create", vec![]);
        assert!(result.is_some());
        let val = result.unwrap().expect("excel_create should succeed");
        if let Value::Struct { name, .. } = val {
            assert_eq!(name, "ExcelWorkbook");
        } else {
            panic!("expected Struct");
        }
    }

    #[test]
    fn test_dispatch_word_create() {
        let result = dispatch("word_create", vec![]);
        assert!(result.is_some());
        let val = result.unwrap().expect("word_create should succeed");
        if let Value::Struct { name, .. } = val {
            assert_eq!(name, "WordDocument");
        } else {
            panic!("expected Struct");
        }
    }

    #[test]
    fn test_dispatch_csv_to_excel() {
        let csv = "a,b,c\n1,2,3";
        let result = dispatch("csv_to_excel", vec![Value::String(csv.to_string())]);
        assert!(result.is_some());
        let val = result.unwrap().expect("csv_to_excel should succeed");
        if let Value::String(b64) = val {
            assert!(!b64.is_empty(), "should return non-empty base64");
        } else {
            panic!("expected String");
        }
    }

    #[test]
    fn test_dispatch_json_to_excel() {
        let json = r#"[{"x": 1}]"#;
        let result = dispatch(
            "json_to_excel",
            vec![
                Value::String(json.to_string()),
                Value::String("Data".to_string()),
            ],
        );
        assert!(result.is_some());
        assert!(result.unwrap().is_ok());
    }

    #[test]
    fn test_dispatch_markdown_to_word() {
        let md = "# Hello\n\nWorld";
        let result = dispatch("markdown_to_word", vec![Value::String(md.to_string())]);
        assert!(result.is_some());
        assert!(result.unwrap().is_ok());
    }

    #[test]
    fn test_dispatch_excel_formula() {
        // Create workbook, add sheet, then add formula
        let wb = dispatch("excel_create", vec![]).unwrap().unwrap();
        let wb = dispatch("excel_add_sheet", vec![wb, Value::String("Test".to_string())]).unwrap().unwrap();
        let wb = dispatch("excel_add_row", vec![
            wb,
            Value::String("0".to_string()),
            Value::Array(vec![Value::Int(10)]),
        ]).unwrap().unwrap();
        let wb = dispatch("excel_add_formula", vec![
            wb,
            Value::String("0".to_string()),
            Value::String("A2".to_string()),
            Value::String("A1*2".to_string()),
        ]).unwrap().unwrap();

        // Save should work
        let result = dispatch("excel_to_bytes", vec![wb]);
        assert!(result.is_some());
        assert!(result.unwrap().is_ok());
    }

    #[test]
    fn test_dispatch_word_new_features() {
        let doc = dispatch("word_create", vec![]).unwrap().unwrap();
        let doc = dispatch("word_add_underline", vec![doc, Value::String("test".to_string())]).unwrap().unwrap();
        let doc = dispatch("word_add_strikethrough", vec![doc, Value::String("test".to_string())]).unwrap().unwrap();
        let doc = dispatch("word_add_superscript", vec![doc, Value::String("2".to_string())]).unwrap().unwrap();
        let doc = dispatch("word_add_subscript", vec![doc, Value::String("i".to_string())]).unwrap().unwrap();
        let doc = dispatch("word_add_aligned", vec![doc, Value::String("centered".to_string()), Value::String("center".to_string())]).unwrap().unwrap();
        let doc = dispatch("word_add_link", vec![doc, Value::String("Link".to_string()), Value::String("https://example.com".to_string())]).unwrap().unwrap();
        let doc = dispatch("word_add_toc", vec![doc]).unwrap().unwrap();
        let doc = dispatch("word_set_header", vec![doc, Value::String("Header".to_string())]).unwrap().unwrap();
        let doc = dispatch("word_set_footer", vec![doc, Value::String("Footer".to_string())]).unwrap().unwrap();
        let doc = dispatch("word_set_margins", vec![doc, Value::Int(720), Value::Int(720), Value::Int(720), Value::Int(720)]).unwrap().unwrap();
        let doc = dispatch("word_set_page_size", vec![doc, Value::Int(15840), Value::Int(12240)]).unwrap().unwrap();

        let result = dispatch("word_to_bytes", vec![doc]);
        assert!(result.is_some());
        assert!(result.unwrap().is_ok());
    }

    // ── XML escape tests ──

    #[test]
    fn test_xml_escape() {
        assert_eq!(xml_escape("hello"), "hello");
        assert_eq!(xml_escape("<>&\"'"), "&lt;&gt;&amp;&quot;&apos;");
        assert_eq!(xml_escape("a & b"), "a &amp; b");
        assert_eq!(xml_escape(""), "");
    }

    // ── Date serial tests ──

    #[test]
    fn test_date_to_serial() {
        // 2024-01-01 should be a positive number > 45000
        let serial = date_to_serial("2024-01-01");
        assert!(serial > 45000, "2024-01-01 serial should be > 45000, got {serial}");
        // 1900-01-01 should be 1 (plus the Lotus bug offset)
        let serial1 = date_to_serial("1900-01-01");
        assert_eq!(serial1, 1, "1900-01-01 should be serial 1");
    }
}
