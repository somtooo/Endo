//! The look that Endo's `floating_panes` setting gives the whole app.
//!
//! The setting is read by `theme_settings`, because the theme's text colors
//! depend on it, but most of what it restyles lives in crates that cannot
//! depend on the settings crates, such as `ui`. `theme_settings` hands this
//! crate a function that reads the setting with [`set_enabled_source`], and
//! every crate asks [`is_enabled`] while it renders. Nothing holds a copy of
//! the value, so changing the setting restyles open windows without a restart.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, BoxShadow, ContentMask, Corners, Div, Edges, Global, Hsla,
    InteractiveElement, IntoElement, ParentElement, Pixels, Rgba, Styled, Window, canvas, div,
    hsla, point, prelude::FluentBuilder as _, px, size,
};
use theme::{ActiveTheme as _, Theme};

/// Distance between two neighboring surfaces, and between a surface and the
/// edge of the workspace.
pub const GAP: Pixels = px(8.);
/// Corner radius of a surface: a dock, the editor area, a pop-up or a menu.
pub const CORNER_RADIUS: Pixels = px(10.);
/// Corner radius of a window that Endo decorates itself. It is
/// [`CORNER_RADIUS`] plus [`GAP`], so that the window's corners and the
/// corners of the surfaces [`GAP`] inside of it share a center.
pub const WINDOW_CORNER_RADIUS: Pixels = px(18.);
/// Distance between a row and the edges of the surface it is in.
pub const ROW_INSET: Pixels = px(4.);
/// Corner radius of a row. It is [`CORNER_RADIUS`] minus [`ROW_INSET`], so that
/// a row in the corner of a surface shares the center of that corner.
pub const ROW_CORNER_RADIUS: Pixels = px(6.);
/// Distance between two pill tabs, and between a pill and the ends of the
/// bar that holds it.
pub const PILL_GAP: Pixels = px(4.);
/// Distance between a scrollbar's thumb and the edge of the surface it is in.
pub const SCROLLBAR_INSET: Pixels = px(4.);
/// Distance between a block, such as a message or a code block, and the edges
/// of the surface it is in.
pub const BLOCK_INSET: Pixels = px(4.);
/// Corner radius of a block, for the same reason as [`ROW_CORNER_RADIUS`].
pub const BLOCK_CORNER_RADIUS: Pixels = px(6.);
/// Corner radius of a control, such as a button or a chip.
pub const CONTROL_CORNER_RADIUS: Pixels = px(4.);
/// Corner radius of a pop-up that holds a single row, such as a tooltip.
pub const SINGLE_ROW_POPUP_CORNER_RADIUS: Pixels = px(6.);

/// How much of the way toward white (dark themes) or black (light themes)
/// text colors are moved, so that text reads crisply on the floating surfaces.
const INK_LIFT: f32 = 0.15;
/// How much of the way toward white or black the text color is moved for
/// titles and other text that should stand out.
const EMPHASIS_LIFT: f32 = 0.55;

/// The function that reads the `floating_panes` setting.
struct EnabledSource(fn(&App) -> bool);

impl Global for EnabledSource {}

/// Whether panes float. False until [`set_enabled_source`] has been called.
pub fn is_enabled(cx: &App) -> bool {
    cx.try_global::<EnabledSource>()
        .is_some_and(|source| (source.0)(cx))
}

/// Makes [`is_enabled`] answer by calling `source`, which reads the setting.
pub fn set_enabled_source(source: fn(&App) -> bool, cx: &mut App) {
    cx.set_global(EnabledSource(source));
}

/// Corner radius of a window that Endo decorates itself, and of anything
/// that sits in one of its corners.
pub fn window_corner_radius(cx: &App) -> Pixels {
    if is_enabled(cx) {
        WINDOW_CORNER_RADIUS
    } else {
        theme::CLIENT_SIDE_DECORATION_ROUNDING
    }
}

