//! 模型管理页和弹窗共用的分类及只读行。

use opencode_i18n::t;
use opencode_kit::model::{Model, ModelKind};
use rune::{El, row, text};

use crate::palette::Pal;
use crate::style::{UI, UI_MED, UI_SMALL};
use crate::widgets::badge;

fn kind_name(kind: ModelKind) -> &'static str {
    match kind {
        ModelKind::Chat => t!("rune.settings.models.chat"),
        ModelKind::Image => t!("rune.settings.models.image"),
        ModelKind::Video => t!("rune.settings.models.video"),
        ModelKind::Speech => t!("rune.settings.models.speech"),
        ModelKind::Transcription => t!("rune.settings.models.transcription"),
        ModelKind::Realtime => t!("rune.settings.models.realtime"),
        ModelKind::Embedding => t!("rune.settings.models.embedding"),
        ModelKind::Decision => t!("rune.settings.models.decision"),
        ModelKind::Other => t!("rune.settings.models.other"),
    }
}

pub fn search_fields(model: &Model) -> [&str; 5] {
    [model.group.as_ref(), model.name.as_ref(), model.id(), model.provider(), kind_name(model.kind)]
}

pub enum CatalogRow<'a> {
    Heading(ModelKind, usize),
    Model(&'a Model),
}

/// 同一提供商内按类型排列，标题与模型各占一行。
pub fn rows<'a, 'm: 'a>(models: &'a [&'m Model]) -> impl Iterator<Item = CatalogRow<'m>> + 'a {
    models.chunk_by(|a, b| a.kind == b.kind).flat_map(|group| {
        let heading = CatalogRow::Heading(group[0].kind, group.len());
        std::iter::once(heading).chain(group.iter().copied().map(CatalogRow::Model))
    })
}

pub fn row_count(models: &[&Model]) -> usize {
    models.len() + models.chunk_by(|a, b| a.kind == b.kind).count()
}

pub fn heading(p: &Pal, kind: ModelKind, count: usize) -> El {
    row().w_full().gap(6.0).center_y()
        .child(text(kind_name(kind)).font(UI_MED).color(p.muted).shrink().min_w(0.0).truncate())
        .child(text(count.to_string()).font(UI_SMALL).color(p.muted))
}

pub fn available_row(p: &Pal, model: &Model) -> El {
    row().w_full().gap(12.0).center_y()
        .child(text(model.name.to_string()).font(UI).color(p.text).grow(1.0).shrink().min_w(0.0)
            .truncate().help_when_truncated(model.name.to_string()).help_above())
        .child(badge(p, t!("rune.settings.models.available")))
}
