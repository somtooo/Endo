use floating_panes_style::{
    CORNER_RADIUS, card_elevation, paint_shadows_around, surround, with_top_highlight,
};
pub(crate) use floating_panes_style::{gap_color, window_corner_radius};
use gpui::{
    AnyElement, App, Bounds, BoxShadow, Corners, Div, Edges, Hsla, PathBuilder, Pixels, Styled,
    Window, canvas, div, fill, point, prelude::*, px,
};
use theme::ActiveTheme as _;
use util::ResultExt as _;

use crate::{SidebarRenderState, SidebarSide};

/// Half of [`GAP`](floating_panes_style::GAP). Every card keeps this much free around itself, so that
/// two neighbors are one [`GAP`](floating_panes_style::GAP) apart, and so are a card and the edge of the
/// workspace.
const HALF_GAP: Pixels = px(4.);

/// How far a dock's resize handle sits outside of the dock, so that it is in
/// the middle of the gap next to it.
pub(crate) fn resize_handle_offset(handle_size: Pixels) -> Pixels {
    -HALF_GAP - handle_size / 2.
}

/// Makes `container` hold `content` as a floating card: rounded, clipped,
/// lifted off the workspace by a ring and a shadow, and [`HALF_GAP`] away
/// from everything around it. Docks, the editor area and a zoomed item are
/// all cards built by this function.
pub(crate) fn float<E: Styled + ParentElement>(container: E, content: AnyElement, cx: &App) -> E {
    container
        .p(HALF_GAP)
        .relative()
        .child(backdrop(cx))
        .child(
            div()
                .relative()
                .size_full()
                .rounded(CORNER_RADIUS)
                .overflow_hidden()
                .child(content),
        )
        .child(frame(cx))
}

/// The space the workspace keeps free inside its own edges, so that a surface
/// next to the window edge is one [`GAP`](floating_panes_style::GAP) away from it.
///
/// Next to the threads sidebar the workspace keeps none: the sidebar's rows
/// are already inset from its edge, and adding more would put them further
/// from the surfaces than from the window edge.
pub(crate) fn workspace_edges(sidebar: Option<SidebarRenderState>) -> Edges<Pixels> {
    let mut edges = Edges::all(HALF_GAP);
    if let Some(sidebar) = sidebar.filter(|sidebar| sidebar.open) {
        match sidebar.side {
            SidebarSide::Left => edges.left = px(0.),
            SidebarSide::Right => edges.right = px(0.),
        }
    }
    edges
}

/// The space the threads sidebar keeps free inside its own edges while panes
/// float: half a gap on every side but the one that faces the workspace,
/// where [`workspace_edges`] leaves the spacing to the cards.
pub fn sidebar_padding(side: SidebarSide) -> Edges<Pixels> {
    let mut edges = Edges::all(HALF_GAP);
    match side {
        SidebarSide::Left => edges.right = px(0.),
        SidebarSide::Right => edges.left = px(0.),
    }
    edges
}

/// Reserves `edges` inside the workspace and fills them, so that the edge of
/// the workspace looks the same as the space between two surfaces.
pub(crate) fn workspace_outset<E: Styled + ParentElement>(
    element: E,
    edges: Edges<Pixels>,
    cx: &App,
) -> E {
    element
        .pt(edges.top)
        .pr(edges.right)
        .pb(edges.bottom)
        .pl(edges.left)
        .child(
            div()
                .absolute()
                .inset_0()
                .border_t(edges.top)
                .border_r(edges.right)
                .border_b(edges.bottom)
                .border_l(edges.left)
                .border_color(gap_color(cx)),
        )
}

/// The workspace background underneath a card. The workspace does not paint
/// a background of its own when panes float. Instead this paints it under the
/// cards, and [`frame`] and [`workspace_outset`] paint [`gap_color`] around
/// them, so that every pixel gets a background exactly once and the cards of
/// translucent themes look the same as they do without floating panes.
fn backdrop(cx: &App) -> Div {
    div()
        .absolute()
        .inset(HALF_GAP)
        .rounded(CORNER_RADIUS)
        .bg(cx.theme().colors().background)
}

/// The decoration that lifts a card off the workspace. It comes after the
/// card's content, so that it covers what pokes out of the rounded corners.
fn frame(cx: &App) -> Div {
    let elevation = card_elevation(cx);
    let background = gap_color(cx);
    let shadows = elevation.shadows;

    div()
        .absolute()
        .inset_0()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    paint_surround(bounds, Edges::all(HALF_GAP), background, &shadows, window)
                },
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .inset(HALF_GAP)
                .rounded(CORNER_RADIUS)
                .border_1()
                .border_color(elevation.ring)
                .shadow(with_top_highlight(Vec::new(), elevation.highlight)),
        )
}

/// Paints the workspace background and the surface's drop shadow over
/// everything in `bounds` that is outside of the rounded surface.
///
/// GPUI can only clip to rectangles, so content that paints its own background
/// pokes out of a surface's rounded corners, and this covers it.
fn paint_surround(
    bounds: Bounds<Pixels>,
    margin: Edges<Pixels>,
    color: Hsla,
    shadows: &[BoxShadow],
    window: &mut Window,
) {
    // Between whole pixels, the fills below would only cover part of the
    // pixels they meet in, and what is underneath would show through as a
    // seam.
    let scale_factor = window.scale_factor();
    let snap = |length: Pixels| px((f32::from(length) * scale_factor).round() / scale_factor);
    let snap = |position: gpui::Point<Pixels>| point(snap(position.x), snap(position.y));
    let surface = Bounds::from_corners(
        snap(bounds.origin + point(margin.left, margin.top)),
        snap(bounds.bottom_right() - point(margin.right, margin.bottom)),
    );
    let margin = Edges {
        top: surface.top() - bounds.top(),
        right: bounds.right() - surface.right(),
        bottom: bounds.bottom() - surface.bottom(),
        left: surface.left() - bounds.left(),
    };

    for edge in surround(bounds, margin) {
        window.paint_quad(fill(edge, color));
    }
    paint_shadows_around(bounds, margin, Corners::all(CORNER_RADIUS), shadows, window);

    // How far the control points of a cubic Bézier sit from the end points of
    // the quarter circle it approximates, as a fraction of the radius.
    const QUARTER_CIRCLE: f32 = 0.5523;
    let radius = CORNER_RADIUS;
    let control = radius * (1. - QUARTER_CIRCLE);
    for (corner, x, y) in [
        (surface.origin, 1., 1.),
        (surface.top_right(), -1., 1.),
        (surface.bottom_right(), -1., -1.),
        (surface.bottom_left(), 1., -1.),
    ] {
        let mut path = PathBuilder::fill();
        path.move_to(corner + point(px(0.), radius * y));
        path.cubic_bezier_to(
            corner + point(radius * x, px(0.)),
            corner + point(px(0.), control * y),
            corner + point(control * x, px(0.)),
        );
        path.line_to(corner);
        path.close();
        if let Some(path) = path.build().log_err() {
            window.paint_path(path, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_half_gap_is_half_of_gap() {
        assert_eq!(HALF_GAP * 2., floating_panes_style::GAP);
    }
}
