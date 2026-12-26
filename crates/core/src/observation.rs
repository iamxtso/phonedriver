//! Canonical JSON observation model shared by `snapshot --json` and SDK readers.

use serde::{Deserialize, Serialize};

use crate::element::{Actions, ElementState, ItemPos, Ref, Role, Source};
use crate::geometry::Rect;
use crate::raw::{Collection, NodeFlags, RawNode, RawTree};
use crate::render::Rendered;

/// Window metadata in a canonical observation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Window {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub package: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub title: Option<String>,
    #[serde(default)]
    pub layer: i32,
    pub bounds: Rect,
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub active: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub focused: bool,
}

/// One element of a canonical observation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObservedElement {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub r#ref: Option<Ref>,
    pub role: Role,
    pub label: Option<String>,
    pub value: Option<String>,
    pub hint: Option<String>,
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub class: Option<String>,
    pub bounds: Rect,
    pub state: ElementState,
    pub actions: Actions,
    pub position: Option<ItemPos>,
    pub collection: Option<Collection>,
    pub source: Source,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub window: Option<usize>,
    pub children: Vec<usize>,
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub hidden: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub off_screen: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub disabled: bool,
}

impl Window {
    fn of(raw: &crate::raw::RawWindow) -> Self {
        Self {
            kind: raw.kind.clone(),
            package: raw.package.clone(),
            title: raw.title.clone(),
            layer: raw.layer,
            bounds: raw.bounds,
            active: raw.active,
            focused: raw.focused,
        }
    }
}

fn state_of(node: &RawNode) -> ElementState {
    let pairs = [
        (NodeFlags::ENABLED, ElementState::ENABLED),
        (NodeFlags::FOCUSED, ElementState::FOCUSED),
        (NodeFlags::SELECTED, ElementState::SELECTED),
        (NodeFlags::CHECKED, ElementState::CHECKED),
        (NodeFlags::CHECKABLE, ElementState::CHECKABLE),
        (NodeFlags::EXPANDED, ElementState::EXPANDED),
        (NodeFlags::COLLAPSED, ElementState::COLLAPSED),
        (NodeFlags::PASSWORD, ElementState::PASSWORD),
        (NodeFlags::CUT_VALUE, ElementState::CUT),
    ];
    let mut state = pairs
        .iter()
        .filter(|(flag, _)| node.flags.contains(*flag))
        .fold(ElementState::empty(), |state, (_, word)| state | *word);
    if node.role == Role::ProgressIndicator && node.shows_amount() {
        state.insert(ElementState::DETERMINATE);
    }
    if node.role == Role::Slider && node.range.is_some_and(|range| range.cur < range.max) {
        state.insert(ElementState::BELOW_MAX);
    }
    state
}

fn window_index(tree: &RawTree, id: i32) -> Option<usize> {
    tree.windows.iter().position(|window| window.id == id)
}

fn window_for_bounds(tree: &RawTree, bounds: Rect) -> Option<usize> {
    tree.windows
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| {
            let area = |window: &crate::raw::RawWindow| {
                bounds.clip(window.bounds).map_or(0.0, |part| part.area())
            };
            area(a).total_cmp(&area(b))
        })
        .map(|(index, _)| index)
}

fn off_screen(tree: &RawTree, bounds: Rect) -> bool {
    bounds.w <= 0.0
        || bounds.h <= 0.0
        || (!tree.windows.is_empty()
            && !tree
                .windows
                .iter()
                .any(|window| bounds.clip(window.bounds).is_some()))
}

fn rendered_element(
    element: &crate::element::Element,
    raw: Option<&RawNode>,
    tree: &RawTree,
) -> ObservedElement {
    let bounds = element.bounds;
    ObservedElement {
        r#ref: Some(element.r#ref),
        role: element.role,
        label: element.label.clone(),
        value: element.value.clone(),
        hint: element.hint.clone(),
        id: element.id.clone(),
        class: raw
            .map(|node| node.class.clone())
            .filter(|class| !class.is_empty()),
        bounds,
        state: element.state,
        actions: element.actions,
        position: element.position,
        collection: element.collection,
        source: element.source,
        window: raw
            .and_then(|node| window_index(tree, node.window))
            .or_else(|| window_for_bounds(tree, bounds)),
        children: element.children.clone(),
        hidden: raw.is_some_and(|node| !node.flags.contains(NodeFlags::VISIBLE_TO_USER)),
        off_screen: raw.is_some_and(|node| off_screen(tree, node.bounds))
            || (raw.is_none() && off_screen(tree, bounds)),
        disabled: raw.is_some_and(|node| !node.flags.contains(NodeFlags::ENABLED)),
    }
}

fn full_elements(tree: &RawTree) -> Vec<ObservedElement> {
    let mut children = vec![Vec::new(); tree.nodes.len()];
    for (index, node) in tree.nodes.iter().enumerate() {
        if let Some(parent) = node.parent
            && parent < children.len()
        {
            children[parent].push(index);
        }
    }
    tree.nodes
        .iter()
        .enumerate()
        .map(|(index, node)| ObservedElement {
            r#ref: None,
            role: node.role,
            label: node.label.clone(),
            value: node.value.clone(),
            hint: node.hint.clone(),
            id: node.resource_id.clone(),
            class: Some(node.class.clone()).filter(|class| !class.is_empty()),
            bounds: node.bounds,
            state: state_of(node),
            actions: node.actions,
            position: node.item,
            collection: node.collection,
            source: Source::Tree,
            window: window_index(tree, node.window),
            children: children[index].clone(),
            hidden: !node.flags.contains(NodeFlags::VISIBLE_TO_USER),
            off_screen: off_screen(tree, node.bounds),
            disabled: !node.flags.contains(NodeFlags::ENABLED),
        })
        .collect()
}

/// Builds the canonical window list and either the rendered elements or, with `full`, every raw tree node.
pub fn snapshot(
    rendered: &Rendered,
    tree: &RawTree,
    full: bool,
) -> (Vec<Window>, Vec<ObservedElement>) {
    let windows = tree.windows.iter().map(Window::of).collect();
    if full {
        return (windows, full_elements(tree));
    }
    let elements = rendered
        .elements
        .iter()
        .enumerate()
        .map(|(index, element)| {
            let raw = rendered
                .raw
                .get(index)
                .copied()
                .flatten()
                .and_then(|raw| tree.nodes.get(raw));
            rendered_element(element, raw, tree)
        })
        .collect();
    (windows, elements)
}
