//! A searchable command menu with a caller-provided preview area.
use crate::{
    mix, rect, Action, Canvas, Controls, FontStyle::*, Glyph, Id, Item, Layer, Rect, Role, Spring,
    TextField,
};

/// Stable application key and searchable words for a command.
pub struct Command {
    pub key: Id,
    pub label: String,
    pub glyph: Glyph,
    keywords: String,
    normalized: String,
    hint: Option<String>,
}
impl Command {
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
    pub fn new(key: Id, label: impl Into<String>, glyph: Glyph, keywords: &str) -> Self {
        let label = label.into();
        Self {
            key,
            normalized: String::new(),
            hint: None,
            label,
            glyph,
            keywords: keywords.to_lowercase(),
        }
    }
}
/// Search state persists across frames. The first control ID is the editable
/// query, followed by close, previous page, next page and the visible rows.
pub struct CommandMenu {
    pub query: TextField,
    pub prompt: &'static str,
    entries: Vec<Command>,
    filtered: Vec<usize>,
    last: String,
    current: usize,
    first: usize,
    rows: usize,
    marker: crate::Motion,
    slots: [Option<Id>; 5],
}
impl CommandMenu {
    pub fn new(mut entries: Vec<Command>) -> Self {
        for entry in &mut entries {
            entry.normalized = entry.label.to_lowercase();
        }
        Self {
            query: TextField::new("", 64),
            prompt: "Search commands…",
            filtered: (0..entries.len()).collect(),
            entries,
            last: String::new(),
            current: 0,
            first: 0,
            rows: 5,
            marker: crate::Motion::default(),
            slots: [None; 5],
        }
    }
    fn refresh(&mut self) {
        if self.last == self.query.value() {
            return;
        }
        self.last = self.query.value().into();
        let lower = self.last.trim().to_lowercase();
        let words: Vec<_> = lower.split_whitespace().collect();
        let mut matches = Vec::new();
        for (i, item) in self.entries.iter().enumerate() {
            let name = &item.normalized;
            if words
                .iter()
                .all(|w| name.contains(w) || item.keywords.contains(w))
            {
                let rank = if name == &lower {
                    0
                } else if name.starts_with(&lower) {
                    1
                } else if name.contains(&lower) {
                    2
                } else {
                    3
                };
                matches.push((rank, i));
            }
        }
        matches.sort_unstable();
        self.filtered = matches.into_iter().map(|(_, i)| i).collect();
        self.current = 0;
        self.first = 0;
        self.marker = crate::Motion::default();
    }
    /// Includes every match, even on a different page.
    pub fn match_count(&mut self) -> usize {
        self.refresh();
        self.filtered.len()
    }
    pub fn selected(&mut self) -> Option<&Command> {
        self.refresh();
        self.filtered.get(self.current).map(|&i| &self.entries[i])
    }
    pub fn step(&mut self, by: i32) {
        self.refresh();
        let n = self.filtered.len();
        if n == 0 {
            return;
        }
        self.current = (self.current as i64 + by as i64).rem_euclid(n as i64) as usize;
        self.reveal()
    }
    /// Like step, but stop at either end for a trackpad or scroll wheel.
    pub fn scroll(&mut self, by: i32) {
        let n = self.match_count();
        if n > 0 {
            self.current = self.current.saturating_add_signed(by as isize).min(n - 1);
            self.reveal()
        }
    }
    fn reveal(&mut self) {
        self.first = self
            .first
            .min(self.current)
            .max((self.current + 1).saturating_sub(self.rows))
            .min(self.filtered.len().saturating_sub(self.rows));
    }
    pub fn point(&mut self, base: Id, id: Id) {
        if let Some(i) = id
            .checked_sub(base + 4)
            .filter(|i| (*i as usize) < self.rows)
        {
            let index = self.first + i as usize;
            if index < self.filtered.len() {
                self.current = index
            }
        }
    }
    /// Handle a row or paging action. Returns the application key on selection.
    pub fn activate(&mut self, base: Id, action: Action) -> Option<Id> {
        let Action::Activate(id) = action else {
            return None;
        };
        self.refresh();
        match id.checked_sub(base)? {
            0 => return self.selected().map(|c| c.key),
            2 if self.first > 0 => {
                self.first = self.first.saturating_sub(self.rows);
                self.current = self.first;
            }
            3 if self.first + self.rows < self.filtered.len() => {
                self.first += self.rows;
                self.current = self.first;
            }
            n if (4..4 + self.rows as Id).contains(&n) => {
                let i = self.first + (n - 4) as usize;
                return self.filtered.get(i).map(|&idx| self.entries[idx].key);
            }
            _ => {}
        }
        None
    }
}
impl Controls {
    /// Reserve nine IDs. Paint above the calling view, then draw optional
    /// artwork inside the returned preview bounds. The caller handles dismissal.
    pub fn command_menu(
        &mut self,
        p: &mut Canvas,
        base: Id,
        r: Rect,
        menu: &mut CommandMenu,
    ) -> Option<Rect> {
        if r.w < 234. || r.h < 190. {
            return None;
        }
        let t = self.theme;
        let wide = r.w >= 566. && r.h >= 202.;
        let pad = if wide { 22. } else { 13. };
        let inner = r.inset(pad);
        let radius = if wide { 31. } else { 24. };
        p.surface(r, radius, mix(t.well, t.face, 0.22), t, Layer::Popup);
        if !t.glass {
            p.ring(r, radius, 1., t.edge)
        }
        let close = rect(inner.right() - 41., inner.y + 4., 41., 42.);
        self.text_input(
            p,
            base,
            rect(inner.x, inner.y, inner.w - 51., 50.),
            Item::new(
                if inner.w < 280. {
                    "Search…"
                } else {
                    menu.prompt
                },
                Glyph::Search,
            ),
            &mut menu.query,
            false,
        );
        self.register(base + 1, close, "Close search", Role::Button);
        let c = mix(t.secondary, t.ink, self.hover_amount(base + 1));
        if wide {
            p.center("Esc", close, 15., Label, c)
        } else {
            self.animated_glyph(p, base + 1, Glyph::Close, close.cx(), close.cy(), 18., c);
        }
        let top = inner.y + if wide { 73. } else { 63. };
        let bottom = inner.bottom() - 42.;
        let count = menu.match_count();
        let needed = count.clamp(1, 5) as f32 * 46.;
        let compact_art = !wide && bottom - top >= needed + 88.;
        let art_h = if compact_art {
            (bottom - top - needed).min(146.)
        } else {
            0.
        };
        let width = if wide { inner.w * 0.52 } else { inner.w };
        let height = bottom - top - art_h;
        let max_rows = ((height / 42.).floor() as usize).clamp(1, 5);
        let pitch = (height / max_rows.min(count.max(1)) as f32).min(57.);
        if menu.rows != max_rows {
            menu.rows = max_rows;
            menu.reveal()
        }
        // The visible IDs are recycled. A held key or captured pointer must
        // never activate a different command after filtering or scrolling.
        for (row, slot) in menu.slots.iter_mut().enumerate() {
            let key = menu
                .filtered
                .get(menu.first + row)
                .filter(|_| row < max_rows)
                .map(|&i| menu.entries[i].key);
            if slot.is_some() && *slot != key {
                self.retire_action(base + 4 + row as Id);
            }
            *slot = key;
        }
        if count == 0 {
            p.center(
                "No matches",
                rect(inner.x, top, width, height),
                19.,
                Label,
                t.secondary,
            );
        } else {
            let target = (menu.current - menu.first) as f32;
            self.moving |=
                menu.marker
                    .advance(target, Spring::new(515., 39.), self.dt, self.reduced);
            let position = menu
                .marker
                .value
                .clamp(0., (max_rows.min(count) - 1) as f32);
            let band = rect(inner.x, top + pitch * position + 2., width, pitch - 4.);
            p.surface(band, 15., mix(t.face, t.accent, 0.15), t, Layer::Button);
            for (row, &i) in menu
                .filtered
                .iter()
                .skip(menu.first)
                .take(max_rows)
                .enumerate()
            {
                let item = &menu.entries[i];
                let id = base + 4 + row as Id;
                let b = rect(inner.x, top + row as f32 * pitch, width, pitch);
                let selected = menu.first + row == menu.current;
                self.register(id, b, &item.label, Role::Choice(selected));
                self.options.insert(
                    id,
                    crate::CommandOption {
                        query: base,
                        key: item.key,
                        position: menu.first + row + 1,
                        total: count,
                    },
                );
                let emphasis = (1. - (position - row as f32).abs()).max(0.);
                let c = mix(t.secondary, t.ink, emphasis);
                let touch = self.stroke(id, self.feel.release);
                let push = if self.reduced {
                    0.
                } else {
                    emphasis * 3. + touch * 1.8
                };
                let x = b.x + 15. + push;
                self.animated_glyph(
                    p,
                    id,
                    item.glyph,
                    x + 9.,
                    b.cy() - touch * 1.4,
                    18.,
                    mix(t.secondary, t.accent, emphasis),
                );
                let size = if wide { 18. } else { 16. };
                let size = size
                    * f32::min(
                        1.,
                        (width - 87.) / p.width(&item.label, size, Label).max(1.),
                    );
                let end = p.text(&item.label, x + 34., b.cy(), size, Label, c);
                if let Some(hint) = &item.hint {
                    self.describe(id, hint);
                    let left = b.right() - 40. - p.width(hint, 13., Body);
                    if left > end + 10. {
                        p.text(hint, left, b.cy(), 13., Body, t.secondary);
                    }
                }
                if selected {
                    let x = b.right() - 19.;
                    let y = b.cy();
                    p.line(
                        &[(x + 4., y - 6.), (x + 4., y + 2.), (x - 8., y + 2.)],
                        1.6,
                        t.accent,
                    );
                    p.line(
                        &[(x - 4., y - 2.), (x - 8., y + 2.), (x - 4., y + 6.)],
                        1.6,
                        t.accent,
                    );
                }
            }
        }
        let y = inner.bottom() - 14.;
        if wide && count > 0 {
            let x = inner.x + 13.;
            if count > 1 {
                for (offset, sign) in [(5., -1.), (20., 1.)] {
                    let cx = x + offset;
                    let tip = y + sign * 5.;
                    p.line(&[(cx, y - sign * 5.), (cx, tip)], 1.5, t.secondary);
                    p.line(
                        &[(cx - 4., y + sign), (cx, tip), (cx + 4., y + sign)],
                        1.5,
                        t.secondary,
                    );
                }
                p.text("Move", x + 33., y, 14., Body, t.secondary);
            }
            p.text(
                "Enter to open",
                if count > 1 { x + 93. } else { x },
                y,
                14.,
                Body,
                t.secondary,
            );
        }
        let s = if count == 0 {
            "0 results".to_owned()
        } else {
            format!("{} of {count}", menu.current + 1)
        };
        p.text(
            &s,
            if wide {
                inner.right() - 96. - p.width(&s, 14., Label)
            } else {
                inner.x + 12.
            },
            y,
            14.,
            Label,
            t.secondary,
        );
        for (i, label, enabled) in [
            (0, "Previous results", menu.first > 0),
            (1, "Next results", menu.first + max_rows < count),
        ] {
            let b = rect(inner.right() - 84. + 42. * i as f32, y - 20., 41., 40.);
            let id = base + 2 + i;
            let c = if enabled {
                self.register(id, b, label, Role::Button);
                mix(t.ink, t.accent, self.hover_amount(id))
            } else {
                t.rail
            };
            let dx = if i == 0 { -3. } else { 3. };
            p.line(
                &[
                    (b.cx() - dx, b.cy() - 5.),
                    (b.cx() + dx, b.cy()),
                    (b.cx() - dx, b.cy() + 5.),
                ],
                1.7,
                c,
            );
        }
        if wide && height >= 76. {
            Some(rect(
                inner.x + width + 12.,
                top,
                inner.w - width - 12.,
                height,
            ))
        } else if compact_art {
            Some(rect(inner.x, top + height, inner.w, art_h))
        } else {
            None
        }
    }
}
