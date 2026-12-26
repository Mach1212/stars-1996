//! The controls of a dialog, laid out by the original's templates.

use stars_formats::resources::window::{Class, Dialog, Place};

use super::look::{
    arrow_button, mark, marked_text, push_button, Arrow, State, ACTIVE, BAR, CREAM, FACE, HILITE,
    SHADOW, TEXT,
};
use super::memo::Memo;
use super::scroll::Scroll;
use super::Frame;
use crate::gfx::{Canvas, Color, Font, Paint, Pattern, Point, Rect, Size};
use crate::input::{Button, Event, Input, Key};

const LINE: i32 = 13;
const DISABLED: u32 = 0x0800_0000;
const VISIBLE: u32 = 0x1000_0000;
const GROUP: u32 = 0x0002_0000;
const TAB_STOP: u32 = 0x0001_0000;
const SCROLLS_ACROSS: u32 = 0x0010_0000;
const SCROLLS_DOWN: u32 = 0x0020_0000;
const MULTI_LINE: u32 = 0x4;

/// `IDOK` and `IDCANCEL`.
pub const OK: u16 = 1;
pub const CANCEL: u16 = 2;
/// The Help button of every dialog.
pub const HELP: u16 = 118;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Edit {
    text: Vec<char>,
    /// Where the next letter goes, and where what is selected ends.
    cursor: usize,
    other_end: usize,
    /// The first letter shown, of a text that is wider than its field.
    first: usize,
    pub limit: usize,
    secret: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct List {
    pub items: Vec<String>,
    pub selected: Option<usize>,
    /// Which items are selected, in a list where several can be.
    pub marked: Option<Vec<bool>>,
    /// How high an item is.
    pub line: i32,
    pub scroll: Scroll,
    /// Whether the window draws its items whole, selection and all.
    pub owner_drawn: bool,
    /// Whether the bar stays, disabled, when everything fits (`LBS_DISABLENOSCROLL`).
    pub bar_always: bool,
    /// Whether a press below the last item takes that one, where other lists do nothing.
    pub below_is_last: bool,
    /// What was chosen before the press that is still held: the dialog hears of another choice when
    /// the button comes up.
    before: Option<Option<usize>>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Combo {
    pub list: List,
    pub open: bool,
    /// Whether what is chosen stands on the face of the dialog, for those that tell Windows so,
    /// and not on white.
    pub on_face: bool,
    /// How high it is with its list.
    full: i32,
    /// The line of the dropped list the held mouse is level with, and whether the pointer is in
    /// the list: Windows chooses the line only when the mouse is let go there.
    tracked: Option<(usize, bool)>,
    /// Whether a key moved the choice while the list was dropped: Windows draws dots around it
    /// from then on.
    moved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Push {
        default: bool,
    },
    Check(bool),
    Radio(bool),
    Group,
    Label(Align),
    Edit(Edit),
    /// A field of several lines.
    Memo(Memo),
    List(List),
    Combo(Combo),
    /// Something the window draws itself.
    Blank,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    pub id: u16,
    pub area: Rect,
    pub text: String,
    pub kind: Kind,
    /// What the caption of a box or a choice is written in.
    pub font: Font,
    pub visible: bool,
    pub enabled: bool,
    starts_group: bool,
    tab_stop: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// A button was pressed, or a box or a choice changed.
    Clicked,
    /// Another item was selected, or the text changed.
    Changed,
    Double,
}

/// What the player did, and to which control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Act {
    pub id: u16,
    pub what: What,
}

/// The controls of a dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    pub size: Size,
    pub controls: Vec<Control>,
    /// What the buttons stand on: [`HILITE`] as Windows has it, or [`FACE`] in the few dialogs
    /// that say so.
    pub paper: Color,
    /// Whether the dialog stays open beside the main window. Then nothing of Windows reads its
    /// keys before the control that has the keyboard, so Tab, Enter and Escape do nothing, and
    /// which button looks like the one Enter presses is settled only as the window comes into use.
    pub beside: bool,
    focus: Option<usize>,
    /// The buttons that go on looking like the one Enter presses after the program moved the
    /// keyboard itself, as Windows leaves them until the keyboard moves again: mostly one, none
    /// when the look was given up to a button that is disabled, and two once the player presses
    /// the button that has the keyboard.
    left_default: Option<Vec<usize>>,
    /// Whether the dialog's own default button looks like it beside the button that has the
    /// keyboard: Windows has it so from when a dialog opens until the keyboard moves.
    own_default_too: bool,
    /// The control the mouse went down on, and whether the pointer is still on it.
    held: Option<(usize, bool)>,
    /// The last key was the marked letter of a control: what it writes is then for nobody.
    took_letter: bool,
}

/// Where the frame of a dialog opens for its inside to begin at a point of its owner's inside, as
/// the original puts a dialog whose template is at its owner's corner; the desk keeps the frame on
/// the screen, as Windows does.
#[must_use]
pub fn owned_corner(inside: Point) -> Point {
    let (side, top, _) = Frame::Dialog.margins();
    Point::new(inside.x - side, inside.y - top)
}

/// A place in dialog units, in pixels.
#[must_use]
pub fn from_units(place: Place) -> Rect {
    let round = |value: i16, by: i32| (i32::from(value) * by * 2 + 8) >> 4;
    // A letter of the font of dialogs is 7 pixels wide on average and 13 high.
    let (x, y) = (round(place.x, 14), round(place.y, 13));
    Rect::at(x, y, round(place.width, 14), round(place.height, 13))
}

impl Form {
    #[must_use]
    pub fn new(dialog: &Dialog) -> Self {
        let frame = from_units(dialog.place);
        let controls = dialog.controls.iter().map(control).collect();
        let mut form = Self {
            size: Size::new(frame.width(), frame.height()),
            controls,
            paper: HILITE,
            beside: false,
            focus: None,
            left_default: None,
            own_default_too: false,
            held: None,
            took_letter: false,
        };
        form.focus_next(false);
        form.own_default_too = true;
        form
    }

    /// # Panics
    /// When the template has no such control, because the program is made for the templates it uses.
    #[must_use]
    pub fn get(&self, id: u16) -> &Control {
        let found = self.controls.iter().find(|c| c.id == id);
        found.unwrap_or_else(|| panic!("there is no control {id:#x}"))
    }

    /// # Panics
    /// As [`Self::get`].
    pub fn get_mut(&mut self, id: u16) -> &mut Control {
        let found = self.controls.iter_mut().find(|c| c.id == id);
        found.unwrap_or_else(|| panic!("there is no control {id:#x}"))
    }

    pub fn show(&mut self, id: u16, visible: bool) {
        self.get_mut(id).visible = visible;
    }

    pub fn enable(&mut self, id: u16, enabled: bool) {
        self.get_mut(id).enabled = enabled;
    }

    #[must_use]
    pub fn is_checked(&self, id: u16) -> bool {
        matches!(self.get(id).kind, Kind::Check(true) | Kind::Radio(true))
    }

    pub fn check(&mut self, id: u16, checked: bool) {
        match &mut self.get_mut(id).kind {
            Kind::Check(on) => *on = checked,
            Kind::Radio(_) if checked => {
                let at = self.index(id);
                self.choose(at);
            }
            Kind::Radio(on) => *on = false,
            _ => {}
        }
    }

    /// What is written in a field, or on anything else.
    #[must_use]
    pub fn text(&self, id: u16) -> String {
        let control = self.get(id);
        match &control.kind {
            Kind::Edit(edit) => edit.text.iter().collect(),
            Kind::Memo(memo) => memo.text(),
            _ => control.text.clone(),
        }
    }

    pub fn set_text(&mut self, id: u16, text: &str) {
        let control = self.get_mut(id);
        match &mut control.kind {
            Kind::Edit(edit) => {
                edit.text = text.chars().collect();
                (edit.other_end, edit.cursor, edit.first) = (0, edit.text.len(), 0);
            }
            Kind::Memo(memo) => memo.set_text(text),
            _ => control.text = text.to_string(),
        }
        self.reveal_caret();
    }

    /// # Panics
    /// When the control is not a field of several lines.
    #[must_use]
    pub fn memo(&self, id: u16) -> &Memo {
        match &self.get(id).kind {
            Kind::Memo(memo) => memo,
            _ => panic!("control {id:#x} is not a field of several lines"),
        }
    }

    /// # Panics
    /// When the control is not a field of several lines.
    pub fn memo_mut(&mut self, id: u16) -> &mut Memo {
        match &mut self.get_mut(id).kind {
            Kind::Memo(memo) => memo,
            _ => panic!("control {id:#x} is not a field of several lines"),
        }
    }

    /// Gives a field of several lines another place, as a dialog that changes size does.
    pub fn place_memo(&mut self, id: u16, area: Rect) {
        let control = self.get_mut(id);
        control.area = area;
        if let Kind::Memo(memo) = &mut control.kind {
            memo.settle(area.grow(-1, -1));
        }
    }

