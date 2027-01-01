//! Kolom teks: kursor, seleksi, tempel, dan papan ketik bahasa lain (IME).
use crate::theme::{color, palette};
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId, KeyBinding,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, PaintQuad, Pixels, Point, ShapedLine,
    SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window, actions, div, fill,
    point, prelude::*, px, relative, rgb, rgba, size,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

actions!(
    field,
    [
        Backspace,
        DeleteWord,
        Delete,
        Left,
        Right,
        WordLeft,
        WordRight,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        Paste,
        Cut,
        Copy,
        Submit,
        Cancel,
    ]
);

pub fn bind(cx: &mut App) {
    let here = Some("Field");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, here),
        KeyBinding::new("ctrl-backspace", DeleteWord, here),
        KeyBinding::new("delete", Delete, here),
        KeyBinding::new("left", Left, here),
        KeyBinding::new("right", Right, here),
        KeyBinding::new("ctrl-left", WordLeft, here),
        KeyBinding::new("ctrl-right", WordRight, here),
        KeyBinding::new("shift-left", SelectLeft, here),
        KeyBinding::new("shift-right", SelectRight, here),
        KeyBinding::new("ctrl-a", SelectAll, here),
        KeyBinding::new("home", Home, here),
        KeyBinding::new("end", End, here),
        KeyBinding::new("shift-home", SelectHome, here),
        KeyBinding::new("shift-end", SelectEnd, here),
        KeyBinding::new("ctrl-v", Paste, here),
        KeyBinding::new("ctrl-x", Cut, here),
        KeyBinding::new("ctrl-c", Copy, here),
        KeyBinding::new("enter", Submit, here),
        KeyBinding::new("escape", Cancel, here),
    ]);
}

pub enum Event {
    Changed,
    Submitted,
    Cancelled,
}

pub struct Field {
    focus: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    line: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    /// Pergeseran teks yang lebih panjang dari kolomnya.
    shift: Pixels,
    selecting: bool,
    limit: usize,
    allowed: fn(char) -> bool,
}
impl EventEmitter<Event> for Field {}

impl Field {
    pub fn new(
        placeholder: impl Into<SharedString>,
        limit: usize,
        allowed: fn(char) -> bool,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            content: "".into(),
            placeholder: placeholder.into(),
            selected: 0..0,
            reversed: false,
            marked: None,
            line: None,
            bounds: None,
            shift: px(0.),
            selecting: false,
            limit,
            allowed,
        }
    }
    pub fn set_placeholder(&mut self, text: &'static str, cx: &mut Context<Self>) {
        self.placeholder = text.into();
        cx.notify();
    }
    pub fn text(&self) -> &str {
        &self.content
    }
    /// Mengganti isi tanpa memberi tahu pendengar.
    pub fn set(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.content != text {
            self.content = self.fit(text, 0).into();
            self.selected = self.content.len()..self.content.len();
            self.marked = None;
            cx.notify();
        }
    }
    fn fit(&self, text: &str, used: usize) -> String {
        text.chars()
            .map(|c| if c.is_whitespace() { ' ' } else { c })
            .filter(|c| !c.is_control() && (self.allowed)(*c))
            .take(self.limit.saturating_sub(used))
            .collect()
    }
    fn cursor(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }
    fn move_to(&mut self, at: usize, cx: &mut Context<Self>) {
        self.selected = at..at;
        self.reversed = false;
        cx.notify();
    }
    fn select_to(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.reversed {
            self.selected.start = at
        } else {
            self.selected.end = at
        }
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
        cx.notify();
    }
    fn before(&self, at: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(index, _)| (index < at).then_some(index))
            .unwrap_or(0)
    }
    fn after(&self, at: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(index, _)| (index > at).then_some(index))
            .unwrap_or(self.content.len())
    }
    fn word_before(&self, at: usize) -> usize {
        self.content[..at]
            .trim_end()
            .rfind(char::is_whitespace)
            .map_or(0, |index| index + 1)
    }
    fn word_after(&self, at: usize) -> usize {
        let rest = &self.content[at..];
        let word = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let gap = rest[word..].len() - rest[word..].trim_start().len();
        at + word + gap
    }
    fn at_mouse(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(line)) = (&self.bounds, &self.line) else {
            return 0;
        };
        if self.content.is_empty() {
            return 0;
        }
        line.closest_index_for_x(position.x - bounds.left() + self.shift)
    }
    fn erase(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.selected = range;
        }
        self.replace_text_in_range(None, "", window, cx);
    }
    fn copy_selection(&self, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected.clone()].to_string(),
            ));
        }
    }
    fn index_of_utf16(&self, offset: usize) -> usize {
        let mut units = 0;
        for (index, c) in self.content.char_indices() {
            if units >= offset {
                return index;
            }
            units += c.len_utf16();
        }
        self.content.len()
    }
    fn to_utf16(&self, offset: usize) -> usize {
        self.content[..offset].encode_utf16().count()
    }
    fn put(&mut self, range: Option<Range<usize>>, text: &str) -> Range<usize> {
        let range = range
            .map(|r| self.index_of_utf16(r.start)..self.index_of_utf16(r.end))
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());
        let kept =
            self.content[..range.start].chars().count() + self.content[range.end..].chars().count();
        let text = self.fit(text, kept);
        self.content = [
            &self.content[..range.start],
            &text,
            &self.content[range.end..],
        ]
        .concat()
        .into();
        self.reversed = false;
        range.start..range.start + text.len()
    }
}