/// The color of the workspace between the surfaces. Surfaces only look raised
/// when they are lighter than what is around them, which themes do not
/// promise, so this is the theme's background, darkened as far as it takes to
/// end up below its surfaces.
pub fn gap_color(cx: &App) -> Hsla {
    let colors = cx.theme().colors();
    let surface_lightness = |surface: Hsla| colors.background.blend(surface).l;
    let surface_lightness =
        surface_lightness(colors.panel_background).min(surface_lightness(colors.editor_background));
    let step = if cx.theme().appearance().is_light() {
        0.96
    } else {
        0.68
    };
    let mut color = colors.background;
    color.l = color.l.min(surface_lightness * step);
    // A translucent background shows what is behind the window, which keeps
    // it from getting darker than that. Letting less of it through does.
    color.a += (1. - color.a) / 2.;
    color
}

/// What makes something look raised: a hairline ring, light catching its top
/// edge and shadows underneath. All of it is black or white at a low opacity,
/// so it works on top of the colors of any theme.
pub struct Elevation {
    pub ring: Hsla,
    pub highlight: Hsla,
    pub shadows: Vec<BoxShadow>,
}

/// The elevation of a dock or the editor area, and of blocks raised inside of
/// them.
pub fn card_elevation(cx: &App) -> Elevation {
    if cx.theme().appearance().is_light() {
        let shadow = hsla(0., 0., 0., 0.05);
        Elevation {
            ring: hsla(0., 0., 0., 0.08),
            highlight: hsla(0., 0., 1., 0.3),
            shadows: vec![
                BoxShadow::new(px(0.), px(2.), shadow).blur_radius(px(4.)),
                BoxShadow::new(px(0.), px(1.), shadow).blur_radius(px(2.)),
            ],
        }
    } else {
        Elevation {
            ring: hsla(0., 0., 1., 0.08),
            highlight: hsla(0., 0., 1., 0.02),
            shadows: vec![
                BoxShadow::new(px(0.), px(2.), hsla(0., 0., 0., 0.22)).blur_radius(px(6.)),
                BoxShadow::new(px(0.), px(1.), hsla(0., 0., 0., 0.18)).blur_radius(px(2.)),
            ],
        }
    }
}

/// The elevation of a pop-up, such as a menu, a picker or a tooltip. It sits
/// above the cards, so its shadow reaches further.
fn popup_elevation(cx: &App) -> Elevation {
    if cx.theme().appearance().is_light() {
        Elevation {
            ring: hsla(0., 0., 0., 0.1),
            highlight: hsla(0., 0., 1., 0.3),
            shadows: vec![
                BoxShadow::new(px(0.), px(16.), hsla(0., 0., 0., 0.12)).blur_radius(px(40.)),
                BoxShadow::new(px(0.), px(4.), hsla(0., 0., 0., 0.08)).blur_radius(px(12.)),
            ],
        }
    } else {
        Elevation {
            ring: hsla(0., 0., 1., 0.1),
            highlight: hsla(0., 0., 1., 0.02),
            shadows: vec![
                BoxShadow::new(px(0.), px(16.), hsla(0., 0., 0., 0.45)).blur_radius(px(40.)),
                BoxShadow::new(px(0.), px(4.), hsla(0., 0., 0., 0.3)).blur_radius(px(12.)),
            ],
        }
    }
}

/// Gives a surface that is not part of the workspace, such as the page of
/// the settings window, the corners and edge of a floating card.
pub fn style_card<E: Styled>(element: E, cx: &App) -> E {
    let elevation = card_elevation(cx);
    element
        .rounded(CORNER_RADIUS)
        .border_1()
        .border_color(elevation.ring)
        .shadow(with_top_highlight(elevation.shadows, elevation.highlight))
}

/// Gives a pop-up the floating edge: its corner radius, its ring and light on
/// its top edge, and its shadows.
pub fn style_popup<E: Styled>(element: E, cx: &App) -> E {
    let elevation = popup_elevation(cx);
    element
        .rounded(CORNER_RADIUS)
        .border_1()
        .border_color(elevation.ring)
        .shadow(with_top_highlight(elevation.shadows, elevation.highlight))
}

/// Gives a pop-up without a border the floating corner radius and shadows.
pub fn style_borderless_popup<E: Styled>(element: E, cx: &App) -> E {
    element
        .rounded(CORNER_RADIUS)
        .shadow(popup_elevation(cx).shadows)
}

