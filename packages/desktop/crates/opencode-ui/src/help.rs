pub const DOCUMENTATION_URL: &str = "";
pub const FEEDBACK_URL: &str = "";
pub const BUG_URL: &str = "";

pub fn documentation(page: &str) -> Option<String> {
    let base = DOCUMENTATION_URL.trim().trim_end_matches('/');
    (!base.is_empty()).then(|| format!("{base}/{page}"))
}
