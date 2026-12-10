use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Div, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, InteractiveElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, Pixels, Point, ShapedLine, Stateful, Styled,
    TextAlign, TextRun, UTF16Selection, Window, canvas, div, fill, point, px, rgba, size,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

pub(super) struct TextChanged;

#[derive(Clone, Default)]
struct Buffer {
    text: String,
    anchor: usize,
    caret: usize,
}

impl Buffer {
    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    fn move_to(&mut self, offset: usize, extend: bool) {
        self.caret = offset;
        if !extend {
            self.anchor = offset;
        }
    }
}

pub(super) struct TextInput {
    buffer: Buffer,
    focus: FocusHandle,
    marked: Option<Range<usize>>,
    undo: Vec<Buffer>,
    redo: Vec<Buffer>,
    layout: Option<Layout>,
    selecting: bool,
}

impl EventEmitter<TextChanged> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextInput {
    pub(super) fn new(text: String, cx: &mut Context<Self>) -> Self {
        let end = text.len();
        Self {
            buffer: Buffer {
                text,
                anchor: end,
                caret: end,
            },
            focus: cx.focus_handle(),
            marked: None,
            undo: Vec::new(),
            redo: Vec::new(),
            layout: None,
            selecting: false,
        }
    }

    pub(super) fn as_str(&self) -> &str {
        &self.buffer.text
    }

