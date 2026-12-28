use std::borrow::Cow;

use opencode_kit::path::same_directory_cow;
use opencode_kit::servers::ServerKey;
use rustc_hash::FxHashMap;

use super::{NO_PROJECT, RunningLink, SectionHeading, SectionKind, SessionEntry, Spec, ViewInput};

#[derive(PartialEq, Eq, Hash)]
struct ProjectKey<'a> {
    server: &'a ServerKey,
    id: &'a str,
    directory: Option<Cow<'a, str>>,
}

impl<'a> ProjectKey<'a> {
    fn new(server: &'a ServerKey, id: &'a str, dir: &'a str) -> Self {
        // 共享标识的目录按路径区分，普通项目的工作树归到所属项目。
        let directory = (id.is_empty() || id == "global").then(|| same_directory_cow(dir));
        Self { server, id, directory }
    }

    fn section(&self) -> String {
        let server = self.server.as_str();
        match &self.directory {
            Some(dir) => format!("project:{server}\0{}\0{dir}", self.id),
            None => format!("project:{server}\0{}", self.id),
        }
    }
}

pub(crate) fn project_section(server: &ServerKey, id: &str, dir: &str) -> String {
    ProjectKey::new(server, id, dir).section()
}

struct Bucket<'a> {
    rank: usize,
    name: &'a str,
    sessions: Vec<usize>,
    shelf: Option<RunningLink>,
}

pub(super) struct Group {
    pub id: String,
    pub heading: SectionHeading,
    pub sessions: Vec<usize>,
}

pub(super) fn groups(input: &ViewInput, body: Vec<usize>, shelf: &[SessionEntry]) -> Vec<Group> {
    let mut buckets = FxHashMap::default();
    for (rank, project) in input.used_projects.iter().enumerate() {
        let key = ProjectKey::new(&input.project_server, &project.id, &project.directory);
        buckets.insert(Some(key), Bucket { rank, name: &project.name, sessions: Vec::new(), shelf: None });
    }
    let shelved = shelf.iter().filter(|e| e.depth == 0 && input.sessions[e.idx].project_id.is_some());
    for (idx, on_shelf) in body.into_iter().map(|i| (i, false)).chain(shelved.map(|e| (e.idx, true))) {
        let session = &input.sessions[idx];
        if session.recent_only {
            continue;
        }
        let key = session.project_id.as_deref().map(|id| ProjectKey::new(&session.server, id, &session.directory));
        let bucket = buckets.entry(key).or_insert_with(|| {
            let (rank, name) = if session.project_id.is_some() {
                (input.used_projects.len(), session.project_name.as_ref())
            } else {
                (usize::MAX, "")
            };
            Bucket { rank, name, sessions: Vec::new(), shelf: None }
        });
        if on_shelf {
            bucket.shelf.get_or_insert_with(|| RunningLink { first_uid: session.uid.clone(), count: 0 }).count += 1;
        } else {
            bucket.sessions.push(idx);
        }
    }

    // 手动拖动的顺序优先，其余沿用项目列表顺序。
    let dragged: FxHashMap<_, _> = input.group_order.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    let mut ordered: Vec<_> = buckets.into_iter().map(|(key, bucket)| {
        let id = key.as_ref().map_or_else(|| NO_PROJECT.to_owned(), ProjectKey::section);
        let order_key = if key.is_none() { crate::tabs::sections::model::GROUP } else { id.as_str() };
        let order = dragged.get(order_key).copied().unwrap_or(usize::MAX);
        (order, id, key, bucket)
    }).collect();
    ordered.sort_unstable_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.3.rank.cmp(&b.3.rank))
            .then_with(|| rune::text::compare_names(a.3.name, b.3.name))
            .then_with(|| a.1.cmp(&b.1))
    });
    ordered.into_iter().map(|(_, id, key, bucket)| {
        let heading = SectionHeading::Project {
            server: key.as_ref().map(|k| k.server.clone()),
            project_id: key.as_ref().map(|k| k.id.to_owned()),
            directory: key.and_then(|k| k.directory.map(Cow::into_owned)),
            name: bucket.name.to_owned(),
            shelf: bucket.shelf,
        };
        Group { id, heading, sessions: bucket.sessions }
    }).collect()
}

/// 草稿放在所属目录的对话之前，未匹配的保留在列表顶部。
pub(super) fn place_drafts(sections: &mut [Spec]) {
    let Some((first, rest)) = sections.split_first_mut() else { return };
    if first.kind != SectionKind::Drafts || first.drafts.is_empty() {
        return;
    }
    for draft in std::mem::take(&mut first.drafts) {
        let id = draft.draft.project_section.as_deref().unwrap_or(NO_PROJECT);
        if let Some(section) = rest.iter_mut().find(|sec| sec.id == id) {
            section.drafts.push(draft);
        } else {
            first.drafts.push(draft);
        }
    }
}