impl EntityInputHandler for Field {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.index_of_utf16(range.start)..self.index_of_utf16(range.end);
        actual.replace(self.to_utf16(range.start)..self.to_utf16(range.end));
        Some(self.content[range].to_string())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.to_utf16(self.selected.start)..self.to_utf16(self.selected.end),
            reversed: self.reversed,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let marked = self.marked.as_ref()?;
        Some(self.to_utf16(marked.start)..self.to_utf16(marked.end))
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placed = self.put(range, text);
        self.selected = placed.end..placed.end;
        self.marked = None;
        cx.emit(Event::Changed);
        cx.notify();
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placed = self.put(range, text);
        self.selected = placed.end..placed.end;
        self.marked = (!placed.is_empty()).then_some(placed);
        cx.emit(Event::Changed);
        cx.notify();
    }
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.line.as_ref()?;
        let x = |at| bounds.left() + line.x_for_index(self.index_of_utf16(at)) - self.shift;
        Some(Bounds::from_corners(
            point(x(range.start), bounds.top()),
            point(x(range.end), bounds.bottom()),
        ))
    }
    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.to_utf16(self.at_mouse(point)))
    }
}

struct Line(Entity<Field>);
struct Painted {
    line: ShapedLine,
    shift: Pixels,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
}
impl IntoElement for Line {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Line {
    type RequestLayoutState = ();
    type PrepaintState = Option<Painted>;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Painted> {
        let field = self.0.read(cx);
        let style = window.text_style();
        let (text, color) = if field.content.is_empty() {
            (
                field.placeholder.clone(),
                rgb(color(0x9a8f9a, 0x6e5c68)).into(),
            )
        } else {
            (field.content.clone(), style.color)
        };
        let run = |len, underline| TextRun {
            len,
            font: style.font(),
            color,
            background_color: None,
            underline,
            strikethrough: None,
        };
        let mark = UnderlineStyle {
            color: Some(color),
            thickness: px(1.),
            wavy: false,
        };
        let runs = match &field.marked {
            Some(marked) => vec![
                run(marked.start, None),
                run(marked.len(), Some(mark)),
                run(text.len() - marked.end, None),
            ],
            None => vec![run(text.len(), None)],
        }
        .into_iter()
        .filter(|run| run.len > 0)
        .collect::<Vec<_>>();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(text, font_size, &runs, None);
        let caret = line.x_for_index(field.cursor().min(line.text.len()));
        // Kursor selalu terlihat, dan teks pendek tidak pernah bergeser.
        let room = bounds.size.width - px(3.);
        let mut shift = field.shift.min((line.width - room).max(px(0.)));
        if caret - shift > room {
            shift = caret - room;
        } else if caret < shift {
            shift = caret;
        }
        let x = |at: usize| bounds.left() + line.x_for_index(at) - shift;
        let selection = (!field.selected.is_empty()).then(|| {
            fill(
                Bounds::from_corners(
                    point(x(field.selected.start).max(bounds.left()), bounds.top()),
                    point(x(field.selected.end).min(bounds.right()), bounds.bottom()),
                ),
                rgba(0xff9a3d55),
            )
        });
        let cursor = selection.is_none().then(|| {
            fill(
                Bounds::new(
                    point(bounds.left() + caret - shift, bounds.top() + px(1.)),
                    size(px(1.5), bounds.size.height - px(2.)),
                ),
                rgb(palette().accent_hover),
            )
        });
        Some(Painted {
            line,
            shift,
            cursor,
            selection,
        })
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        painted: &mut Option<Painted>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(painted) = painted.take() else {
            return;
        };
        let focus = self.0.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.0.clone()), cx);
        if let Some(selection) = painted.selection {
            window.paint_quad(selection);
        }
        let origin = point(bounds.left() - painted.shift, bounds.top());
        let _ = painted.line.paint(origin, window.line_height(), window, cx);
        if focus.is_focused(window)
            && let Some(cursor) = painted.cursor
        {
            window.paint_quad(cursor);
        }
        self.0.update(cx, |field, _| {
            field.line = Some(painted.line);
            field.bounds = Some(bounds);
            field.shift = painted.shift;
        });
    }
}