/// What a row shows while panes float.
#[derive(Clone, Copy, Debug, Default)]
pub struct RowState {
    pub selected: bool,
    /// Whether the row has keyboard focus, which draws a ring around it.
    pub focused: bool,
    /// Whether the row cannot be clicked, such as a header or a disabled
    /// row, so that it does not light up under the mouse.
    pub inert: bool,
}

/// The row that every list shows while panes float: rounded, [`ROW_INSET`]
/// away from the sides of its surface, with a ring while focused, and with
/// the same selected and hovered backgrounds in every list. While panes do
/// not float, `row` is returned as it is.
pub fn floating_row<E>(row: E, state: RowState, cx: &App) -> AnyElement
where
    E: Styled + InteractiveElement + IntoElement,
{
    if is_enabled(cx) {
        wrap_floating_row(row, state, cx).into_any_element()
    } else {
        row.into_any_element()
    }
}

/// Wraps `row` in the look of [`floating_row`], whether or not panes float.
/// Only for callers that must return a concrete element type, and that
/// check [`is_enabled`] themselves.
///
/// The inset is padding on a box around the row, rather than a margin on the
/// row, so that a row that fills its parent's width still fits inside it.
pub fn wrap_floating_row<E>(row: E, state: RowState, cx: &App) -> Div
where
    E: Styled + InteractiveElement + IntoElement,
{
    let colors = cx.theme().colors();
    let hover_background = colors.ghost_element_hover;
    div().w_full().px(ROW_INSET).child(
        row.rounded(ROW_CORNER_RADIUS)
            .border_1()
            .when(state.focused, |row| {
                row.border_color(colors.panel_focused_border)
            })
            .when(state.selected, |row| row.bg(colors.ghost_element_selected))
            .when(!state.inert, |row| {
                row.hover(move |style| style.bg(hover_background))
            }),
    )
}

/// Gives a tab the look of the tabs of a pane while panes float: a rounded
/// pill [`ROW_INSET`] away from the top and bottom of its bar, `bar_height`
/// tall, that is lit while it is selected or hovered. Pills are
/// [`PILL_GAP`] apart, which the bar that holds them provides.
pub fn style_pill<E>(element: E, selected: bool, bar_height: Pixels, cx: &App) -> E
where
    E: Styled + InteractiveElement,
{
    let colors = cx.theme().colors();
    let element = element
        .h(bar_height - ROW_INSET * 2.)
        .rounded(ROW_CORNER_RADIUS);
    if selected {
        element.bg(colors.ghost_element_selected)
    } else {
        let hover_background = colors.ghost_element_hover;
        element.hover(move |style| style.bg(hover_background))
    }
}

/// How far the shadow of a card or block reaches past its edges.
const SHADOW_REACH: Pixels = px(6.);

/// Gives a tab that hangs below a block, such as the Stage and Restore
/// buttons under a diff hunk, the corners and shadow of a raised block. The
/// tab has a 1px border on every side but the top.
pub fn style_hanging_tab<E: Styled + ParentElement>(element: E, cx: &App) -> E {
    let corner_radii = Corners {
        bottom_right: BLOCK_CORNER_RADIUS,
        bottom_left: BLOCK_CORNER_RADIUS,
        ..Corners::default()
    };
    let border = Edges {
        top: px(0.),
        ..Edges::all(px(1.))
    };
    element
        .relative()
        .rounded_b(BLOCK_CORNER_RADIUS)
        .child(shadow_around(
            corner_radii,
            border,
            card_elevation(cx).shadows,
        ))
}

/// Gives a header that sticks to the top of a floating surface while its
/// content scrolls underneath the corners and shadow of a raised block. The
/// header has a 1px border.
pub fn style_sticky_header<E: Styled + ParentElement>(element: E, cx: &App) -> E {
    element
        .relative()
        .rounded(BLOCK_CORNER_RADIUS)
        .child(shadow_around(
            Corners::all(BLOCK_CORNER_RADIUS),
            Edges::all(px(1.)),
            card_elevation(cx).shadows,
        ))
}

/// Whether a raised block has keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Focused,
    Unfocused,
}