    /// How many letters fit into a field.
    pub fn limit(&mut self, id: u16, limit: usize) {
        if let Kind::Edit(edit) = &mut self.get_mut(id).kind {
            edit.limit = limit;
        }
    }

    /// # Panics
    /// When the control is not a list.
    #[must_use]
    pub fn list(&self, id: u16) -> &List {
        match &self.get(id).kind {
            Kind::List(list) | Kind::Combo(Combo { list, .. }) => list,
            _ => panic!("control {id:#x} is not a list"),
        }
    }

    /// # Panics
    /// As [`Self::list`].
    pub fn list_mut(&mut self, id: u16) -> &mut List {
        match &mut self.get_mut(id).kind {
            Kind::List(list) | Kind::Combo(Combo { list, .. }) => list,
            _ => panic!("control {id:#x} is not a list"),
        }
    }

    /// Puts a list that drops down somewhere else. Like Windows it takes the place with the list
    /// dropped.
    pub fn place_combo(&mut self, id: u16, dropped: Rect) {
        let control = self.get_mut(id);
        control.area = Rect::at(dropped.left, dropped.top, dropped.width(), LINE + 7);
        if let Kind::Combo(combo) = &mut control.kind {
            combo.full = dropped.height();
        }
    }

    pub fn fill(&mut self, id: u16, items: Vec<String>, selected: Option<usize>) {
        let area = self.get(id).area;
        let kind = &mut self.get_mut(id).kind;
        let height = match kind {
            Kind::Combo(combo) => combo.list_height(area),
            _ => area.height(),
        };
        if let Kind::List(list) | Kind::Combo(Combo { list, .. }) = kind {
            list.fill(items, selected, height);
        }
    }

    /// How high a list is with its dropped-down part.
    pub fn drop_height(&mut self, id: u16, full: i32) {
        if let Kind::Combo(combo) = &mut self.get_mut(id).kind {
            combo.full = full;
        }
    }

    /// What is chosen in a list, as far as the dialog was told: not yet what the held mouse is on.
    #[must_use]
    pub fn selected(&self, id: u16) -> Option<usize> {
        let list = self.list(id);
        list.before.unwrap_or(list.selected)
    }

    /// The list that is dropped down, which then takes the mouse before anything under it.
    #[must_use]
    pub fn dropped(&self) -> Option<u16> {
        let open = |kind: &Kind| matches!(kind, Kind::Combo(combo) if combo.open);
        let mut controls = self.controls.iter();
        controls.find(|c| open(&c.kind)).map(|c| c.id)
    }

    #[must_use]
    pub fn focused(&self) -> Option<u16> {
        self.focus.map(|at| self.controls[at].id)
    }

    pub fn focus(&mut self, id: u16) {
        let at = self.index(id);
        self.focus_on(at);
        self.reveal_caret();
    }

    fn index(&self, id: u16) -> usize {
        self.controls.iter().position(|c| c.id == id).unwrap_or(0)
    }

    fn focus_on(&mut self, at: usize) {
        if self.focus != Some(at) {
            self.close_combos();
            if !self.beside {
                self.settle();
            }
        }
        self.focus = Some(at);
        if let Kind::Edit(edit) = &mut self.controls[at].kind {
            (edit.other_end, edit.cursor) = (0, edit.text.len());
        }
    }

    fn focus_next(&mut self, back: bool) {
        let count = self.controls.len();
        let start = self
            .focus
            .unwrap_or(if back { 0 } else { count.max(1) - 1 });
        let steps = (1..=count).map(|i| if back { count - i } else { i });
        let mut around = steps.map(|step| (start + step) % count.max(1));
        let next = around.find(|at| {
            let control = &self.controls[*at];
            let chosen = !matches!(control.kind, Kind::Radio(false)) || !self.has_choice(*at);
            // A choice that is on takes the keyboard whether or not its template says so, as
            // Windows gives it the tab stop when it is checked.
            let stop = control.tab_stop || control.kind == Kind::Radio(true);
            stop && control.visible && control.enabled && chosen
        });
        if let Some(at) = next {
            self.focus_on(at);
        }
    }

    /// Gives the keyboard to the first control that takes it, as a dialog does when it opens; for
    /// after the choices were set.
    pub fn focus_first(&mut self) {
        let (before, own_default_too) = (self.focus.take(), self.own_default_too);
        self.focus_next(false);
        self.own_default_too = own_default_too && self.focus == before;
        self.reveal_caret();
    }

    /// Gives the keyboard to the first control that takes it the way Windows does when a program
    /// sets the focus to the dialog itself, as some of the original's do after an order of
    /// theirs: the button that looked like the one Enter presses goes on looking so, and Enter
    /// presses the dialog's own, until the keyboard moves again. After a window above the dialog
    /// closed, [`Self::settle`] comes first.
    pub fn refocus(&mut self) {
        let looked = self.default_looks();
        self.focus_first();
        self.left_default = (!looked.is_empty()).then_some(looked);
    }

    /// Gives the keyboard to a control as a program does that sets the focus itself: Windows
    /// leaves the look of the button Enter presses where it was, be that on a button that is
    /// disabled by now and shows none, until the player moves the keyboard.
    pub fn hand_keyboard(&mut self, id: u16) {
        let looked = self.styled();
        self.focus(id);
        (self.left_default, self.own_default_too) = (Some(looked), false);
    }

    /// For a dialog that opens without giving the keyboard to a control itself (it answers
    /// `WM_INITDIALOG` with no): Windows gives it to the first one, and the dialog's own button goes
    /// on looking like the one Enter presses until the keyboard moves.
    pub fn keep_own_default(&mut self) {
        self.left_default = self.own_default().map(|own| vec![own]);
    }

    /// The dialog is in use again after a window above it closed: the button with the keyboard
    /// is the one that looks like Enter presses it.
    pub fn settle(&mut self) {
        self.left_default = None;
        self.own_default_too = false;
    }

    /// Another window came into use: a list that is dropped closes, and the look of the default
    /// button is settled for when this one is in use again.
    pub fn rest(&mut self) {
        self.close_combos();
        self.settle();
        let looked = self.default_looks();
        self.left_default = (!looked.is_empty()).then_some(looked);
    }

    /// Makes a button look like the one Enter presses wherever the keyboard is, until it moves:
    /// Windows does when the button that has the keyboard is disabled.
    pub fn leave_default(&mut self, id: u16) {
        self.left_default = Some(vec![self.index(id)]);
    }

    /// Whether the keyboard reaches the dialog. Windows leaves it on a control that is disabled or
    /// hidden under it, where no key does anything until the mouse moves it.
    #[must_use]
    pub fn hears_keys(&self) -> bool {
        let usable = |at: usize| self.controls[at].enabled && self.controls[at].visible;
        self.focus.is_none_or(usable)
    }

    /// The controls that belong together, in their order: from one that starts a group to the next
    /// that does. Those before the first such control go with the last ones of the dialog.
    fn group(&self, at: usize) -> Vec<usize> {
        let count = self.controls.len();
        let starts = |i: &usize| self.controls[*i].starts_group;
        let mut before = (0..count).map(|step| (at + count - step) % count);
        let start = before.find(starts).unwrap_or(0);
        let after = (1..count).map(|step| (start + step) % count);
        let rest = after.take_while(|i| !starts(i));
        std::iter::once(start).chain(rest).collect()
    }

    fn has_choice(&self, at: usize) -> bool {
        let mut group = self.group(at).into_iter();
        group.any(|i| self.controls[i].kind == Kind::Radio(true))
    }

    fn choose(&mut self, at: usize) {
        for i in self.group(at) {
            if let Kind::Radio(on) = &mut self.controls[i].kind {
                *on = i == at;
            }
        }
    }

    /// Whether the list that is dropped, or its field, takes a press at a place.
    #[must_use]
    pub fn drops_over(&self, at: Point) -> bool {
        self.controls.iter().any(|control| match &control.kind {
            Kind::Combo(combo) if combo.open => {
                control.area.contains(at) || combo.drop(control.area).contains(at)
            }
            _ => false,
        })
    }

    pub fn close_combos(&mut self) {
        for control in &mut self.controls {
            if let Kind::Combo(combo) = &mut control.kind {
                combo.close();
            }
        }
    }

    pub fn draw(&self, canvas: &mut Canvas) {
        self.draw_items(canvas, &mut plain_item);
    }

