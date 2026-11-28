//! Widgets shared by several screens.

use whisker::css::{AlignItems, Display, FlexDirection, JustifyContent};
use whisker::prelude::*;

/// Centered column body of a screen.
pub fn body_style() -> Css {
    css!(
        flex_grow: 1.0,
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        gap: px(16),
        padding: px(24),
    )
}

/// Text exposed to UI automation with `identifier` and its own value as the label.
pub fn text_semantics(
    identifier: &'static str,
    value: ReadSignal<String>,
) -> ReadSignal<Accessibility> {
    computed(move || {
        Accessibility::new()
            .identifier(identifier)
            .label(value.get())
            .role(AccessibilityRole::Text)
    })
}
