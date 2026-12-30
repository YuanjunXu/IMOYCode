use opencode_i18n::t;

use super::Detail;
use crate::media::parse::middle_truncate;

type Lines = Vec<(String, Detail)>;

fn field<'a>(args: &'a [(String, String)], name: &str) -> Option<&'a str> {
    args.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str()).filter(|value| !value.is_empty())
}

pub(super) fn api(lines: &mut Lines, args: &[(String, String)], resources: Vec<String>, routes: &[String]) {
    // 授权范围以服务端返回的路由为准，查询参数只用于本次调用。
    if resources.is_empty() {
        if let Some(url) = field(args, "url") {
            let path = url.split(['?', '#']).next().unwrap_or_default();
            let method = field(args, "method").unwrap_or_default();
            lines.push((format!("{method} {path}"), Detail::Target));
        }
    } else {
        super::push_resources(lines, false, resources);
    }
    if let Some(dir) = field(args, "directory") {
        lines.push((t!("rune.permission.requestDirectory", directory = dir), Detail::Argument));
    }
    if let Some(body) = field(args, "body") {
        lines.push((t!("rune.permission.requestBody", body = middle_truncate(body, 501)), Detail::Text));
    }
    if !routes.is_empty() {
        lines.push((t!("rune.permission.apiScope", routes = routes.join(", ")), Detail::Summary));
    }
}

pub(super) fn session(lines: &mut Lines, args: &[(String, String)], resources: Vec<String>) {
    let session = field(args, "sessionID");
    let directory = field(args, "directory");
    if let Some(id) = session {
        lines.push((t!("rune.permission.requestSession", id = id), Detail::Argument));
    }
    if let Some(dir) = directory {
        lines.push((t!("rune.permission.requestDirectory", directory = dir), Detail::Argument));
    }
    for target in resources {
        if Some(target.as_str()) != session && Some(target.as_str()) != directory {
            lines.push((target, Detail::Target));
        }
    }
    if let Some(title) = field(args, "title") {
        lines.push((t!("rune.permission.requestTitle", title = middle_truncate(title, 500)), Detail::Text));
    }
    if let Some(text) = field(args, "text").or_else(|| field(args, "prompt")) {
        lines.push((t!("rune.permission.requestPrompt", text = middle_truncate(text, 500)), Detail::Text));
    }
}