    /// Draws the controls, with the items of its lists drawn by `item`.
    pub fn draw_items(&self, canvas: &mut Canvas, item: &mut dyn FnMut(&mut Canvas, &Item)) {
        let shown = |c: &&Control| c.visible;
        let groups = self.controls.iter().filter(shown);
        for control in groups.filter(|c| c.kind == Kind::Group) {
            group_box(canvas, control.area, &control.text);
        }
        let in_use = !canvas.is_idle();
        let default = if in_use { self.styled() } else { Vec::new() };
        for (at, control) in self.controls.iter().enumerate() {
            if control.visible {
                let state = State {
                    focused: in_use && self.focus == Some(at) && control.enabled,
                    down: self.held == Some((at, true)),
                    disabled: !control.enabled,
                    default: default.contains(&at),
                };
                control.draw(canvas, state, self.paper, item);
            }
        }
        for control in self.controls.iter().filter(shown) {
            if let Kind::Combo(combo) = &control.kind {
                if combo.open {
                    let drop = combo.drop(control.area);
                    let (chosen, dotted) = match combo.tracked {
                        Some((line, inside)) => (inside.then_some(line), Some(line)),
                        None => {
                            let chosen = combo.list.selected;
                            (chosen, chosen.filter(|_| combo.moved))
                        }
                    };
                    let list = &combo.list;
                    list.draw_as(canvas, drop, control.id, chosen, dotted, item);
                }
            }
        }
    }

    /// Makes another button the one that Enter presses.
    pub fn set_default(&mut self, id: u16) {
        for control in &mut self.controls {
            if let Kind::Push { default } = &mut control.kind {
                *default = control.id == id;
            }
        }
    }

    /// The button of the dialog's own that Enter presses.
    fn own_default(&self) -> Option<usize> {
        let default = |c: &Control| c.kind == Kind::Push { default: true };
        self.controls.iter().position(default)
    }

    fn is_push(&self, at: usize) -> bool {
        matches!(self.controls[at].kind, Kind::Push { .. })
    }

    /// The buttons that look like the one Enter presses: those the look was left on, or else the
    /// one with the keyboard, or the dialog's own.
    fn default_looks(&self) -> Vec<usize> {
        let follows = || self.focus.filter(|at| self.is_push(*at));
        match &self.left_default {
            Some(left) => left.clone(),
            None => follows()
                .or_else(|| self.own_default())
                .into_iter()
                .collect(),
        }
    }

    /// The same with the dialog's own, while that looks so beside them.
    fn styled(&self) -> Vec<usize> {
        let mut looks = self.default_looks();
        let own = self.own_default().filter(|_| self.own_default_too);
        looks.extend(own.filter(|own| !looks.contains(own)));
        looks
    }

    /// The button that Enter presses: the one with the keyboard when it looks like it, and the
    /// dialog's own otherwise.
    fn default_button(&self) -> Option<usize> {
        let looks = self.default_looks();
        let focus = self.focus.filter(|at| looks.contains(at));
        focus.or_else(|| self.own_default())
    }

    /// What Windows makes of the look when the player gives the keyboard to a button: `before`
    /// had it, and `looked` did look like the one Enter presses. The button that has the keyboard
    /// already takes the look beside those that have it. One that had the look without the
    /// keyboard gives it up to the dialog's own, or to none while that is disabled.
    fn check_default(&mut self, before: Option<usize>, mut looked: Vec<usize>) {
        let Some(at) = self.focus.filter(|at| !self.beside && self.is_push(*at)) else {
            return;
        };
        match (before == Some(at), looked.contains(&at)) {
            (true, false) => looked.push(at),
            (false, true) => {
                let own = self.own_default();
                looked = own
                    .filter(|own| self.controls[*own].enabled)
                    .into_iter()
                    .collect();
            }
            _ => return,
        }
        (self.left_default, self.own_default_too) = (Some(looked), false);
    }

    pub fn handle(&mut self, input: &Input) -> Option<Act> {
        let act = match input.event {
            Event::Press(Button::Left) | Event::Double(Button::Left) => self.press(input),
            Event::Key(key) => self.key(key, input),
            Event::Text(letter) => self.write(letter),
            Event::Release(_) | Event::Move | Event::Tick | Event::Wheel(_) => self.follow(input),
            Event::Press(_) | Event::Double(_) => None,
        };
        self.reveal_caret();
        act
    }

    /// Scrolls the field that has the keyboard so that its caret is in it.
    fn reveal_caret(&mut self) {
        let Some(control) = self.focus.map(|at| &mut self.controls[at]) else {
            return;
        };
        let inside = control.area.width() - 2;
        match &mut control.kind {
            Kind::Edit(edit) => edit.reveal(inside),
            Kind::Memo(memo) => memo.reveal(control.area.grow(-1, -1)),
            _ => {}
        }
    }

    fn press(&mut self, input: &Input) -> Option<Act> {
        let open = |c: &Control| matches!(&c.kind, Kind::Combo(combo) if combo.open);
        if let Some(at) = self.controls.iter().position(open) {
            let control = &mut self.controls[at];
            let area = control.area;
            if let Kind::Combo(combo) = &mut control.kind {
                let drop = combo.drop(area);
                if drop.contains(input.at) {
                    combo.press_list(input, drop);
                    self.held = Some((at, false));
                    return None;
                }
                combo.close();
                if area.contains(input.at) {
                    return None;
                }
            }
        }
        let hit = |c: &Control| c.visible && c.enabled && c.takes(input.at);
        let at = self.controls.iter().position(hit)?;
        let (before, looked) = (self.focus, self.styled());
        let nowhere = !self.hears_keys();
        self.focus_on(at);
        if nowhere && !self.is_push(at) {
            // Windows moves the look only from a control that has the keyboard.
            self.left_default = Some(looked);
        } else {
            self.check_default(before, looked);
        }
        self.held = Some((at, true));
        let id = self.controls[at].id;
        let area = self.controls[at].area;
        match &mut self.controls[at].kind {
            Kind::Edit(edit) => {
                edit.cursor = edit.letter_at(input.at.x - area.left - 3);
                edit.other_end = edit.cursor;
                None
            }
            Kind::Memo(memo) => {
                memo.press(input, area.grow(-1, -1));
                None
            }
            Kind::List(list) => {
                list.press(input, area);
                let on_item = list.item_at(input.at, area).is_some();
                if input.event == Event::Double(Button::Left) && on_item {
                    // It is done with the press: the list does not follow the mouse after that.
                    self.held = None;
                    list.before = None;
                    return Some(Act {
                        id,
                        what: What::Double,
                    });
                }
                if !on_item && !list.scroll.is_held() {
                    self.held = None;
                }
                None
            }
            Kind::Combo(combo) => {
                combo.drop_down();
                None
            }
            _ => None,
        }
    }

    fn follow(&mut self, input: &Input) -> Option<Act> {
        if let Event::Wheel(notches) = input.event {
            let open = |c: &&mut Control| match &c.kind {
                Kind::List(_) | Kind::Memo(_) => c.visible && c.area.contains(input.at),
                Kind::Combo(combo) => combo.open,
                _ => false,
            };
            let control = self.controls.iter_mut().find(open)?;
            let area = control.area;
            match &mut control.kind {
                Kind::List(list) | Kind::Combo(Combo { list, .. }) => {
                    list.scroll.go(list.scroll.at - notches * 3);
                }
                Kind::Memo(memo) => memo.follow(input, area.grow(-1, -1)),
                _ => {}
            }
            return None;
        }
        let (at, _) = self.held?;
        let control = &mut self.controls[at];
        let (id, area) = (control.id, control.area);
        let inside = control.takes(input.at);
        let act = |what| Some(Act { id, what });
        match &mut control.kind {
            Kind::Edit(edit) => {
                if input.event == Event::Move {
                    edit.cursor = edit.letter_at(input.at.x - area.left - 3);
                }
            }
            Kind::Memo(memo) => memo.follow(input, area.grow(-1, -1)),
            Kind::List(list) => {
                let changed = list.follow(input, area);
                if input.released() {
                    self.held = None;
                }
                if changed {
                    return act(What::Changed);
                }
            }
            Kind::Combo(combo) => {
                let drop = combo.drop(area);
                if combo.list.scroll.is_held() {
                    combo.list.follow(input, drop);
                } else if combo.open {
                    // The press that dropped the list follows it too, once the pointer is in it.
                    if combo.tracked.is_some() || drop.contains(input.at) {
                        combo.list.scroll.roll(input, drop);
                        combo.track(input.at, drop);
                    }
                    // Until then the arrow looks pressed while the pointer is on it.
                    let arrow = Rect::new(area.right - BAR, area.top, area.right, area.bottom);
                    let on_arrow = combo.tracked.is_none() && arrow.contains(input.at);
                    if input.event == Event::Move {
                        self.held = Some((at, on_arrow));
                    }
                    if input.released() {
                        self.held = None;
                        return match combo.tracked {
                            Some((line, true)) => {
                                combo.close();
                                combo.list.selected = Some(line);
                                act(What::Changed)
                            }
                            Some((_, false)) => {
                                combo.close();
                                None
                            }
                            None => None,
                        };
                    }
                }
            }
            _ => self.held = Some((at, inside)),
        }
        if input.released() {
            self.held = None;
            if inside {
                return self.click(at);
            }
        }
        None
    }