    pub(super) fn element(state: &Entity<Self>, wrap: bool, cx: &App) -> Stateful<Div> {
        let focus = state.read(cx).focus_handle(cx);
        let key = state.clone();
        let down = state.clone();
        let drag = state.clone();
        let up = state.clone();
        let up_out = state.clone();
        let paint = state.clone();
        let layout = state.clone();
        div()
            .id("annotation-text")
            .track_focus(&focus)
            .cursor(CursorStyle::IBeam)
            .overflow_hidden()
            .on_key_down(move |event, window, cx| {
                key.update(cx, |input, cx| input.key_down(event, window, cx));
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                down.update(cx, |input, cx| input.mouse_down(event, window, cx));
                cx.stop_propagation();
            })
            .on_mouse_move(move |event, window, cx| {
                drag.update(cx, |input, cx| {
                    if input.selecting && event.dragging() {
                        input.move_to(input.index_at(event.position), true, window, cx);
                        cx.stop_propagation();
                    }
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                if up.update(cx, |input, _| std::mem::take(&mut input.selecting)) {
                    cx.stop_propagation();
                }
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                up_out.update(cx, |input, _| input.selecting = false);
            })
            .child(
                canvas(
                    move |bounds, window, cx| Layout::new(layout.read(cx), bounds, wrap, window),
                    move |bounds, layout, window, cx| {
                        window.handle_input(
                            &focus,
                            ElementInputHandler::new(bounds, paint.clone()),
                            cx,
                        );
                        paint.update(cx, |input, cx| {
                            layout.paint(input, window, cx);
                            input.layout = Some(layout);
                        });
                    },
                )
                .size_full(),
            )
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        window.request_virtual_keyboard();
        self.selecting = true;
        let offset = self.index_at(event.position);
        if event.click_count >= 3 {
            self.select_line(offset);
        } else if event.click_count == 2 {
            self.select_word(offset);
        } else {
            self.buffer.move_to(offset, event.modifiers.shift);
        }
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn select_line(&mut self, offset: usize) {
        let text = &self.buffer.text;
        self.buffer.anchor = text[..offset].rfind('\n').map_or(0, |found| found + 1);
        self.buffer.caret = text[offset..]
            .find('\n')
            .map_or(text.len(), |found| offset + found);
    }

    fn select_word(&mut self, offset: usize) {
        if let Some((start, word)) = self
            .buffer
            .text
            .split_word_bound_indices()
            .find(|(start, word)| (*start..*start + word.len()).contains(&offset))
        {
            self.buffer.anchor = start;
            self.buffer.caret = start + word.len();
        } else {
            self.buffer.move_to(offset, false);
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let modifiers = key.modifiers;
        let shortcut = if cfg!(target_os = "macos") {
            modifiers.platform
        } else {
            modifiers.control && !modifiers.alt
        };
        let word = if cfg!(target_os = "macos") {
            modifiers.alt
        } else {
            modifiers.control
        };
        let selection = self.buffer.selection();
        let caret = self.buffer.caret;
        match key.key.as_str() {
            "a" if shortcut => {
                self.buffer.anchor = 0;
                self.move_to(self.buffer.text.len(), true, window, cx);
            }
            "c" | "x" if shortcut => {
                if !selection.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.buffer.text[selection].to_owned(),
                    ));
                    if key.key == "x" {
                        self.replace_text_in_range(None, "", window, cx);
                    }
                }
            }
            "v" if shortcut => {
                if let Some(item) = cx.read_from_clipboard() {
                    self.paste(item, window, cx);
                }
            }
            "z" if shortcut => self.restore_history(modifiers.shift, window, cx),
            "y" if shortcut && !cfg!(target_os = "macos") => self.restore_history(true, window, cx),
            "enter" if !shortcut => self.replace_text_in_range(None, "\n", window, cx),
            "backspace" | "delete" => {
                let range = self.marked.clone().unwrap_or_else(|| {
                    if selection.is_empty() {
                        let offset = self.horizontal_offset(key.key == "delete", word);
                        offset.min(caret)..offset.max(caret)
                    } else {
                        selection
                    }
                });
                if !range.is_empty() {
                    self.replace(range, "");
                    self.marked = None;
                    self.changed(window, cx);
                }
            }
            "left" | "right" => {
                let forward = key.key == "right";
                let offset = if !modifiers.shift && !selection.is_empty() {
                    if forward {
                        selection.end
                    } else {
                        selection.start
                    }
                } else if cfg!(target_os = "macos") && modifiers.platform {
                    self.line_edge(forward)
                } else {
                    self.horizontal_offset(forward, word)
                };
                self.move_to(offset, modifiers.shift, window, cx);
            }
            "up" | "down" => {
                let offset = self.layout.as_ref().map_or(caret, |layout| {
                    let position = layout.position(caret);
                    let delta = if key.key == "up" {
                        -layout.line_height
                    } else {
                        layout.line_height
                    };
                    layout.index_at(point(
                        position.x,
                        position.y + delta + layout.line_height / 2.,
                    ))
                });
                self.move_to(offset, modifiers.shift, window, cx);
            }
            "home" | "end" => {
                let end = key.key == "end";
                let offset = if shortcut {
                    if end { self.buffer.text.len() } else { 0 }
                } else {
                    self.line_edge(end)
                };
                self.move_to(offset, modifiers.shift, window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn horizontal_offset(&self, forward: bool, word: bool) -> usize {
        let text = &self.buffer.text;
        let caret = self.buffer.caret;
        if word && forward {
            text.unicode_word_indices()
                .map(|(start, word)| start + word.len())
                .find(|&end| end > caret)
                .unwrap_or(text.len())
        } else if word {
            text.unicode_word_indices()
                .map(|(start, _)| start)
                .take_while(|&start| start < caret)
                .last()
                .unwrap_or(0)
        } else if forward {
            text.grapheme_indices(true)
                .find(|&(offset, _)| offset > caret)
                .map_or(text.len(), |(offset, _)| offset)
        } else {
            text.grapheme_indices(true)
                .rev()
                .find(|&(offset, _)| offset < caret)
                .map_or(0, |(offset, _)| offset)
        }
    }

    fn line_edge(&self, end: bool) -> usize {
        self.layout.as_ref().map_or(self.buffer.caret, |layout| {
            let row = layout.row_at_index(self.buffer.caret);
            if end { row.end() } else { row.start }
        })
    }

    fn index_at(&self, point: Point<Pixels>) -> usize {
        self.layout
            .as_ref()
            .map_or(self.buffer.caret, |layout| layout.index_at(point))
    }

    fn move_to(&mut self, offset: usize, extend: bool, window: &Window, cx: &mut Context<Self>) {
        self.buffer.move_to(offset, extend);
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn replacement_range(&self, utf16: Option<Range<usize>>) -> Range<usize> {
        utf16
            .map(|range| self.byte_range(range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.buffer.selection())
    }

    fn byte_range(&self, range: Range<usize>) -> Range<usize> {
        byte_offset(&self.buffer.text, range.start)
            ..byte_offset(&self.buffer.text, range.end.max(range.start))
    }

    fn to_utf16(&self, range: Range<usize>) -> Range<usize> {
        self.buffer.text[..range.start].encode_utf16().count()
            ..self.buffer.text[..range.end].encode_utf16().count()
    }

    fn replace(&mut self, range: Range<usize>, text: &str) {
        if self.marked.is_none() && self.buffer.text[range.clone()] != *text {
            if self.undo.len() == 100 {
                self.undo.remove(0);
            }
            self.undo.push(self.buffer.clone());
            self.redo.clear();
        }
        self.buffer.text.replace_range(range.clone(), text);
        self.buffer.move_to(range.start + text.len(), false);
    }

    fn restore_history(&mut self, redo: bool, window: &Window, cx: &mut Context<Self>) {
        let (source, target) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(buffer) = source.pop() {
            target.push(std::mem::replace(&mut self.buffer, buffer));
            self.marked = None;
            self.changed(window, cx);
        }
    }

    fn changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.layout = None;
        window.notify_text_input_changed(&self.focus);
        cx.emit(TextChanged);
        cx.notify();
    }
}

fn byte_offset(text: &str, utf16: usize) -> usize {
    let mut remaining = utf16;
    for (offset, ch) in text.char_indices() {
        let Some(next) = remaining.checked_sub(ch.len_utf16()) else {
            return offset;
        };
        remaining = next;
    }
    text.len()
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.byte_range(range);
        *actual = Some(self.to_utf16(range.clone()));
        Some(self.buffer.text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.to_utf16(self.buffer.selection()),
            reversed: self.buffer.caret < self.buffer.anchor,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.byte_range(range);
        self.buffer.anchor = range.start;
        self.move_to(range.end, true, window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.text.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|range| self.to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.replacement_range(range);
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        self.replace(range, &text);
        self.marked = None;
        self.changed(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.replacement_range(range);
        let start = range.start;
        self.replace(range, text);
        self.marked = (!text.is_empty()).then_some(start..start + text.len());
        if let Some(selected) = selected {
            self.buffer.anchor = start + byte_offset(text, selected.start);
            self.buffer.caret = start + byte_offset(text, selected.end);
        }
        self.changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.layout.as_ref()?;
        let range = self.byte_range(range);
        let start = layout.position(range.start);
        let end = layout.position(range.end);
        Some(if start.y == end.y {
            line_rect(start, end.x, layout.line_height)
        } else {
            Bounds::new(start, size(px(1.), layout.line_height))
        })
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let offset = self.layout.as_ref()?.index_at(point);
        Some(self.buffer.text[..offset].encode_utf16().count())
    }
}

struct Row {
    start: usize,
    line: ShapedLine,
    y: Pixels,
}

impl Row {
    fn end(&self) -> usize {
        self.start + self.line.text.len()
    }
}

struct Layout {
    rows: Vec<Row>,
    origin: Point<Pixels>,
    line_height: Pixels,
    caret_color: gpui::Hsla,
}

impl Layout {
    fn new(input: &TextInput, bounds: Bounds<Pixels>, wrap: bool, window: &Window) -> Self {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = window.line_height().max(px(1.));
        let text = &input.buffer.text;
        let run = TextRun {
            len: text.len(),
            font: style.font(),
            color: style.color,
            ..Default::default()
        };
        let text_system = window.text_system();
        let wrapped = text_system
            .shape_text(
                text.clone().into(),
                font_size,
                std::slice::from_ref(&run),
                wrap.then_some(bounds.size.width),
                None,
            )
            .unwrap_or_default();
        let mut rows = Vec::new();
        let mut line_start = 0;
        let mut y = px(0.);
        for line in &wrapped {
            let end = line_start + line.len();
            let mut start = line_start;
            let breaks = line.wrap_boundaries().iter().map(|boundary| {
                line_start + line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix].index
            });
            for stop in breaks
                .filter(|&stop| stop > line_start && stop < end)
                .chain([end])
            {
                if stop < start {
                    continue;
                }
                let row = &text[start..stop];
                let line = text_system.shape_line(
                    row.to_owned().into(),
                    font_size,
                    &[TextRun {
                        len: row.len(),
                        ..run.clone()
                    }],
                    None,
                );
                rows.push(Row { start, line, y });
                start = stop;
                y += line_height;
            }
            line_start = end + 1;
        }
        if rows.is_empty() {
            rows.push(Row {
                start: 0,
                line: text_system.shape_line("".into(), font_size, &[], None),
                y: px(0.),
            });
        }
        let mut layout = Self {
            rows,
            origin: bounds.origin,
            line_height,
            caret_color: style.color,
        };
        let caret = layout.position(input.buffer.caret) - bounds.origin;
        layout.origin.x -= (caret.x + px(1.) - bounds.size.width).max(px(0.));
        layout.origin.y -= (caret.y + line_height - bounds.size.height).max(px(0.));
        layout
    }

    fn row_at_index(&self, index: usize) -> &Row {
        &self.rows[self
            .rows
            .partition_point(|row| row.start <= index)
            .saturating_sub(1)]
    }

    fn position(&self, index: usize) -> Point<Pixels> {
        let row = self.row_at_index(index);
        self.origin
            + point(
                row.line.x_for_index(index.min(row.end()) - row.start),
                row.y,
            )
    }

    fn index_at(&self, at: Point<Pixels>) -> usize {
        let local = at - self.origin;
        if local.y < px(0.) {
            return 0;
        }
        let row = &self.rows[self
            .rows
            .partition_point(|row| row.y <= local.y)
            .saturating_sub(1)];
        if local.y >= row.y + self.line_height {
            row.end()
        } else {
            row.start + row.line.closest_index_for_x(local.x)
        }
    }

    fn paint(&self, input: &TextInput, window: &mut Window, cx: &mut App) {
        let selection = input.buffer.selection();
        for row in &self.rows {
            let origin = self.origin + point(px(0.), row.y);
            let start = selection.start.max(row.start);
            let end = selection.end.min(row.end());
            if start < end {
                let left = origin.x + row.line.x_for_index(start - row.start);
                let right = origin.x + row.line.x_for_index(end - row.start);
                window.paint_quad(fill(
                    line_rect(point(left, origin.y), right, self.line_height),
                    rgba(0x377de780),
                ));
            }
            let _ = row
                .line
                .paint(origin, self.line_height, TextAlign::Left, None, window, cx);
            if let Some(marked) = &input.marked {
                let start = marked.start.max(row.start);
                let end = marked.end.min(row.end());
                if start < end {
                    let left = origin.x + row.line.x_for_index(start - row.start);
                    let right = origin.x + row.line.x_for_index(end - row.start);
                    let y = origin.y + self.line_height - px(1.);
                    window.paint_quad(fill(
                        line_rect(point(left, y), right, px(1.)),
                        self.caret_color,
                    ));
                }
            }
        }
        if selection.is_empty() && input.focus.is_focused(window) {
            let caret = self.position(input.buffer.caret);
            window.paint_quad(fill(
                Bounds::new(caret, size(px(1.), self.line_height)),
                self.caret_color,
            ));
        }
    }
}

fn line_rect(start: Point<Pixels>, end_x: Pixels, height: Pixels) -> Bounds<Pixels> {
    Bounds::new(
        point(start.x.min(end_x), start.y),
        size((end_x - start.x).abs().max(px(1.)), height),
    )
}
