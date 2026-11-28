use ely_gpui_component::{navigation::NavItem, primitives::IconName};
use gpui::{div, prelude::FluentBuilder, AnyElement, App, IntoElement, ParentElement, Styled};
use std::rc::Rc;

use crate::i18n;

/// One selectable place in the Siegu sidebar.
#[derive(Clone, Copy)]
pub struct NavItemDef {
    pub id: &'static str,
    pub icon: IconName,
    /// Locale key resolved at render time so a language change updates the rail.
    pub label_key: &'static str,
}

/// The built-in navigation sections, in display order.
pub const NAV_ITEMS: [NavItemDef; 7] = [
    NavItemDef {
        id: "library",
        icon: IconName::LayoutGrid,
        label_key: "dock.home",
    },
    NavItemDef {
        id: "map",
        icon: IconName::MapPin,
        label_key: "dock.map",
    },
    NavItemDef {
        id: "people",
        icon: IconName::Users,
        label_key: "search.people_section",
    },
    NavItemDef {
        id: "collections",
        icon: IconName::Layers,
        label_key: "dock.collections",
    },
    NavItemDef {
        id: "devices",
        icon: IconName::Monitor,
        label_key: "dock.devices",
    },
    NavItemDef {
        id: "duplicates",
        icon: IconName::Copy,
        label_key: "dock.duplicates",
    },
    NavItemDef {
        id: "settings",
        icon: IconName::Settings,
        label_key: "dock.settings",
    },
];

/// Builds the unbranded sidebar navigation list.
///
/// `on_nav` is invoked with the selected item's id whenever a user taps a nav
/// item, `active` marks the current section, and `folded` renders the icon rail
/// with tooltips instead of labels.
pub fn siegu_nav_items(
    cx: &App,
    on_nav: Rc<dyn Fn(&str, &mut App)>,
    active: Option<&str>,
    folded: bool,
) -> AnyElement {
    let mut items = Vec::with_capacity(NAV_ITEMS.len());
    for item in NAV_ITEMS {
        let handler = Rc::clone(&on_nav);
        let id = item.id;
        let label = i18n::text(cx, item.label_key, &[]);
        items.push(
            NavItem::new(item.id, item.icon, label)
                .active(active == Some(item.id))
                .folded(folded)
                .on_click(move |_, cx| handler(id, cx))
                .into_any_element(),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .when(folded, |group| group.items_center().px_2())
        .children(items)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_items_are_in_order() {
        let ids: Vec<&str> = NAV_ITEMS.iter().map(|i| i.id).collect();
        assert_eq!(
            ids,
            [
                "library",
                "map",
                "people",
                "collections",
                "devices",
                "duplicates",
                "settings"
            ]
        );
    }
}