    /// What a finished click does, or the space bar.
    fn click(&mut self, at: usize) -> Option<Act> {
        let id = self.controls[at].id;
        match &mut self.controls[at].kind {
            Kind::Push { .. } => {}
            Kind::Check(on) => *on = !*on,
            Kind::Radio(_) => self.choose(at),
            _ => return None,
        }
        let what = What::Clicked;
        Some(Act { id, what })
    }

    fn key(&mut self, key: Key, input: &Input) -> Option<Act> {
        // A field or a list takes the letters itself, so there Alt has to be held for a marked one.
        let takes = |kind: &Kind| {
            matches!(
                kind,
                Kind::Edit(_) | Kind::Memo(_) | Kind::List(_) | Kind::Combo(_)
            )
        };
        let writing = self.focus.is_some_and(|at| takes(&self.controls[at].kind));
        self.took_letter = false;
        if let Key::Char(letter) = key {
            if input.mods.alt || !(writing || input.mods.ctrl) {
                self.took_letter = letter != ' ';
                return self.marked(letter);
            }
        }
        // A field of several lines keeps Enter and Escape for itself, as Windows' does.
        let in_memo = self
            .focus
            .is_some_and(|at| matches!(self.controls[at].kind, Kind::Memo(_)));
        if in_memo && matches!(key, Key::Enter | Key::Escape) {
            let at = self.focus?;
            let (id, area) = (self.controls[at].id, self.controls[at].area);
            let Kind::Memo(memo) = &mut self.controls[at].kind else {
                return None;
            };
            let what = What::Changed;
            return memo
                .key(key, input, area.grow(-1, -1))
                .then_some(Act { id, what });
        }
        match key {
            Key::Tab | Key::Enter | Key::Escape if self.beside => return None,
            Key::Tab => {
                let (before, looked) = (self.focus, self.styled());
                self.focus_next(input.mods.shift);
                self.check_default(before, looked);
                return None;
            }
            Key::Enter => {
                let at = self.default_button()?;
                let control = &self.controls[at];
                return (control.enabled && control.visible).then(|| self.click(at))?;
            }
            Key::Escape => {
                // Windows 3.1 has no Escape for a dropped list alone: the dialog is cancelled too.
                self.close_combos();
                let cancel = self.controls.iter().position(|c| c.id == CANCEL);
                let what = What::Clicked;
                return cancel.map(|_| Act { id: CANCEL, what });
            }
            _ => {}
        }
        let at = self.focus?;
        let id = self.controls[at].id;
        let area = self.controls[at].area;
        let changed = match &mut self.controls[at].kind {
            Kind::Edit(edit) => edit.key(key, input),
            Kind::Memo(memo) => memo.key(key, input, area.grow(-1, -1)),
            Kind::List(list) => list.key(key, area.height()),
            Kind::Combo(combo) => {
                let drops = input.mods.alt && matches!(key, Key::Up | Key::Down);
                if drops || key == Key::F(4) {
                    if combo.open {
                        combo.close();
                    } else {
                        combo.drop_down();
                    }
                    return None;
                }
                let height = combo.list_height(area);
                let changed = combo.list.key(key, height);
                combo.moved |= changed;
                changed
            }
            Kind::Push { .. } | Kind::Check(_) | Kind::Radio(_) => {
                return self.go_beside(at, key);
            }
            _ => false,
        };
        let what = What::Changed;
        changed.then_some(Act { id, what })
    }

    /// The arrows go from a button to the next in its group that can be used, around the group's ends,
    /// and choose a choice there. At a label they stay where they are.
    fn go_beside(&mut self, at: usize, key: Key) -> Option<Act> {
        let mut around = self.group(at);
        let here = around.iter().position(|i| *i == at)?;
        around.rotate_left(here);
        match key {
            Key::Down | Key::Right => {}
            Key::Up | Key::Left => around[1..].reverse(),
            _ => return None,
        }
        let mut others = around.into_iter().skip(1);
        let next = others.find(|i| self.controls[*i].enabled && self.controls[*i].visible)?;
        match self.controls[next].kind {
            Kind::Label(_) | Kind::Group => None,
            Kind::Radio(_) => {
                self.focus_on(next);
                self.click(next)
            }
            _ => {
                self.focus_on(next);
                None
            }
        }
    }

    fn marked(&mut self, letter: char) -> Option<Act> {
        let count = self.controls.len();
        let start = self.focus.unwrap_or(0);
        let mut around = (1..=count).map(|step| (start + step) % count);
        let at = around.find(|at| {
            let control = &self.controls[*at];
            control.visible && control.enabled && mark(&control.text) == Some(letter)
        })?;
        match self.controls[at].kind {
            Kind::Label(_) | Kind::Group => {
                let mut after = at + 1..count;
                let next = after.find(|i| self.controls[*i].tab_stop)?;
                self.focus_on(next);
                None
            }
            // Windows presses a button by its letter without giving it the keyboard.
            Kind::Push { .. } => self.click(at),
            _ => {
                self.focus_on(at);
                self.click(at)
            }
        }
    }

    fn write(&mut self, letter: char) -> Option<Act> {
        if std::mem::take(&mut self.took_letter) {
            return None;
        }
        let at = self.focus?;
        let id = self.controls[at].id;
        let what = What::Changed;
        match &mut self.controls[at].kind {
            Kind::Edit(edit) => {
                (!letter.is_control() && edit.write(letter)).then_some(Act { id, what })
            }
            Kind::Memo(memo) => {
                let writes = letter == '\n' || !letter.is_control();
                (writes && memo.write(letter)).then_some(Act { id, what })
            }
            Kind::Combo(combo) if letter != ' ' => {
                let changed = combo.list.jump(letter);
                combo.moved |= changed;
                changed.then_some(Act { id, what })
            }
            Kind::List(list) if letter != ' ' => list.jump(letter).then_some(Act { id, what }),
            Kind::List(list) => list.toggle().then_some(Act { id, what }),
            Kind::Push { .. } | Kind::Check(_) | Kind::Radio(_) if letter == ' ' => self.click(at),
            _ => None,
        }
    }
}

fn control(template: &stars_formats::resources::window::Control) -> Control {
    let mut area = from_units(template.place);
    let style = template.style;
    let kind = match (template.class, style & 0xf) {
        (Class::Button, 0) => Kind::Push { default: false },
        (Class::Button, 1) => Kind::Push { default: true },
        (Class::Button, 2 | 3) => Kind::Check(false),
        (Class::Button, 4 | 9) => Kind::Radio(false),
        (Class::Button, 7) => Kind::Group,
        (Class::Button, _) | (Class::ScrollBar, _) => Kind::Blank,
        (Class::Static, 0) => Kind::Label(Align::Left),
        (Class::Static, 1) => Kind::Label(Align::Center),
        (Class::Static, 2) => Kind::Label(Align::Right),
        (Class::Static, _) => Kind::Blank,
        (Class::Edit, _) if style & MULTI_LINE != 0 => Kind::Memo(Memo::new(
            style & SCROLLS_ACROSS == 0,
            (style & SCROLLS_DOWN != 0, style & SCROLLS_ACROSS != 0),
            area.grow(-1, -1),
        )),
        (Class::Edit, _) => Kind::Edit(Edit {
            limit: usize::MAX,
            secret: style & 0x20 != 0,
            ..Edit::default()
        }),
        (Class::ListBox, _) => {
            let list = List {
                marked: (style & 0x8 != 0).then(Vec::new),
                line: LINE,
                bar_always: style & 0x1000 != 0,
                ..List::default()
            };
            area = area.grow(1, 1);
            // Without `LBS_NOINTEGRALHEIGHT` only whole lines show, first of the system font and
            // then of the dialog's.
            if style & 0x100 == 0 {
                for line in [Font::System.height(), LINE] {
                    area.bottom = area.top + (area.height() - 2) / line * line + 2;
                }
            }
            Kind::List(list)
        }
        (Class::ComboBox, _) => {
            let full = area.height();
            area.bottom = area.top + LINE + 7;
            Kind::Combo(Combo {
                list: List {
                    line: LINE,
                    ..List::default()
                },
                open: false,
                on_face: false,
                full,
                tracked: None,
                moved: false,
            })
        }
    };
    Control {
        id: template.id,
        area,
        text: template.text.clone(),
        kind,
        font: Font::Dialog,
        visible: style & VISIBLE != 0,
        enabled: style & DISABLED == 0,
        starts_group: style & GROUP != 0,
        tab_stop: style & TAB_STOP != 0,
    }
}

impl Control {
    fn takes(&self, at: Point) -> bool {
        !matches!(self.kind, Kind::Label(_) | Kind::Group | Kind::Blank) && self.area.contains(at)
    }

