//! Compact controls for inspectors and menus. All dimensions are logical pixels.
use crate::{
    contrast, mix, rect, Canvas, Controls, FontStyle::*, Glyph, Id, Ink, Item, Layer, MotionTokens,
    Rect, Role,
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonStyle {
    Primary,
    Secondary,
    Destructive,
    /// Icon only. The supplied label is retained for assistive technology.
    Icon,
}

/// A label, optional detail and a short right-aligned value. An error
/// replaces the detail without changing the accessible name or the row height.
#[derive(Clone, Copy, Debug, Default)]
pub struct SettingRow<'a> {
    pub label: &'a str,
    pub detail: &'a str,
    pub value: &'a str,
    pub error: Option<&'a str>,
}

pub(crate) fn fit(
    p: &Canvas,
    text: &str,
    space: f32,
    size: f32,
    style: crate::FontStyle,
) -> String {
    if p.width(text, size, style) <= space {
        return text.into();
    }
    let limit = space - p.width("…", size, style);
    if limit < 0. {
        return String::new();
    }
    let mut out = String::new();
    for g in text.graphemes(true) {
        let n = out.len();
        out.push_str(g);
        if p.width(&out, size, style) > limit {
            out.truncate(n);
            break;
        }
    }
    out.push('…');
    out
}

fn readable(preferred: Ink, bg: Ink) -> Ink {
    if contrast(preferred, bg) >= 4.5 {
        preferred
    } else if contrast(0, bg) > contrast(0xffffff, bg) {
        0
    } else {
        0xffffff
    }
}

impl Canvas<'_> {
    /// Static settings summary. Choice rows share the same typography and layout.
    pub fn setting_row(&mut self, r: Rect, row: SettingRow<'_>, t: crate::Theme) {
        let m = t.design.compact();
        let s = m.label;
        let small = m.detail;
        let side = fit(self, row.value, r.w * 0.42, small, Label);
        let right = r.right() - self.width(&side, small, Label);
        let note = row.error.unwrap_or(row.detail);
        let y = r.cy() - if note.is_empty() { 0. } else { 8. };
        let available = right - r.x - if side.is_empty() { 0. } else { m.icon_gap };
        let title = fit(self, row.label, available, s, Label);
        self.text(&title, r.x, y, s, Label, t.ink);
        self.text(&side, right, y, small, Label, t.secondary);
        if !note.is_empty() {
            let text = fit(self, note, r.w, small, Body);
            self.text(
                &text,
                r.x,
                r.cy() + 9.,
                small,
                Body,
                if row.error.is_some() {
                    t.status.danger
                } else {
                    t.secondary
                },
            );
        }
    }
}

impl Controls {
    /// Compact action with a fixed hit target and a moving face. Use a square
    /// target and a glyph with Icon. A text-only action may omit its glyph.
    pub fn compact_button(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        label: &str,
        glyph: Option<Glyph>,
        style: ButtonStyle,
    ) {
        self.register(id, r, label, Role::Button);
        let t = self.theme;
        let m = t.design.compact();
        let h = self.hover_amount(id).clamp(0., 1.);
        let k = self.stroke(id, self.feel.release);
        let face = r.inset(k * 0.85).shift(0., k * 0.65);
        let primary = style == ButtonStyle::Primary;
        let danger = style == ButtonStyle::Destructive;
        if danger {
            self.hits.last_mut().unwrap().state = crate::ControlState::Destructive;
        }
        let base = if primary {
            t.accent
        } else if danger {
            mix(t.well, t.status.danger, 0.12 + h * 0.08)
        } else {
            mix(t.well, t.face, 0.42 + h * 0.34)
        };
        let bg = mix(base, t.ink, h * 0.045 + k * 0.06);
        // Carry the reflected light over the curved lip as the face rises.
        // Leave the legend and the hit target out of this animation.
        let mut lens = t;
        if t.liquid && t.glass && !danger {
            let u = (self.release_age(id) / MotionTokens::GLASS_RELEASE).min(1.);
            if u < 1. && !self.pressed(id) {
                let x = face.x + face.w * (1. - (1. - u).powi(2));
                lens.reflection = Some((x, face.y + face.h * (0.25 + 0.5 * u)));
            }
        }
        p.surface(
            face,
            m.control_radius,
            bg,
            lens,
            if primary { Layer::Solid } else { Layer::Button },
        );
        if !t.glass && !primary {
            p.ring(
                face.inset(0.5),
                m.control_radius - 0.5,
                1.,
                mix(t.edge, t.ink, h * 0.2),
            )
        }
        let ink = if primary {
            readable(t.paper, bg)
        } else if danger {
            readable(t.status.danger, bg)
        } else {
            t.ink
        };
        let s = m.button_label(r.h);
        let text = if style == ButtonStyle::Icon && glyph.is_some() {
            String::new()
        } else {
            fit(
                p,
                label,
                r.w - if glyph.is_some() {
                    m.icon + m.icon_gap + 10.
                } else {
                    12.
                },
                s,
                Label,
            )
        };
        let gap = if text.is_empty() { 0. } else { m.icon_gap };
        let span = if glyph.is_some() { m.icon + gap } else { 0. };
        let x = face.cx() - (p.width(&text, s, Label) + span) / 2.;
        if let Some(g) = glyph {
            self.animated_glyph(p, id, g, x + m.icon / 2., face.cy(), m.icon, ink);
        }
        p.text(&text, x + span, face.cy(), s, Label, ink);
    }

