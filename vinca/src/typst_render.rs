use typst::diag::FileError;
use typst::foundations::{Bytes, Datetime};
use typst::layout::PagedDocument;
use typst::syntax::Source;
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::fonts::{FontSearcher, FontSlot};

pub struct TypstPngRenderer {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<FontSlot>,
}

#[derive(Clone)]
pub struct RenderedTypst {
    pub svg_bytes: Vec<u8>,
}

pub enum TypstPreview {
    Empty,
    Invalid(String),
    Rendered(RenderedTypst),
}

struct SnippetWorld<'a> {
    source: Source,
    library: &'a LazyHash<Library>,
    book: &'a LazyHash<FontBook>,
    fonts: &'a [FontSlot],
}

impl World for SnippetWorld<'_> {
    fn library(&self) -> &LazyHash<Library> {
        self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.book
    }

    fn main(&self) -> typst::syntax::FileId {
        self.source.id()
    }

    fn source(&self, id: typst::syntax::FileId) -> Result<Source, FileError> {
        if id == self.source.id() {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotFound(id.vpath().as_rooted_path().into()))
        }
    }

    fn file(&self, id: typst::syntax::FileId) -> Result<Bytes, FileError> {
        Err(FileError::NotFound(id.vpath().as_rooted_path().into()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).and_then(FontSlot::get)
    }

    fn today(&self, _offset: Option<i64>) -> Option<Datetime> {
        None
    }
}

pub fn default_typst_renderer() -> TypstPngRenderer {
    let fonts = FontSearcher::new().include_system_fonts(true).search();
    TypstPngRenderer {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(fonts.book),
        fonts: fonts.fonts,
    }
}

impl TypstPngRenderer {
    pub fn render_preview(&self, source: &str) -> TypstPreview {
        let trimmed = source.trim();
        if trimmed.is_empty() {
            return TypstPreview::Empty;
        }

        let wrapped = format!(
            "#set page(width: auto, height: auto, margin: 4pt)\n{}",
            trimmed
        );
        let source = Source::detached(wrapped);
        let world = SnippetWorld {
            source,
            library: &self.library,
            book: &self.book,
            fonts: &self.fonts,
        };

        let compiled = typst::compile::<PagedDocument>(&world);
        let document = match compiled.output {
            Ok(document) => document,
            Err(diagnostics) => return TypstPreview::Invalid(format_diagnostics(&diagnostics)),
        };
        let page = document.pages.first().expect("typst document must have a page");
        let svg = typst_svg::svg(page);

        TypstPreview::Rendered(RenderedTypst {
            svg_bytes: svg.into_bytes(),
        })
    }
}

fn format_diagnostics(diagnostics: &[typst::diag::SourceDiagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| {
            if diagnostic.hints.is_empty() {
                diagnostic.message.to_string()
            } else {
                format!(
                    "{} ({})",
                    diagnostic.message,
                    diagnostic.hints.join("; ")
                )
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::{TypstPreview, default_typst_renderer};

    #[test]
    fn typst_snippet_renders_to_svg() {
        let renderer = default_typst_renderer();
        match renderer.render_preview("$x^2 + y^2$") {
            TypstPreview::Rendered(rendered) => {
                assert!(!rendered.svg_bytes.is_empty());
                assert!(std::str::from_utf8(&rendered.svg_bytes)
                    .unwrap()
                    .starts_with("<svg"));
            }
            TypstPreview::Empty => panic!("expected rendered typst preview"),
            TypstPreview::Invalid(message) => panic!("typst render failed: {message}"),
        }
    }
}