    fn draw(
        &self,
        canvas: &mut Canvas,
        state: State,
        paper: Color,
        item: &mut dyn FnMut(&mut Canvas, &Item),
    ) {
        let color = if state.disabled { SHADOW } else { TEXT };
        let area = self.area;
        let middle = area.top + (area.height() - LINE) / 2;
        // Windows keeps a disabled box or circle black and grays its words; a disabled field
        // writes in light gray.
        match &self.kind {
            Kind::Push { .. } => {
                push_button(canvas, area, &self.text, Font::Dialog, state, paper);
            }
            Kind::Check(on) => {
                let mark = Rect::at(area.left, middle, 13, 13);
                canvas.frame(mark, TEXT);
                if state.down {
                    canvas.frame(mark.grow(-1, -1), TEXT);
                }
                if *on {
                    let last = Point::new(mark.right - 1, mark.bottom - 1);
                    canvas.line(Point::new(mark.left, mark.top), last, TEXT);
                    canvas.line(
                        Point::new(mark.left, mark.bottom - 1),
                        Point::new(mark.right - 1, mark.top),
                        TEXT,
                    );
                }
                self.caption(canvas, middle, state);
            }
            Kind::Radio(on) => {
                let mark = Rect::at(area.left, middle, 13, 13);
                canvas.ellipse(mark, TEXT);
                if state.down {
                    canvas.ellipse(mark.grow(-1, -1), TEXT);
                }
                if *on {
                    canvas.fill_ellipse(mark.grow(-3, -3), TEXT);
                }
                self.caption(canvas, middle, state);
            }
            Kind::Group | Kind::Blank => {}
            Kind::Label(align) => canvas.clipped(area, |canvas| {
                wrapped(canvas, area, &self.text, *align, color);
            }),
            Kind::Edit(edit) => {
                canvas.fill(area, HILITE);
                canvas.frame(area, TEXT);
                let color = if state.disabled { FACE } else { TEXT };
                canvas.within(area.grow(-1, -1), |canvas| {
                    edit.draw(canvas, state.focused, color);
                });
            }
            Kind::Memo(memo) => {
                canvas.fill(area, HILITE);
                canvas.frame(area, TEXT);
                let color = if state.disabled { FACE } else { TEXT };
                memo.draw(canvas, state.focused, color);
            }
            Kind::List(list) => list.draw(canvas, area, self.id, state.focused, item),
            Kind::Combo(combo) => {
                canvas.fill(area, if combo.on_face { FACE } else { HILITE });
                canvas.frame(area, TEXT);
                let button = Rect::new(area.right - BAR, area.top, area.right, area.bottom);
                let field = Rect::new(area.left + 1, area.top + 1, button.left, area.bottom - 1);
                if let Some(index) = combo.list.selected {
                    let place = field.grow(-1, -1);
                    let selected = state.focused && !combo.open;
                    if selected {
                        canvas.fill(place, ACTIVE);
                        canvas.dotted_frame(place, Point::new(area.left, area.top), TEXT);
                    }
                    let text = combo.list.items.get(index).map_or("", String::as_str);
                    // Windows 3.1 grays only the arrow of a disabled drop-down list.
                    item(
                        canvas,
                        &Item {
                            list: self.id,
                            index,
                            text,
                            area: Rect::at(place.left + 1, place.top + 1, place.width() - 1, LINE),
                            selected,
                            color: TEXT,
                        },
                    );
                }
                arrow_button(canvas, button, Arrow::Drop, state.down, state.disabled);
            }
        }
    }

    /// The words beside a box or circle, grayed with every other dot when disabled.
    fn caption(&self, canvas: &mut Canvas, y: i32, state: State) {
        let at = Point::new(self.area.left + 18, y + 1);
        let paint = if state.disabled {
            Paint::Pattern(Pattern::every_other(at, TEXT))
        } else {
            Paint::Solid(TEXT)
        };
        let width = marked_text(canvas, at, &self.text, self.font, paint);
        if state.focused && width > 0 {
            // Windows makes the font of dialogs bold itself, which makes a text a pixel wider.
            let right = at.x + width + 2 + i32::from(self.font == Font::Dialog);
            let bottom = at.y + self.font.height() + 2;
            let around = Rect::new(at.x - 2, at.y - 1, right, bottom);
            let corner = Point::new(self.area.left, self.area.top);
            canvas.dotted_frame(around.intersect(self.area), corner, TEXT);
        }
    }
}

/// An item of a list about to be drawn.
#[derive(Debug, Clone, Copy)]
pub struct Item<'a> {
    pub list: u16,
    pub index: usize,
    pub text: &'a str,
    pub area: Rect,
    pub selected: bool,
    pub color: Color,
}

pub fn plain_item(canvas: &mut Canvas, item: &Item) {
    let y = item.area.top + (item.area.height() - LINE) / 2;
    let mut area = item.area;
    // Some letters go below their line.
    area.bottom += 2;
    canvas.clipped(area, |canvas| {
        canvas.text(item.area.left, y, item.text, Font::Dialog, item.color);
    });
}

/// A frame around controls that belong together, with a title in its upper edge.
pub fn group_box(canvas: &mut Canvas, area: Rect, title: &str) {
    let edge = Rect::new(
        area.left,
        area.top + LINE / 2,
        area.right - 1,
        area.bottom - 1,
    );
    super::look::thin_frame(canvas, edge, true);
    super::look::thin_frame(canvas, edge.grow(-1, -1), false);
    canvas.fill(edge.grow(-1, -1), FACE);
    if !title.is_empty() {
        let width = Font::Dialog.width(&super::look::without_mark(title));
        canvas.fill(Rect::at(area.left + 6, area.top, width + 3, LINE), FACE);
        let at = Point::new(area.left + 8, area.top);
        marked_text(canvas, at, title, Font::Dialog, TEXT);
    }
}

/// Writes a text in as many lines as it takes.
pub fn wrapped(canvas: &mut Canvas, area: Rect, text: &str, align: Align, color: Color) {
    let font = Font::Dialog;
    for (i, line) in (0..).zip(super::text::lines(text, font, area.width())) {
        let width = font.width(&super::look::without_mark(&line));
        let x = match align {
            Align::Left => area.left,
            Align::Center => area.left + (area.width() - width) / 2,
            // Windows leaves a pixel free.
            Align::Right => area.right - width - 1,
        };
        let at = Point::new(x, area.top + i * font.height());
        marked_text(canvas, at, &line, font, color);
    }
}

impl Combo {
    /// How high the list below the field is: the rest of the full height, sharing a border with it.
    fn list_height(&self, area: Rect) -> i32 {
        self.full - area.height() + 1
    }

    /// Where its list drops down to: Windows 3.1 gives it all the whole lines its template has
    /// room for, however few it has.
    fn drop(&self, area: Rect) -> Rect {
        let room = (self.list_height(area) - 2) / self.list.line.max(1);
        let height = room.max(1) * self.list.line + 2;
        Rect::at(area.left, area.bottom - 1, area.width(), height)
    }

    fn close(&mut self) {
        self.open = false;
        self.tracked = None;
    }

    /// Drops the list, with what is chosen as its first line where it can be.
    fn drop_down(&mut self) {
        self.open = true;
        self.moved = false;
        let chosen = self.list.selected.and_then(|at| i32::try_from(at).ok());
        self.list.scroll.go(chosen.unwrap_or(0));
    }

    /// The mouse went down in the dropped list: on its bar, or on a line it follows from here.
    fn press_list(&mut self, input: &Input, drop: Rect) {
        match self.list.bar(drop).filter(|bar| bar.contains(input.at)) {
            Some(bar) => {
                self.list.scroll.handle(input, bar);
            }
            None => self.track(input.at, drop),
        }
    }

    /// Follows the held mouse: the line it is level with among those shown, and whether it is on
    /// one.
    fn track(&mut self, at: Point, drop: Rect) {
        let scroll = &self.list.scroll;
        let Some(last) = self.list.items.len().checked_sub(1) else {
            return;
        };
        let down = (at.y - drop.top - 1).div_euclid(self.list.line.max(1));
        let line = scroll.at + down.clamp(0, (scroll.shown - 1).max(0));
        let line = usize::try_from(line).unwrap_or(0).min(last);
        self.tracked = Some((line, self.list.item_at(at, drop).is_some()));
    }
}

impl List {
    pub fn fill(&mut self, items: Vec<String>, selected: Option<usize>, height: i32) {
        self.scroll.hundredths = true;
        self.scroll.total = i32::try_from(items.len()).unwrap_or(i32::MAX);
        self.scroll.shown = ((height - 2) / self.line.max(1)).clamp(1, self.scroll.total.max(1));
        self.selected = selected.filter(|at| *at < items.len());
        self.before = None;
        if let Some(marked) = &mut self.marked {
            marked.clear();
            marked.resize(items.len(), false);
        }
        self.items = items;
        self.scroll.go(self.scroll.at);
        self.reveal();
    }

    /// Scrolls to the selected item.
    pub fn reveal(&mut self) {
        let Some(at) = self.selected.and_then(|at| i32::try_from(at).ok()) else {
            return;
        };
        let least = at - self.scroll.shown + 1;
        self.scroll.go(self.scroll.at.clamp(least.min(at), at));
    }

    fn bar(&self, area: Rect) -> Option<Rect> {
        (self.bar_always || self.scroll.furthest() > 0)
            .then(|| Rect::new(area.right - BAR, area.top, area.right, area.bottom))
    }