impl Focusable for Field {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        div()
            .key_context("Field")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|f, _: &Backspace, w, cx| {
                let at = f.cursor();
                f.erase(f.before(at)..at, w, cx)
            }))
            .on_action(cx.listener(|f, _: &DeleteWord, w, cx| {
                let at = f.cursor();
                f.erase(f.word_before(at)..at, w, cx)
            }))
            .on_action(cx.listener(|f, _: &Delete, w, cx| {
                let at = f.cursor();
                f.erase(at..f.after(at), w, cx)
            }))
            .on_action(cx.listener(|f, _: &Left, _, cx| {
                let at = if f.selected.is_empty() {
                    f.before(f.cursor())
                } else {
                    f.selected.start
                };
                f.move_to(at, cx)
            }))
            .on_action(cx.listener(|f, _: &Right, _, cx| {
                let at = if f.selected.is_empty() {
                    f.after(f.cursor())
                } else {
                    f.selected.end
                };
                f.move_to(at, cx)
            }))
            .on_action(
                cx.listener(|f, _: &WordLeft, _, cx| f.move_to(f.word_before(f.cursor()), cx)),
            )
            .on_action(
                cx.listener(|f, _: &WordRight, _, cx| f.move_to(f.word_after(f.cursor()), cx)),
            )
            .on_action(
                cx.listener(|f, _: &SelectLeft, _, cx| f.select_to(f.before(f.cursor()), cx)),
            )
            .on_action(
                cx.listener(|f, _: &SelectRight, _, cx| f.select_to(f.after(f.cursor()), cx)),
            )
            .on_action(cx.listener(|f, _: &SelectAll, _, cx| {
                f.move_to(0, cx);
                f.select_to(f.content.len(), cx)
            }))
            .on_action(cx.listener(|f, _: &Home, _, cx| f.move_to(0, cx)))
            .on_action(cx.listener(|f, _: &End, _, cx| f.move_to(f.content.len(), cx)))
            .on_action(cx.listener(|f, _: &SelectHome, _, cx| f.select_to(0, cx)))
            .on_action(cx.listener(|f, _: &SelectEnd, _, cx| f.select_to(f.content.len(), cx)))
            .on_action(cx.listener(|f, _: &Paste, w, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    f.replace_text_in_range(None, text.trim(), w, cx);
                }
            }))
            .on_action(cx.listener(|f, _: &Copy, _, cx| f.copy_selection(cx)))
            .on_action(cx.listener(|f, _: &Cut, w, cx| {
                f.copy_selection(cx);
                if !f.selected.is_empty() {
                    f.replace_text_in_range(None, "", w, cx);
                }
            }))
            .on_action(cx.listener(|_, _: &Submit, _, cx| cx.emit(Event::Submitted)))
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(Event::Cancelled)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|f, e: &MouseDownEvent, window, cx| {
                    window.focus(&f.focus);
                    f.selecting = true;
                    let at = f.at_mouse(e.position);
                    if e.click_count >= 2 {
                        f.move_to(0, cx);
                        f.select_to(f.content.len(), cx);
                    } else if e.modifiers.shift {
                        f.select_to(at, cx)
                    } else {
                        f.move_to(at, cx)
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|f, _, _, _| f.selecting = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|f, _, _, _| f.selecting = false),
            )
            .on_mouse_move(cx.listener(|f, e: &MouseMoveEvent, _, cx| {
                if f.selecting {
                    f.select_to(f.at_mouse(e.position), cx);
                }
            }))
            .w_full()
            .h(px(38.))
            .px_3()
            .flex()
            .items_center()
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(if focused {
                palette().accent
            } else {
                palette().border
            }))
            .bg(rgb(palette().background))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(Line(cx.entity())),
            )
    }
}

pub fn any(_: char) -> bool {
    true
}
pub fn player_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
pub fn digit(c: char) -> bool {
    c.is_ascii_digit()
}
