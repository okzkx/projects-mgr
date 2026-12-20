//! 可复用富格式预览公共组件（Markdown / CSV-TSV / 图片与 SVG），供文件专题与步骤 4 文档阅读器共同复用。

pub mod csv_view;
pub mod image_view;
pub mod markdown_view;

pub use csv_view::{DEFAULT_CSV_ROW_LIMIT, ParsedCsvTable, parse_csv_table, render_csv_preview};
pub use image_view::render_image_preview;
pub use markdown_view::{
    MdBlock, MdTocEntry, ParsedMarkdown, parse_markdown_document, render_markdown_document,
    resolve_doc_relative_path,
};