    /// The item under a place.
    fn item_at(&self, at: Point, area: Rect) -> Option<usize> {
        let bar = self.bar(area).is_some_and(|bar| bar.contains(at));
        let line = (at.y - area.top - 1).div_euclid(self.line.max(1));
        let inside = area.contains(at) && at.y < area.bottom - 1 && !bar && line >= 0;
        let index = usize::try_from(self.scroll.at + line).ok()?;
        let index = if self.below_is_last {
            index.min(self.items.len().saturating_sub(1))
        } else {
            index
        };
        (inside && index < self.items.len()).then_some(index)
    }

    fn press(&mut self, input: &Input, area: Rect) {
        if let Some(bar) = self.bar(area).filter(|bar| bar.contains(input.at)) {
            self.scroll.handle(input, bar);
            return;
        }
        let Some(index) = self.item_at(input.at, area) else {
            return;
        };
        self.before.get_or_insert(self.selected);
        self.selected = Some(index);
        if let Some(marked) = &mut self.marked {
            marked[index] = !marked[index];
        }
    }

    /// Follows the held mouse, and says as the button comes up whether the choice changed.
    fn follow(&mut self, input: &Input, area: Rect) -> bool {
        if self.scroll.is_held() {
            if let Some(bar) = self.bar(area) {
                self.scroll.handle(input, bar);
            }
            return false;
        }
        if let (None, Some(last)) = (&self.marked, self.items.len().checked_sub(1)) {
            self.scroll.roll(input, area);
            // The list follows the height of the pointer wherever that goes.
            let down = (input.at.y - area.top - 1).div_euclid(self.line.max(1));
            let line = self.scroll.at + down.clamp(0, (self.scroll.shown - 1).max(0));
            let index = usize::try_from(line).unwrap_or(0).min(last);
            self.selected = Some(index);
        }
        let before = self.before.take_if(|_| input.released());
        before.is_some_and(|before| self.marked.is_some() || before != self.selected)
    }

    fn key(&mut self, key: Key, height: i32) -> bool {
        let Some(last) = self.items.len().checked_sub(1) else {
            return false;
        };
        let page = usize::try_from((height - 2) / self.line.max(1))
            .unwrap_or(1)
            .max(2)
            - 1;
        let at = self.selected.unwrap_or(0);
        let next = match key {
            Key::Up | Key::Left => at.saturating_sub(1),
            Key::Down | Key::Right if self.selected.is_none() => 0,
            Key::Down | Key::Right => at + 1,
            Key::PageUp => at.saturating_sub(page),
            Key::PageDown => at + page,
            Key::Home => 0,
            Key::End => last,
            _ => return false,
        };
        let changed = self.selected.replace(next.min(last)) != self.selected;
        self.reveal();
        changed
    }

    /// Selects the item the keys are on, or lets it go, in a list where several can be selected.
    fn toggle(&mut self) -> bool {
        let (Some(marked), Some(at)) = (&mut self.marked, self.selected) else {
            return false;
        };
        marked[at] = !marked[at];
        true
    }

    /// Selects the next item that starts with a letter.
    fn jump(&mut self, letter: char) -> bool {
        let count = self.items.len();
        let start = self.selected.map_or(0, |at| at + 1);
        let mut around = (0..count).map(|step| (start + step) % count);
        let starts = |text: &String| {
            let first = text.chars().next();
            first.is_some_and(|f| f.eq_ignore_ascii_case(&letter))
        };
        let Some(next) = around.find(|at| starts(&self.items[*at])) else {
            return false;
        };
        let changed = self.selected.replace(next) != Some(next);
        self.reveal();
        changed
    }

    /// Draws the list, with dots around the item the keys are on when it has the keyboard.
    fn draw(
        &self,
        canvas: &mut Canvas,
        area: Rect,
        id: u16,
        focused: bool,
        item: &mut dyn FnMut(&mut Canvas, &Item),
    ) {
        let dotted = self.selected.filter(|_| focused);
        self.draw_as(canvas, area, id, self.selected, dotted, item);
    }

    /// Draws the list with `chosen` as its selected item and dots around `dotted`.
    fn draw_as(
        &self,
        canvas: &mut Canvas,
        area: Rect,
        id: u16,
        chosen: Option<usize>,
        dotted: Option<usize>,
        item: &mut dyn FnMut(&mut Canvas, &Item),
    ) {
        canvas.fill(area, HILITE);
        canvas.frame(area, TEXT);
        let bar = self.bar(area);
        let right = bar.map_or(area.right - 1, |bar| bar.left);
        let inside = Rect::new(area.left + 1, area.top + 1, right, area.bottom - 1);
        let first = usize::try_from(self.scroll.at).unwrap_or(0);
        canvas.clipped(inside, |canvas| {
            for (line, index) in (0..=self.scroll.shown).zip(first..self.items.len()) {
                let top = inside.top + line * self.line;
                let place = Rect::new(inside.left, top, inside.right, top + self.line);
                let selected = match &self.marked {
                    Some(marked) => marked[index],
                    None => chosen == Some(index),
                };
                let mut area = place;
                if !self.owner_drawn {
                    if selected {
                        canvas.fill(place, ACTIVE);
                    }
                    area.left += 2;
                }
                item(
                    canvas,
                    &Item {
                        list: id,
                        index,
                        text: &self.items[index],
                        area,
                        selected,
                        color: TEXT,
                    },
                );
                if dotted == Some(index) {
                    let corner = Point::new(inside.left, inside.top);
                    if self.owner_drawn {
                        // The game frames the lines it draws itself with black and white dots.
                        let dots = Pattern {
                            off: Some(HILITE),
                            ..canvas.screen_dots(TEXT)
                        };
                        canvas.frame(place, dots);
                    } else {
                        let dots = if selected { CREAM } else { TEXT };
                        canvas.dotted_frame(place, corner, dots);
                    }
                }
            }
        });
        if let Some(bar) = bar {
            self.scroll.draw(canvas, bar);
        }
    }
}

impl Edit {
    fn shown(&self) -> String {
        if self.secret {
            "*".repeat(self.text.len())
        } else {
            self.text.iter().collect()
        }
    }

    fn range(&self) -> std::ops::Range<usize> {
        self.cursor.min(self.other_end)..self.cursor.max(self.other_end)
    }

    fn letter_at(&self, x: i32) -> usize {
        let mut end = 0;
        let shown = self.shown();
        let middles = shown.chars().skip(self.first).map(|letter| {
            let width = Font::Dialog.letter_width(letter);
            end += width;
            end - width / 2
        });
        self.first + middles.take_while(|middle| *middle <= x).count()
    }

    /// How wide the letters from the first one shown up to `end` are.
    fn width_to(&self, end: usize) -> i32 {
        let shown = self.shown();
        let letters = shown.chars().take(end).skip(self.first);
        letters.map(|c| Font::Dialog.letter_width(c)).sum()
    }

    /// Scrolls by whole letters, as Windows does, until the caret is in a field that is `inside`
    /// wide within its frame.
    fn reveal(&mut self, inside: i32) {
        self.first = self.first.min(self.cursor);
        while self.first < self.cursor && 2 + self.width_to(self.cursor) >= inside {
            self.first += 1;
        }
    }

    fn remove_selected(&mut self) -> bool {
        let range = self.range();
        let some = !range.is_empty();
        self.cursor = range.start;
        self.other_end = range.start;
        self.text.drain(range);
        some
    }

    fn write(&mut self, letter: char) -> bool {
        let removed = self.remove_selected();
        if self.text.len() >= self.limit {
            return removed;
        }
        self.text.insert(self.cursor, letter);
        self.cursor += 1;
        self.other_end = self.cursor;
        true
    }