/// Styles `element` as a block that is raised off the floating surface it is
/// in, the way a floating surface is raised off the workspace. While
/// focused, its ring takes the theme's focus color, with a faint halo of it
/// around the block.
pub fn style_raised_block<E: Styled + ParentElement>(element: E, focus: Focus, cx: &App) -> E {
    const FOCUS_HALO_WIDTH: Pixels = px(3.);
    const FOCUS_HALO_OPACITY: f32 = 0.18;
    let elevation = card_elevation(cx);
    let focus_color = cx.theme().colors().border_focused;
    let focused = focus == Focus::Focused;
    let mut surface_shadows = with_top_highlight(Vec::new(), elevation.highlight);
    if focused {
        surface_shadows.push(
            BoxShadow::new(px(0.), px(0.), focus_color.opacity(FOCUS_HALO_OPACITY))
                .spread_radius(FOCUS_HALO_WIDTH),
        );
    }

    element
        .relative()
        .rounded(BLOCK_CORNER_RADIUS)
        .border_1()
        .border_color(if focused { focus_color } else { elevation.ring })
        .shadow(surface_shadows)
        .child(shadow_around(
            Corners::all(BLOCK_CORNER_RADIUS),
            Edges::all(px(1.)),
            elevation.shadows,
        ))
}

/// An element that paints `shadows` around the element it is a child of, but
/// not under it. `border` is the parent's border, which the child is inside.
fn shadow_around(
    corner_radii: Corners<Pixels>,
    border: Edges<Pixels>,
    shadows: Vec<BoxShadow>,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            paint_shadows_around(
                bounds,
                Edges::all(SHADOW_REACH),
                corner_radii,
                &shadows,
                window,
            )
        },
    )
    .absolute()
    .top(-SHADOW_REACH - border.top)
    .right(-SHADOW_REACH - border.right)
    .bottom(-SHADOW_REACH - border.bottom)
    .left(-SHADOW_REACH - border.left)
}

/// The parts of `bounds` that are outside of the box that is left when
/// `margin` is taken off of it.
pub fn surround(bounds: Bounds<Pixels>, margin: Edges<Pixels>) -> [Bounds<Pixels>; 4] {
    let inner = inner_box(bounds, margin);
    [
        Bounds::new(bounds.origin, size(bounds.size.width, margin.top)),
        Bounds::new(
            point(bounds.left(), inner.bottom()),
            size(bounds.size.width, margin.bottom),
        ),
        Bounds::new(
            point(bounds.left(), inner.top()),
            size(margin.left, inner.size.height),
        ),
        Bounds::new(
            point(inner.right(), inner.top()),
            size(margin.right, inner.size.height),
        ),
    ]
}

fn inner_box(bounds: Bounds<Pixels>, margin: Edges<Pixels>) -> Bounds<Pixels> {
    Bounds::from_corners(
        bounds.origin + point(margin.left, margin.top),
        bounds.bottom_right() - point(margin.right, margin.bottom),
    )
}

/// Paints the drop shadows of the box that is `margin` inside of `bounds`,
/// only in `margin`.
///
/// This is how everything that floats inside the workspace casts its shadow.
/// Not every renderer cuts the element out of its drop shadow, and the
/// shadow must not darken the content of the box or show through a
/// translucent one. Pop-ups keep their ordinary shadow, because their
/// background is always opaque.
pub fn paint_shadows_around(
    bounds: Bounds<Pixels>,
    margin: Edges<Pixels>,
    corner_radii: Corners<Pixels>,
    shadows: &[BoxShadow],
    window: &mut Window,
) {
    let inner = inner_box(bounds, margin);
    for edge in surround(bounds, margin) {
        window.with_content_mask(Some(ContentMask { bounds: edge }), |window| {
            window.paint_drop_shadows(inner, corner_radii, shadows)
        });
    }
}

/// Adds the line of light that catches the top edge of something raised to
/// its shadows.
pub fn with_top_highlight(mut shadows: Vec<BoxShadow>, highlight: Hsla) -> Vec<BoxShadow> {
    shadows.push(BoxShadow::new(px(0.), px(1.), highlight).inset());
    shadows
}

