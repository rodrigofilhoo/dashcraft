//! New-report lifecycle (REIMPLEMENTED) following the order recovered from
//! AppReportFlow.CreateNewReport (IL token 0x06000553) and CreateEmptyDatabase (0x06000551).
//!
//! Incorporates `Open BI/spec 1/app/src/mechanics/doc.rs` verbatim.

pub const DEFAULT_BASE_THEME: &str = "CY26SU08";
pub const DEFAULT_REPORT_VERSION: &str = "5.76";
pub const DEFAULT_PAGE_W: f32 = 1280.0;
pub const DEFAULT_PAGE_H: f32 = 720.0;
pub const OPEN_ERROR: &str = "Error when opening new report.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    ReportObjectCreated,
    ReportManagerInitialized,
    QnaSessionInitialized,
    WaitingForModelEngine,
    DelayingModel,
    EmptyModelAttached,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NewDocOptions {
    /// Host setting "delay Analysis Services database load".
    pub delay_model_load: bool,
    /// Milliseconds to wait before creating the empty model (only used when > 0).
    pub delay_ms: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub name: String,
    pub theme: &'static str,
    pub pages: Vec<(String, f32, f32)>,
    pub has_model: bool,
    pub dirty: bool,
    pub log: Vec<Step>,
}

/// Runs the recovered sequence. With delayed loading the report shell exists before the model;
/// otherwise the model comes up while the report is opened.
#[must_use]
pub fn new_report(opts: &NewDocOptions, untitled_index: u32) -> Document {
    let mut d = Document {
        name: if untitled_index == 0 {
            "Untitled".into()
        } else {
            format!("Untitled ({untitled_index})")
        },
        theme: DEFAULT_BASE_THEME,
        pages: vec![("Page 1".into(), DEFAULT_PAGE_W, DEFAULT_PAGE_H)],
        has_model: false,
        dirty: false,
        log: vec![Step::ReportObjectCreated],
    };
    if !opts.delay_model_load {
        attach_model(&mut d, opts);
    }
    d.log.push(Step::ReportManagerInitialized);
    d.log.push(Step::QnaSessionInitialized);
    if opts.delay_model_load {
        attach_model(&mut d, opts);
    }
    d
}

fn attach_model(d: &mut Document, opts: &NewDocOptions) {
    d.log.push(Step::WaitingForModelEngine);
    if opts.delay_ms > 0 {
        d.log.push(Step::DelayingModel);
    }
    d.has_model = true;
    d.log.push(Step::EmptyModelAttached);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_report_follows_desktop_order() {
        let doc = new_report(&NewDocOptions::default(), 0);
        assert_eq!(doc.name, "Untitled");
        assert_eq!(doc.theme, "CY26SU08");
        assert_eq!(doc.pages, vec![("Page 1".into(), 1280.0, 720.0)]);
        assert!(doc.has_model);
        assert_eq!(
            doc.log,
            vec![
                Step::ReportObjectCreated,
                Step::WaitingForModelEngine,
                Step::EmptyModelAttached,
                Step::ReportManagerInitialized,
                Step::QnaSessionInitialized,
            ]
        );
    }
}