    fn key(&mut self, key: Key, input: &Input) -> bool {
        let last = self.text.len();
        let changed = match key {
            Key::Backspace | Key::Delete if !self.range().is_empty() => {
                return self.remove_selected();
            }
            Key::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.text.remove(self.cursor);
                true
            }
            Key::Delete if self.cursor < last => {
                self.text.remove(self.cursor);
                true
            }
            Key::Left | Key::Up => {
                self.cursor = self.cursor.saturating_sub(1);
                false
            }
            Key::Right | Key::Down => {
                self.cursor = (self.cursor + 1).min(last);
                false
            }
            Key::Home => {
                self.cursor = 0;
                false
            }
            Key::End => {
                self.cursor = last;
                false
            }
            _ => return false,
        };
        if changed || !input.mods.shift {
            self.other_end = self.cursor;
        }
        changed
    }

    /// Windows writes two pixels from the corner inside the field's frame, however high the field is,
    /// and marks what is selected a pixel lower than the letters go.
    fn draw(&self, canvas: &mut Canvas, focused: bool, color: Color) {
        let font = Font::Dialog;
        let shown: String = self.shown().chars().skip(self.first).collect();
        let x = |end: usize| 2 + self.width_to(end);
        let y = 2;
        if focused && !self.range().is_empty() {
            let range = self.range();
            let area = Rect::new(x(range.start), y, x(range.end), y + font.height() + 1);
            canvas.fill(area, ACTIVE);
        }
        canvas.text(2, y, &shown, font, color);
        if focused {
            let at = x(self.cursor);
            canvas.caret(Rect::at(at, y, 1, font.height()), TEXT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Mods;

    fn template(controls: &[(Class, u32, u16, &str)]) -> Dialog {
        let place = |y: i16| Place {
            x: 0,
            y,
            width: 40,
            height: 16,
        };
        let shown = VISIBLE | TAB_STOP;
        Dialog {
            style: 0,
            place: place(0),
            caption: String::new(),
            controls: (0..)
                .zip(controls)
                .map(
                    |(i, (class, style, id, text))| stars_formats::resources::window::Control {
                        place: place(i * 16),
                        id: *id,
                        style: style | shown,
                        class: *class,
                        text: (*text).to_string(),
                    },
                )
                .collect(),
        }
    }

    fn input(event: Event, x: i32, y: i32) -> Input {
        Input {
            event,
            at: Point::new(x, y),
            screen: Point::new(x, y),
            mods: Mods::default(),
            now: 0.0,
        }
    }

    #[test]
    fn places_are_rounded_like_windows_rounds_them() {
        // Measured on the original's password dialog.
        let ok = Place {
            x: 96,
            y: 6,
            width: 40,
            height: 14,
        };
        assert_eq!(from_units(ok), Rect::at(168, 10, 70, 23));
    }

    #[test]
    fn a_button_is_pressed_where_the_mouse_is_let_go() {
        let mut form = Form::new(&template(&[
            (Class::Button, 1, OK, "OK"),
            (Class::Button, 0, CANCEL, "Cancel"),
        ]));
        let clicked = |id| {
            Some(Act {
                id,
                what: What::Clicked,
            })
        };
        let (press, release) = (Event::Press(Button::Left), Event::Release(Button::Left));
        assert_eq!(form.handle(&input(press, 5, 30)), None);
        assert_eq!(form.handle(&input(release, 5, 30)), clicked(CANCEL));
        form.handle(&input(press, 5, 30));
        assert_eq!(form.handle(&input(release, 5, 200)), None);
        assert_eq!(
            form.handle(&input(Event::Key(Key::Enter), 0, 0)),
            clicked(CANCEL)
        );
        form.focus(OK);
        assert_eq!(
            form.handle(&input(Event::Key(Key::Enter), 0, 0)),
            clicked(OK)
        );
        assert_eq!(
            form.handle(&input(Event::Key(Key::Escape), 0, 0)),
            clicked(CANCEL)
        );
    }

    #[test]
    fn the_arrows_go_from_a_button_to_what_stands_beside_it_in_its_group() {
        let mut form = Form::new(&template(&[
            (Class::Edit, GROUP, 20, ""),
            (Class::Button, 3, 21, "Check"),
            (Class::Button, GROUP, OK, "OK"),
            (Class::Button, 0, CANCEL, "Cancel"),
        ]));
        form.focus(21);
        for (key, focused) in [(Key::Left, 20), (Key::Tab, 21), (Key::Down, 20)] {
            form.handle(&input(Event::Key(key), 0, 0));
            assert_eq!(form.focused(), Some(focused));
        }
        form.focus(OK);
        for focused in [CANCEL, OK] {
            form.handle(&input(Event::Key(Key::Right), 0, 0));
            assert_eq!(form.focused(), Some(focused));
        }
        form.enable(CANCEL, false);
        form.handle(&input(Event::Key(Key::Right), 0, 0));
        assert_eq!(form.focused(), Some(OK));
    }

    #[test]
    fn the_first_controls_of_a_dialog_are_in_one_group_with_the_last() {
        let mut form = Form::new(&template(&[
            (Class::Button, 0, OK, "OK"),
            (Class::Button, 0, CANCEL, "Cancel"),
            (Class::Static, GROUP, 30, "Label"),
            (Class::Button, 3, 21, "Check"),
        ]));
        form.enable(OK, false);
        form.focus(CANCEL);
        let steps = [(Key::Right, CANCEL), (Key::Left, 21), (Key::Right, CANCEL)];
        for (key, focused) in steps {
            form.handle(&input(Event::Key(key), 0, 0));
            assert_eq!(form.focused(), Some(focused));
        }
    }

    #[test]
    fn one_choice_of_a_group_is_on() {
        let mut form = Form::new(&template(&[
            (Class::Button, 9 | GROUP, 10, "One"),
            (Class::Button, 9, 11, "&Two"),
            (Class::Button, 9 | GROUP, 12, "Other"),
        ]));
        form.check(10, true);
        form.check(12, true);
        form.handle(&input(Event::Key(Key::Char('t')), 0, 0));
        assert!(!form.is_checked(10) && form.is_checked(11) && form.is_checked(12));
        form.handle(&input(Event::Key(Key::Down), 0, 0));
        assert!(form.is_checked(10));
    }

    #[test]
    fn a_field_takes_what_is_written() {
        let mut form = Form::new(&template(&[(Class::Edit, 0, 20, "")]));
        form.limit(20, 4);
        for letter in "stars".chars() {
            form.handle(&input(Event::Text(letter), 0, 0));
        }
        assert_eq!(form.text(20), "star");
        form.handle(&input(Event::Key(Key::Left), 0, 0));
        form.handle(&input(Event::Key(Key::Backspace), 0, 0));
        assert_eq!(form.text(20), "str");
        form.set_text(20, "all");
        form.handle(&input(Event::Text('x'), 0, 0));
        assert_eq!(form.text(20), "x");
    }

    #[test]
    fn the_canvas_knows_the_field_that_is_written_in() {
        let controls = [(Class::Edit, 0, 20, ""), (Class::Button, 0, OK, "OK")];
        let mut form = Form::new(&template(&controls));
        let mut canvas = Canvas::new(1024);
        let mut writing = |form: &Form| {
            canvas.redraw(|canvas| form.draw(canvas));
            canvas.writing()
        };
        form.focus(20);
        let field = form.get(20).area.grow(-1, -1);
        assert_eq!(writing(&form), Some(field));
        // Also when nothing has changed since.
        assert_eq!(writing(&form), Some(field));
        form.focus(OK);
        assert_eq!(writing(&form), None);
    }

    #[test]
    fn a_field_of_several_lines_takes_the_line_breaks_of_what_is_pasted() {
        let controls = [(Class::Edit, 0, 20, ""), (Class::Edit, MULTI_LINE, 21, "")];
        for (id, text) in [(20, "onetwo"), (21, "one\ntwo")] {
            let mut form = Form::new(&template(&controls));
            form.focus(id);
            for letter in "one\ntwo".chars() {
                form.handle(&input(Event::Text(letter), 0, 0));
            }
            assert_eq!(form.text(id), text);
        }
    }

    #[test]
    fn a_list_follows_the_held_mouse_beside_it_unless_the_press_was_below_its_lines() {
        let mut form = Form::new(&template(&[(Class::ListBox, 0, 30, "")]));
        let line = form.list(30).line;
        form.get_mut(30).area.bottom = 4 * line + 9;
        let left = Button::Left;
        for (pressed, moved, chosen) in [
            (0, (500, line), Some(1)),
            (0, (5, 900), Some(2)),
            (2, (5, -300), Some(0)),
            (3, (5, 0), None),
        ] {
            form.fill(30, ["One", "Two", "Three"].map(String::from).to_vec(), None);
            form.handle(&input(Event::Press(left), 5, 5 + pressed * line));
            form.handle(&input(Event::Move, moved.0, 5 + moved.1));
            form.handle(&input(Event::Release(left), moved.0, 5 + moved.1));
            assert_eq!(
                form.selected(30),
                chosen,
                "from line {pressed} to {moved:?}"
            );
        }
    }

    #[test]
    fn a_marked_letter_moves_the_keyboard_to_a_list_and_chooses_nothing_there() {
        let mut form = Form::new(&template(&[
            (Class::Static, 0, 29, "&Player:"),
            (Class::ListBox, 0, 30, ""),
            (Class::Button, 0, 1, "Close"),
        ]));
        form.fill(
            30,
            ["Ferret", "Picardi"].map(String::from).to_vec(),
            Some(0),
        );
        form.focus(1);
        for chosen in [Some(0), Some(1)] {
            form.handle(&input(Event::Key(Key::Char('p')), 0, 0));
            form.handle(&input(Event::Text('p'), 0, 0));
            assert_eq!((form.focused(), form.selected(30)), (Some(30), chosen));
        }
    }

    #[test]
    fn a_list_acts_on_the_second_press_and_lets_the_mouse_go() {
        let mut form = Form::new(&template(&[(Class::ListBox, 0, 30, "")]));
        form.fill(30, ["One", "Two", "Three"].map(String::from).to_vec(), None);
        let line = form.list(30).line;
        let left = Button::Left;
        form.handle(&input(Event::Press(left), 5, 5));
        form.handle(&input(Event::Release(left), 5, 5));
        let act = form.handle(&input(Event::Double(left), 5, 5));
        let what = What::Double;
        assert_eq!(act, Some(Act { id: 30, what }));
        form.fill(30, ["Two", "Three"].map(String::from).to_vec(), None);
        for event in [Event::Move, Event::Release(left)] {
            assert_eq!(form.handle(&input(event, 5, 5 + line)), None);
        }
        assert_eq!(form.selected(30), None);
        form.fill(30, vec!["One".to_string()], Some(0));
        let below = input(Event::Double(left), 5, 5 + line);
        assert_eq!(form.handle(&below), None, "there is no item");
    }

    fn dropped_list() -> Form {
        let mut form = Form::new(&template(&[
            (Class::ComboBox, 3, 30, ""),
            (Class::Button, 0, CANCEL, "Cancel"),
        ]));
        if let Kind::Combo(combo) = &mut form.get_mut(30).kind {
            combo.full = 100;
        }
        let items = ["a", "b", "c"].map(str::to_string).to_vec();
        form.fill(30, items, Some(0));
        let (press, release) = (Event::Press(Button::Left), Event::Release(Button::Left));
        form.handle(&input(press, 5, 5));
        form.handle(&input(release, 5, 5));
        form
    }

    #[test]
    fn a_dropped_list_chooses_only_where_the_mouse_is_let_go() {
        let (press, release) = (Event::Press(Button::Left), Event::Release(Button::Left));
        let second = 20 + 13 + 4;
        let mut form = dropped_list();
        form.handle(&input(press, 5, second));
        assert_eq!(form.selected(30), Some(0), "the mouse is still down");
        assert_eq!(form.handle(&input(Event::Move, 5, 300)), None);
        assert_eq!(form.handle(&input(release, 5, 300)), None);
        assert_eq!((form.selected(30), form.dropped()), (Some(0), None));
    }

    #[test]
    fn the_press_that_drops_a_list_can_choose_in_it() {
        let (press, release) = (Event::Press(Button::Left), Event::Release(Button::Left));
        let third = 20 + 2 * 13 + 4;
        let mut form = dropped_list();
        form.handle(&input(Event::Key(Key::F(4)), 0, 0));
        assert_eq!(form.dropped(), None, "F4 closes it as it drops it");
        form.handle(&input(press, 5, 5));
        form.handle(&input(Event::Move, 5, third));
        let act = form.handle(&input(release, 5, third));
        assert_eq!(act.map(|a| a.what), Some(What::Changed));
        assert_eq!((form.selected(30), form.dropped()), (Some(2), None));
    }

    #[test]
    fn escape_cancels_the_dialog_with_a_list_dropped() {
        let mut form = dropped_list();
        let act = form.handle(&input(Event::Key(Key::Escape), 0, 0));
        assert_eq!(act.map(|a| a.id), Some(CANCEL));
        assert_eq!(form.dropped(), None);
    }

    #[test]
    fn a_text_wider_than_its_field_scrolls_to_the_caret_and_stays_under_the_mouse() {
        let mut form = Form::new(&template(&[
            (Class::Edit, 0, 20, ""),
            (Class::Button, 1, OK, "OK"),
        ]));
        form.set_text(20, "abcdefghijklmnopqrstuvwxyz");
        let first = |form: &Form| match &form.get(20).kind {
            Kind::Edit(edit) => edit.first,
            _ => 0,
        };
        let scrolled = first(&form);
        assert!(scrolled > 0, "the caret is at the end");
        form.handle(&input(Event::Key(Key::Home), 0, 0));
        assert_eq!(first(&form), 0);
        form.handle(&input(Event::Key(Key::Tab), 0, 0));
        form.handle(&input(Event::Press(Button::Left), 5, 5));
        assert_eq!(first(&form), 0, "a click leaves the text where it is");
    }

    #[test]
    fn beside_the_main_window_the_keys_of_a_dialog_do_nothing() {
        let mut form = Form::new(&template(&[
            (Class::Button, 0, 40, "First"),
            (Class::Button, 1, CANCEL, "Close"),
        ]));
        form.beside = true;
        for key in [Key::Tab, Key::Enter, Key::Escape] {
            assert_eq!(form.handle(&input(Event::Key(key), 0, 0)), None);
            assert_eq!(form.focused(), Some(40));
        }
    }

    #[test]
    fn enter_presses_the_dialogs_own_button_after_the_keyboard_was_moved_for_it() {
        let mut form = Form::new(&template(&[
            (Class::Button, 0, 40, "First"),
            (Class::Button, 0, 41, "Second"),
            (Class::Button, 1, OK, "OK"),
        ]));
        let enter = input(Event::Key(Key::Enter), 0, 0);
        form.focus(41);
        assert_eq!(form.handle(&enter).map(|a| a.id), Some(41));
        form.settle();
        form.refocus();
        assert_eq!(form.focused(), Some(40));
        assert_eq!(form.default_looks(), [1], "the second still looks it");
        assert_eq!(form.handle(&enter).map(|a| a.id), Some(OK));
        // The keyboard comes to the button that kept the look: it gives the look up.
        let tab = input(Event::Key(Key::Tab), 0, 0);
        form.handle(&tab);
        assert_eq!((form.focused(), form.default_looks()), (Some(41), vec![2]));
        assert_eq!(form.handle(&enter).map(|a| a.id), Some(OK));
        for _ in 0..3 {
            form.handle(&tab);
        }
        assert_eq!(form.handle(&enter).map(|a| a.id), Some(41));
    }

    #[test]
    fn the_own_default_button_keeps_its_look_until_the_keyboard_moves() {
        let mut form = Form::new(&template(&[
            (Class::Button, 0, 40, "Redo"),
            (Class::Button, 0, 41, "Complete"),
            (Class::Button, 1, CANCEL, "Never Mind"),
        ]));
        assert_eq!(form.default_looks(), [0]);
        form.keep_own_default();
        assert_eq!(form.focused(), Some(40));
        assert_eq!(form.default_looks(), [2]);
        form.handle(&input(Event::Key(Key::Tab), 0, 0));
        assert_eq!(form.default_looks(), [1]);
    }

    #[test]
    fn the_default_look_stays_where_a_program_left_it_as_windows_has_it() {
        let mut form = Form::new(&template(&[
            (Class::Button, 0, 40, "Back"),
            (Class::Button, 1, 41, "Play"),
            (Class::Button, 0, OK, "Done"),
        ]));
        let click = |form: &mut Form, at: i32| {
            form.handle(&input(Event::Press(Button::Left), 5, 26 * at + 5));
            form.handle(&input(Event::Release(Button::Left), 5, 26 * at + 5));
        };
        let enter = input(Event::Key(Key::Enter), 0, 0);
        click(&mut form, 0);
        form.enable(40, false);
        form.hand_keyboard(41);
        assert_eq!(form.default_looks(), [0, 1], "as the dialog opened");
        click(&mut form, 2);
        click(&mut form, 1);
        form.enable(40, true);
        click(&mut form, 0);
        // The program disables the button that was pressed and moves the keyboard on.
        form.enable(40, false);
        form.hand_keyboard(41);
        assert_eq!(form.default_looks(), [0], "the look stays behind");
        assert_eq!(form.handle(&enter).map(|a| a.id), Some(41));
        click(&mut form, 1);
        assert_eq!(form.default_looks(), [0, 1], "pressed, it looks so too");
        form.enable(40, true);
        form.enable(41, false);
        form.hand_keyboard(OK);
        assert_eq!(form.handle(&enter), None, "the dialog's own is disabled");
        click(&mut form, 0);
        assert!(form.default_looks().is_empty(), "given up to no button");
        form.enable(41, true);
        form.hand_keyboard(OK);
        click(&mut form, 0);
        assert_eq!(form.default_looks(), [0]);
        form.hand_keyboard(OK);
        click(&mut form, 0);
        assert_eq!(form.default_looks(), [1], "given up to the dialog's own");
    }

    #[test]
    fn a_list_drops_down_and_closes_again() {
        let mut form = Form::new(&template(&[(Class::ComboBox, 3, 30, "")]));
        if let Kind::Combo(combo) = &mut form.get_mut(30).kind {
            combo.full = 100;
        }
        let items = ["a", "b", "c"].map(str::to_string).to_vec();
        form.fill(30, items, Some(0));
        let (press, release) = (Event::Press(Button::Left), Event::Release(Button::Left));
        form.handle(&input(press, 5, 5));
        form.handle(&input(release, 5, 5));
        form.handle(&input(press, 5, 20 + 13 + 4));
        let act = form.handle(&input(release, 5, 20 + 13 + 4));
        assert_eq!(act.map(|a| a.what), Some(What::Changed));
        assert_eq!(form.selected(30), Some(1));
    }
}
