use opencode_i18n::t;
use opencode_kit::integration::{Integration, ProviderAuth, ProviderEndpoint, ProviderTimeout};
use opencode_ui::focus::FocusExt;
use opencode_ui::palette::Pal;
use opencode_ui::style::turn_icon;
use opencode_ui::virtual_key::with_prefixed_key;
use opencode_ui::widgets::{badge, provider_mark};
use rune::{Color, El, col, icon, row, text};
use rune_theme_opencode::icons as ic;

use super::{Panel, PanelEvent, ProvidersOps, source};
use crate::host::{ProviderRow, SettingsHost};
use crate::pages::{BODY, NAME, NAME_REGULAR};

fn chevron(p: &Pal, open: bool) -> El {
    let angle = if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 };
    turn_icon(icon(&ic::CHEVRON_DOWN, 14.0).color(p.icon_muted), angle).mirror_in_rtl()
}

pub(super) fn header(lead: El, usage: Option<El>, actions: Option<El>) -> El {
    if crate::rows_wrap() && (usage.is_some() || actions.is_some()) {
        return col().w_full().py(10.0).gap(4.0)
            .child(lead.w_full())
            .child(row().w_full().gap(8.0).center_y().justify_end().children(usage).children(actions));
    }
    row().w_full().min_h(48.0).py(10.0).gap(16.0).center_y().hover_group_focus()
        .child(lead.grow(1.0)).children(usage).children(actions)
}

pub(super) fn trigger(
    ops: &dyn ProvidersOps, p: &Pal, pi: &ProviderRow, name: &str, tag: &str, open: bool,
) -> El {
    let title = t!("rune.settings.providers.config", provider = name);
    let face = with_prefixed_key("settings-provider-config-", &pi.id, |k| row().key(k))
        .role("button").expanded(open).label(title.clone()).help(title).help_above()
        .min_h(28.0).shrink().min_w(0.0).gap(8.0).center_y().radius(4.0).focus_default(p).hover(p.hover)
        .child(provider_mark(&pi.id, if p.dark { Color::WHITE } else { Color::BLACK }))
        .child(text(name.to_owned()).font(NAME).color(p.text).shrink().min_w(0.0).truncate()
            .help_when_truncated(name.to_owned()).help_above())
        .child(badge(p, tag))
        .child(chevron(p, open));
    ops.wire_panel(face, PanelEvent::ToggleProvider(pi.id.clone()))
}

fn field(p: &Pal, label: &'static str, value: &str) -> El {
    let label = text(label).font(BODY).color(p.muted);
    let value = text(value.to_owned()).font(BODY).color(p.text).wrap().min_w(0.0);
    if crate::rows_wrap() {
        return col().w_full().gap(2.0).child(label).child(value.w_full());
    }
    row().w_full().gap(12.0).child(label.w(136.0).wrap()).child(value.grow(1.0).shrink())
}

fn connection(p: &Pal, integration: Option<&Integration>, auth: Option<ProviderAuth>) -> El {
    let label = t!("rune.settings.providers.connection");
    let connections = integration.map_or(&[][..], |i| i.connections.as_slice());
    let Some(connection) = connections.iter().find(|c| c.credential) else {
        if !connections.is_empty() {
            let names = connections.iter().map(|c| c.label.as_str()).collect::<Vec<_>>().join(", ");
            return field(p, t!("rune.settings.providers.environment"), &names);
        }
        if let Some(auth) = auth {
            let method = match auth {
                ProviderAuth::ApiKey => t!("provider.connect.method.apiKey"),
                ProviderAuth::Token => "Token",
            };
            return field(p, label, &t!("rune.settings.providers.configured", method = method));
        }
        return field(p, label, source(integration));
    };
    let method = match connection.method.as_str() {
        "oauth" => "OAuth",
        "key" => t!("provider.connect.method.apiKey"),
        _ => t!("settings.providers.tag.account"),
    };
    if connection.label.is_empty() || method.eq_ignore_ascii_case(&connection.label) {
        return field(p, label, method);
    }
    field(p, label, &format!("{method} · {}", connection.label))
}

pub(super) fn body(
    s: &dyn SettingsHost, ops: &dyn ProvidersOps, p: &Pal, pi: &ProviderRow, integration: Option<&Integration>,
) -> El {
    let config = pi.config.as_deref();
    let endpoint = match config.map(|c| &c.endpoint) {
        Some(ProviderEndpoint::Url(url)) => url.as_ref(),
        Some(ProviderEndpoint::Hidden) => t!("rune.settings.providers.hidden"),
        _ => t!("common.default"),
    };
    let mut body = col().key("settings-provider-config-details").w_full().gap(6.0).pl(24.0).pb(14.0)
        .child(field(p, t!("rune.settings.providers.id"), &pi.id))
        .child(connection(p, integration, config.and_then(|c| c.auth)))
        .child(field(p, t!("rune.settings.providers.endpoint"), endpoint));
    if let Some(package) = config.and_then(|c| c.package.as_deref()) {
        body = body.child(field(p, t!("rune.settings.providers.package"), package));
    }
    if let Some(transport) = config.and_then(|c| c.transport) {
        body = body.child(field(p, t!("rune.settings.providers.transport"), transport));
    }
    if let Some(timeout) = config.and_then(|c| c.timeout) {
        let value = match timeout {
            ProviderTimeout::Milliseconds(ms) => format!("{ms} ms"),
            ProviderTimeout::Disabled => t!("rune.settings.providers.noTimeout").to_owned(),
        };
        body = body.child(field(p, t!("rune.settings.providers.timeout"), &value));
    }
    let count = s.management_models().iter().filter(|m| m.provider() == pi.id && !m.is_speed()).count();
    if count == 0 {
        return body.child(field(p, t!("settings.models.title"), "0"));
    }
    let label = t!("rune.settings.providers.viewModels", count = count);
    let models = row().key("settings-provider-config-models").role("button").label(label.clone())
        .self_start().min_h(24.0).gap(2.0).center_y().radius(4.0).focus_default(p).hover_group_focus()
        .child(text(label).font(NAME_REGULAR).color(p.accent).group_color(p.accent_hover))
        .child(chevron(p, false));
    body.child(ops.wire_models(models, pi.id.clone()))
}

pub(super) fn console_item(
    s: &dyn SettingsHost, ops: &dyn ProvidersOps, p: &Pal, pi: &ProviderRow, integration: Option<&Integration>,
) -> El {
    let open = matches!(&s.settings_pages().provider_panel, Panel::ConsoleProvider(id) if id == &pi.id);
    let target = PanelEvent::ToggleConsoleProvider(pi.id.clone());
    let link = ops.wire_models(super::console_item_face(p, pi), pi.id.clone());
    let toggle = with_prefixed_key("settings-provider-console-config-", &pi.id, |k| row().key(k))
        .role("button").label(t!("rune.settings.providers.config", provider = pi.name)).expanded(open)
        .min_h(28.0).px(4.0).gap(4.0).center_y().radius(4.0).focus_default(p).hover(p.hover)
        .child(text(t!("settings.providers.tag.config")).font(NAME_REGULAR).color(p.muted))
        .child(chevron(p, open));
    col().w_full()
        .child(row().w_full().gap(8.0).center_y().child(link).child(ops.wire_panel(toggle, target)))
        .children(open.then(|| body(s, ops, p, pi, integration)))
}
