//! Writes performance samples to a file for `script/live-preview-perf-compare`.
//!
//! Does nothing unless `ZED_PERF_SAMPLES` names a file. The script also builds
//! this module into revisions that predate it, so it should only use APIs that
//! have been stable for a while.

use crate::STARTUP_TIME;
use anyhow::{Context as _, Result};
use editor::Editor;
use editor::display_map::{Block, DisplayRow};
use gpui::{App, Context, TaskExt as _, WeakEntity, Window};
use language::Point;
use serde::Serialize;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs::File,
    io::Write as _,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use util::ResultExt as _;

const SAMPLE_INTERVAL: Duration = Duration::from_millis(250);
const DELAY_CHECK_INTERVAL: Duration = Duration::from_millis(8);

/// `[value in nanoseconds, count]` pairs.
type Counts = Vec<[u64; 2]>;
type Delays = Rc<RefCell<BTreeMap<u64, u64>>>;
type ReadyTimes = Rc<RefCell<BTreeMap<PathBuf, f64>>>;

/// The histograms in here are totals since startup. A reader gets the numbers for
/// a period by subtracting the sample at its start from the one at its end.
#[derive(Serialize)]
struct Sample {
    unix_ms: u128,
    windows: Vec<WindowSample>,
    editors: Vec<EditorSample>,
    /// How long the main thread kept a timer waiting. Input waits just as long,
    /// but its latency is only measured from when the main thread gets to it.
    main_thread_delays: Counts,
    /// Milliseconds from startup until each file's text was loaded and laid out,
    /// and the window was ready for another frame.
    content_ready_ms: BTreeMap<PathBuf, f64>,
}

/// What an editor shows, so that a reader can tell whether its input arrived.
#[derive(Serialize)]
struct EditorSample {
    path: Option<PathBuf>,
    /// The first line on screen, from 0.
    top_line: u32,
    caret_line: u32,
    text_length: usize,
    /// Custom blocks on screen. In a Markdown file they show that the live preview
    /// is at work.
    blocks: usize,
}

#[derive(Serialize)]
struct WindowSample {
    id: u64,
    dirty_to_present: Counts,
    draw: Counts,
    input_latency: Counts,
}

pub fn init(cx: &mut App) {
    let Some(path) = std::env::var_os("ZED_PERF_SAMPLES") else {
        return;
    };
    let ready = ReadyTimes::default();
    let editors = Rc::new(RefCell::new(Vec::new()));
    cx.observe_new({
        let ready = ready.clone();
        let editors = editors.clone();
        move |editor: &mut Editor, window, cx: &mut Context<Editor>| {
            if let Some(window) = window
                && editor.mode().is_full()
            {
                editors.borrow_mut().push(cx.weak_entity());
                record_content_ready(cx.weak_entity(), ready.clone(), window);
            }
        }
    })
    .detach();

    let delays = Delays::default();
    cx.spawn({
        let delays = delays.clone();
        async move |cx| {
            loop {
                let due = Instant::now() + DELAY_CHECK_INTERVAL;
                cx.background_executor().timer(DELAY_CHECK_INTERVAL).await;
                let delay = Instant::now().saturating_duration_since(due);
                // Whole tenths of a millisecond keep the sample small.
                let delay = delay.as_micros() as u64 / 100 * 100_000;
                *delays.borrow_mut().entry(delay).or_default() += 1;
            }
        }
    })
    .detach();

    cx.spawn(async move |cx| {
        let mut file = File::create(&path)
            .with_context(|| format!("creating the performance sample file {path:?}"))?;
        loop {
            let sample = cx.update(|cx| sample(&ready, &editors.borrow(), &delays, cx))?;
            let mut line = serde_json::to_vec(&sample)?;
            line.push(b'\n');
            file.write_all(&line)?;
            cx.background_executor().timer(SAMPLE_INTERVAL).await;
        }
        #[allow(unreachable_code)]
        anyhow::Ok(())
    })
    .detach_and_log_err(cx);
}

fn record_content_ready(editor: WeakEntity<Editor>, ready: ReadyTimes, window: &Window) {
    window.on_next_frame(move |window, cx| {
        let path = editor.update(cx, |editor, cx| {
            let has_text = !editor.buffer().read(cx).read(cx).is_empty();
            (has_text && editor.last_bounds().is_some()).then(|| editor.target_file_abs_path(cx))
        });
        match path {
            Ok(None) => record_content_ready(editor, ready, window),
            Ok(Some(Some(path))) => {
                let started = STARTUP_TIME.get().copied().unwrap_or_else(Instant::now);
                ready
                    .borrow_mut()
                    .entry(path)
                    .or_insert_with(|| started.elapsed().as_secs_f64() * 1000.);
            }
            Ok(Some(None)) | Err(_) => {}
        }
    });
}

fn sample_editor(editor: &mut Editor, cx: &mut Context<Editor>) -> EditorSample {
    let snapshot = editor.display_snapshot(cx);
    let top = editor.scroll_position(cx).y as u32;
    let screen = editor.visible_line_count().unwrap_or_default().ceil() as u32;
    let bottom = (top + screen).min(snapshot.max_point().row().0 + 1);
    EditorSample {
        path: editor.target_file_abs_path(cx),
        top_line: snapshot
            .display_point_to_point(
                editor::DisplayPoint::new(DisplayRow(top), 0),
                language::Bias::Left,
            )
            .row,
        caret_line: editor.selections.newest::<Point>(&snapshot).head().row,
        text_length: snapshot.buffer_snapshot().len().0,
        blocks: snapshot
            .blocks_in_range(DisplayRow(top)..DisplayRow(bottom))
            .filter(|(_, block)| matches!(block, Block::Custom(_)))
            .count(),
    }
}

fn sample(
    ready: &ReadyTimes,
    editors: &[WeakEntity<Editor>],
    delays: &Delays,
    cx: &mut App,
) -> Result<Sample> {
    let editors = editors
        .iter()
        .filter_map(|editor| editor.update(cx, sample_editor).ok())
        .collect();
    let windows = cx
        .windows()
        .into_iter()
        .filter_map(|handle| {
            handle
                .update(cx, |_, window, _| {
                    let frames = window.frame_duration_snapshot();
                    let input = window.input_latency_snapshot();
                    macro_rules! counts {
                        ($histogram:expr) => {
                            $histogram
                                .iter_recorded()
                                .map(|step| [step.value_iterated_to(), step.count_at_value()])
                                .collect()
                        };
                    }
                    WindowSample {
                        id: handle.window_id().as_u64(),
                        dirty_to_present: counts!(frames.dirty_to_present_histogram),
                        draw: counts!(frames.draw_duration_histogram),
                        input_latency: counts!(input.latency_histogram),
                    }
                })
                .log_err()
        })
        .collect();
    Ok(Sample {
        unix_ms: SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis(),
        windows,
        editors,
        main_thread_delays: delays
            .borrow()
            .iter()
            .map(|(delay, count)| [*delay, *count])
            .collect(),
        content_ready_ms: ready.borrow().clone(),
    })
}