    /// The host can layer its own editable text, selection and IME on this well.
    pub fn compact_well(&mut self, p: &mut Canvas, id: Id, r: Rect, focused: bool, invalid: bool) {
        let t = self.theme;
        let hover = self.hover_amount(id);
        let a = self
            .animate(id, 2, if focused { 1. } else { 0. }, self.feel.glide)
            .clamp(0., 1.);
        let c = if invalid { t.status.danger } else { t.accent };
        let rad = t.design.compact().control_radius;
        let bg = mix(t.well, t.ink, hover * 0.035);
        p.surface(r, rad, mix(bg, c, a * 0.045), t, Layer::Field);
        p.ring(
            r.inset(0.8),
            rad - 0.8,
            1. + a * 0.5,
            mix(mix(bg, t.edge, 0.55), c, if invalid { 1. } else { a }),
        );
    }

    pub fn compact_dropdown(
        &mut self,
        p: &mut Canvas,
        id: Id,
        r: Rect,
        row: SettingRow<'_>,
        open: bool,
    ) {
        self.register(id, r, row.label, Role::Dropdown(open));
        self.describe(
            id,
            format!("{} {}", row.value, row.error.unwrap_or(row.detail)).trim(),
        );
        self.compact_well(p, id, r, open, row.error.is_some());
        let t = self.theme;
        let k = self.stroke(id, self.feel.release);
        let a = self.animate(id, 3, if open { 1. } else { 0. }, self.feel.glide);
        let x = r.right() - 17.;
        let y = r.cy() + k;
        let d = 2. * (1. - 2. * a);
        p.line(
            &[(x - 4., y - d), (x, y + d), (x + 4., y - d)],
            1.65,
            mix(t.secondary, t.accent, a),
        );
        p.setting_row(
            rect(r.x + 12., r.y + k, r.w - 45., r.h),
            SettingRow {
                label: row.label,
                value: row.value,
                ..Default::default()
            },
            t,
        );
    }

    /// The host chooses popup placement and isolates input before drawing.
    pub fn compact_choices(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        rows: &[SettingRow<'_>],
        selected: usize,
    ) {
        if rows.is_empty() {
            return;
        }
        let t = self.theme;
        let m = t.design.compact();
        p.surface(r, m.popup_radius, t.well, t, Layer::Popup);
        for (i, &row) in rows.iter().enumerate() {
            let id = first + i as Id;
            let Some(b) = m.popup_row(r, rows.len(), i) else {
                return;
            };
            let on = i == selected;
            self.register(id, b, row.label, Role::Choice(on));
            self.describe(
                id,
                format!("{} {}", row.value, row.error.unwrap_or(row.detail)).trim(),
            );
            let h = self.hover_amount(id);
            let k = self.stroke(id, self.feel.release);
            let a = self
                .animate(id, 2, if on { 1. } else { 0. }, self.feel.latch)
                .clamp(0., 1.);
            if a + h + k > 0.01 {
                p.round(
                    b.inset(1. + k),
                    m.control_radius,
                    mix(
                        mix(t.well, t.accent, 0.12 * a),
                        t.ink,
                        0.065 * h + k * 0.045,
                    ),
                );
            }
            if on {
                self.animated_glyph(p, id, Glyph::Done, b.x + 16., b.cy() + k, 15., t.accent)
            }
            p.setting_row(rect(b.x + 32., b.y + k, b.w - 44., b.h), row, t);
        }
    }

    /// Context actions, including keyboard hints. Optional destructive items
    /// receive a semantic state as well as a different ink.
    pub fn compact_menu(
        &mut self,
        p: &mut Canvas,
        first: Id,
        r: Rect,
        items: &[(Item<'_>, &str, bool)],
    ) {
        if items.is_empty() {
            return;
        }
        let t = self.theme;
        let m = t.design.compact();
        p.surface(r, m.popup_radius, t.well, t, Layer::Popup);
        for (i, &(item, hint, danger)) in items.iter().enumerate() {
            let id = first + i as Id;
            let Some(b) = m.popup_row(r, items.len(), i) else {
                return;
            };
            self.register(id, b, item.label, Role::Button);
            if danger {
                self.hits.last_mut().unwrap().state = crate::ControlState::Destructive
            }
            if !hint.is_empty() {
                self.describe(id, hint)
            }
            let h = self.hover_amount(id);
            let k = self.stroke(id, self.feel.release);
            let mut colors = t;
            if danger {
                colors.ink = t.status.danger
            }
            if h + k > 0.01 {
                p.round(
                    b.inset(1. + k),
                    m.item_radius,
                    mix(t.well, colors.ink, h * 0.085 + k * 0.05),
                )
            }
            self.animated_glyph(
                p,
                id,
                item.glyph,
                b.x + 18.,
                b.cy() + k,
                m.icon,
                if danger {
                    colors.ink
                } else {
                    mix(t.secondary, t.accent, h)
                },
            );
            p.setting_row(
                rect(b.x + 36., b.y + k, b.w - 48., b.h),
                SettingRow {
                    label: item.label,
                    value: hint,
                    ..Default::default()
                },
                colors,
            );
        }
    }
}