/// Moves the theme's text colors a little toward white in dark themes and
/// toward black in light themes, so that text reads crisply on the floating
/// surfaces. Syntax colors are left alone.
pub fn lift_ink(theme: Arc<Theme>) -> Arc<Theme> {
    let mut theme = (*theme).clone();
    let is_light = theme.appearance.is_light();
    let colors = &mut theme.styles.colors;
    for color in [
        &mut colors.text,
        &mut colors.text_muted,
        &mut colors.text_placeholder,
        &mut colors.editor_foreground,
    ] {
        *color = mix_toward_contrast(*color, INK_LIFT, is_light);
    }
    Arc::new(theme)
}

/// The text color for titles and other text that should stand out from the
/// text around it. It is the theme's text color unless panes float.
pub fn emphasized_text_color(cx: &App) -> Hsla {
    let theme = cx.theme();
    let text = theme.colors().text;
    if !is_enabled(cx) {
        return text;
    }
    // The theme's text has already been moved `INK_LIFT` of the way by
    // `lift_ink`, so this moves it the rest of the way to `EMPHASIS_LIFT`.
    mix_toward_contrast(
        text,
        remaining_lift(INK_LIFT, EMPHASIS_LIFT),
        theme.appearance().is_light(),
    )
}

/// How far a color that was already moved `done` of the way has to be moved
/// to end up `total` of the way.
fn remaining_lift(done: f32, total: f32) -> f32 {
    (total - done) / (1. - done)
}

/// Mixes `color` with white in dark themes and with black in light themes,
/// keeping its opacity.
fn mix_toward_contrast(color: Hsla, amount: f32, is_light: bool) -> Hsla {
    let target = if is_light { 0. } else { 1. };
    let mix = |channel: f32| channel + (target - channel) * amount;
    let rgba = color.to_rgb();
    Rgba {
        r: mix(rgba.r),
        g: mix(rgba.g),
        b: mix(rgba.b),
        a: rgba.a,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::rgb;

    fn assert_close(actual: Hsla, expected: Rgba) {
        let actual = actual.to_rgb();
        for (actual, expected) in [
            (actual.r, expected.r),
            (actual.g, expected.g),
            (actual.b, expected.b),
            (actual.a, expected.a),
        ] {
            assert!(
                (actual - expected).abs() < 1. / 255.,
                "{actual:?} is not {expected:?}"
            );
        }
    }

    #[test]
    fn test_mix_toward_contrast_lightens_dark_theme_text() {
        let one_dark_text: Hsla = rgb(0xdce0e5).into();
        assert_close(
            mix_toward_contrast(one_dark_text, INK_LIFT, false),
            rgb(0xe1e5e9),
        );
    }

    #[test]
    fn test_mix_toward_contrast_darkens_light_theme_text() {
        let white: Hsla = rgb(0xffffff).into();
        assert_close(mix_toward_contrast(white, 0.5, true), rgb(0x808080));
    }

    #[test]
    fn test_emphasis_on_lifted_text_matches_emphasis_on_base_text() {
        let one_dark_text: Hsla = rgb(0xdce0e5).into();
        for is_light in [false, true] {
            let lifted = mix_toward_contrast(one_dark_text, INK_LIFT, is_light);
            let emphasized =
                mix_toward_contrast(lifted, remaining_lift(INK_LIFT, EMPHASIS_LIFT), is_light);
            assert_close(
                emphasized,
                mix_toward_contrast(one_dark_text, EMPHASIS_LIFT, is_light).to_rgb(),
            );
        }
    }

    #[test]
    fn test_mix_toward_contrast_keeps_opacity() {
        let translucent = hsla(0., 0., 0.5, 0.4);
        assert!((mix_toward_contrast(translucent, INK_LIFT, false).a - 0.4).abs() < 1e-6);
    }

    #[gpui::test]
    fn test_is_enabled_asks_its_source(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            assert!(!is_enabled(cx));
            set_enabled_source(|_| true, cx);
            assert!(is_enabled(cx));
            set_enabled_source(|_| false, cx);
            assert!(!is_enabled(cx));
        });
    }
}
