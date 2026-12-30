//! 跳转和分叉共用用户消息分页，按服务端顺序从新到旧读取。

use std::time::Duration;

use opencode_kit::client::Server;
use opencode_kit::wire_error::WireKind;
use opencode_search::query::percent_encode;
use serde_json::Value;

const PAGE_LIMIT: usize = 200;

#[derive(Clone, Copy)]
enum Pass {
    First,
    Retry,
}

enum Cursor {
    Newest,
    Older(String),
    Done,
}

enum Event {
    Received(Option<String>),
    InvalidCursor,
    TooLarge,
}

pub(crate) struct Page {
    pub messages: Vec<Value>,
    pub restart: bool,
}

pub(crate) struct Pages {
    cursor: Cursor,
    pass: Pass,
    limit: usize,
    checkpoint: Option<String>,
    count: usize,
}

impl Default for Pages {
    fn default() -> Self {
        Self { cursor: Cursor::Newest, pass: Pass::First, limit: PAGE_LIMIT, checkpoint: None, count: 0 }
    }
}

impl Pages {
    fn step(&mut self, event: Event) {
        match event {
            Event::Received(next) => {
                self.count += 1;
                // 按二次幂更新检查点，检测循环游标时只需保存一个旧值。
                if self.count.is_power_of_two() {
                    self.checkpoint.clone_from(&next);
                }
                self.cursor = next.map_or(Cursor::Done, Cursor::Older);
            }
            Event::InvalidCursor => {
                self.cursor = Cursor::Newest;
                self.pass = Pass::Retry;
                self.checkpoint = None;
                self.count = 0;
            }
            Event::TooLarge => self.limit = (self.limit / 4).max(1),
        }
    }

    pub fn finished(&self) -> bool { matches!(self.cursor, Cursor::Done) }

    pub async fn next(&mut self, server: &Server, sid: &str) -> Result<Option<Page>, String> {
        loop {
            let after = match &self.cursor {
                Cursor::Newest => String::new(),
                Cursor::Older(c) => format!("&cursor={}", percent_encode(c)),
                Cursor::Done => return Ok(None),
            };
            let path = format!("/api/session/{sid}/message?type=user&limit={}{after}", self.limit);
            let mut page = match server.read_media_refs_within(&path, Duration::from_secs(30)).await {
                Ok(page) => page,
                Err(e) if matches!(self.cursor, Cursor::Older(_)) && matches!(self.pass, Pass::First)
                    && e.is_invalid_cursor_error() => {
                    self.step(Event::InvalidCursor);
                    continue;
                }
                Err(e) if self.limit > 1 && matches!(e.kind, WireKind::TooLarge { .. } | WireKind::PartialOutput { .. }) => {
                    self.step(Event::TooLarge);
                    continue;
                }
                Err(e) => return Err(e.to_string()),
            };
            let Some(data) = page["data"].as_array_mut() else { return Err("missing message list".into()) };
            let mut messages = std::mem::take(data);
            let next = page["cursor"]["next"].as_str().filter(|s| !s.is_empty() && messages.len() >= self.limit);
            if let Some(next) = next
                && (self.checkpoint.as_deref() == Some(next) || matches!(&self.cursor, Cursor::Older(c) if c == next))
            {
                return Err("repeated message cursor".into());
            }
            let restart = matches!(self.pass, Pass::Retry) && matches!(self.cursor, Cursor::Newest);
            self.step(Event::Received(next.map(str::to_owned)));
            messages.retain(|m| m["type"] == "user");
            return Ok(Some(Page { messages, restart }));
        }
    }
}
