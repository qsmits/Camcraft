//! Browser rows for persistent model groups and ordinary models (#4596), with
//! the fixtures and the profiles placed on a stock among them (flow slice 9).
//!
//! Provenance: CamCraft's own Browser ordering over app group definitions.

use camcraft_app::{model, model_group, setup, sketch};

use crate::state::{State, UiTarget};

use super::browser_tree::{Leaf, count, model_row_marks, push_row};
use super::icons::Icon;
use super::tree_rows;

type Body = (String, camcraft_app::world::Entity);

struct Group {
    key: String,
    label: String,
    members: Vec<Body>,
}

/// Resolve membership once per edit, even when the heading is folded.
/// Only bodies that actually get rows contribute to a fold count.
pub(super) struct Models {
    groups: Vec<Group>,
    bodies: Vec<Body>,
    profiles: Vec<(String, String)>,
}

impl Models {
    pub(super) fn read(state: &State) -> Self {
        let w = &state.world;
        let groups = model_group::groups(w).into_iter().map(|(key, def)| {
            let members = def.members.into_iter().filter_map(|name| {
                let e = model::find_by_name(w, &name)?;
                (model_group::groupable_model(w, &name) && !model::is_fixture(w, &e)).then_some((name, e))
            }).collect();
            Group { key, label: def.label, members }
        }).collect();
        let bodies = model::model_entities(w).into_iter()
            .filter(|(name, e)| !model::is_fixture(w, e) && model_group::group_of_model(w, name).is_none())
            .collect();
        Self { groups, bodies, profiles: profiles(state) }
    }

    pub(super) fn len(&self) -> usize {
        self.groups.len() + self.bodies.len() + self.profiles.len()
    }
}

pub(super) fn rows(
    state: &State,
    target: &UiTarget,
    models: &Models,
    rows: &mut Vec<tree_rows::Row>,
    leaves: &mut Vec<Leaf>,
) {
    let body = |(name, entity): &Body, depth, rows: &mut Vec<tree_rows::Row>, leaves: &mut Vec<Leaf>| {
        let hidden = state.model_hidden_in_view(name);
        let (suffix, kind, icon) = model_row_marks(false, hidden);
        let selected = matches!(target, UiTarget::Model(n) if n == name) || state.selection.is_selected(&state.world, entity);
        push_row(rows, leaves, name.clone(), suffix, kind, Some(icon), selected, hidden, depth, Leaf::Model(name.clone()));
    };
    for Group { key, label, members } in &models.groups {
        let expanded = state.model_group_expanded(key);
        let hidden = state.model_groups.hidden_model_groups.contains(key);
        let selected = matches!(target, UiTarget::ModelGroup(name) if name == key);
        let kind = if members.is_empty() { tree_rows::Kind::Model } else { tree_rows::Kind::ModelGroup(expanded) };
        let mut suffix = if expanded { count(members.len(), "model") } else { String::new() };
        if hidden {
            if !suffix.is_empty() {
                suffix.push(' ');
            }
            suffix.push_str("(hidden)");
        }
        push_row(rows, leaves, label.clone(), suffix, kind, Some(Icon::OpGroup), selected, hidden, 1, Leaf::ModelGroup(key.clone()));
        if expanded {
            for member in members {
                body(member, 2, rows, leaves);
            }
        } else if !members.is_empty() && let Some(row) = rows.last_mut() {
            row.folded_count = Some(members.len());
        }
    }
    for model in &models.bodies {
        body(model, 1, rows, leaves);
    }
    for (setup, name) in &models.profiles {
        let hidden = state.hidden_models.contains(name);
        let selected = model::find_by_name(&state.world, name).is_some_and(|e| state.selection.is_selected(&state.world, &e));
        let suffix = if hidden { "Profile (hidden)" } else { "Profile" }.to_owned();
        push_row(rows, leaves, name.clone(), suffix, tree_rows::Kind::Model, Some(Icon::Contour), selected, hidden, 1, Leaf::Sketch(setup.clone(), name.clone()));
    }
}

/// The profiles placed on a stock, each with its setup (`""` - the implicit one).
fn profiles(state: &State) -> Vec<(String, String)> {
    let w = &state.world;
    let names = setup::names(w);
    let of = |ctx: Option<&str>| {
        let setup = ctx.unwrap_or_default().to_owned();
        sketch::placed_in(w, ctx).into_iter().map(move |name| (setup.clone(), name))
    };
    if names.is_empty() { of(None).collect() } else { names.iter().flat_map(|n| of(Some(n))).collect() }
}
