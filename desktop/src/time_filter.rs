use crate::{
    C,
    art::*,
    hit,
    traffic::{DAY, Filter, PRESETS},
};
use chrono::{Local, NaiveDateTime, TimeZone};
use eframe::egui::*;

pub fn local(ms: i64, format: &str) -> String {
    Local
        .timestamp_millis_opt(ms)
        .unwrap()
        .format(format)
        .to_string()
}

const FORMAT: &str = "%Y-%m-%d %H:%M";

fn parse_time(input: &str) -> Result<i64, &'static str> {
    if input.trim().len() != 16 {
        return Err("请按 YYYY-MM-DD HH:mm 填写有效时间");
    }
    let time = NaiveDateTime::parse_from_str(input.trim(), FORMAT)
        .map_err(|_| "请按 YYYY-MM-DD HH:mm 填写有效时间")?;
    Local
        .from_local_datetime(&time)
        .single()
        .map(|t| t.timestamp_millis())
        .ok_or("该本地时间不存在或有歧义，请换一个时间")
}

fn custom(fields: &[String; 2], now: i64) -> Result<Filter, &'static str> {
    let start = parse_time(&fields[0])?;
    let end = parse_time(&fields[1])? + 59_999;
    if start > end {
        return Err("结束时间不能早于开始时间");
    }
    if start > now || end - 59_999 > now {
        return Err("请选择当前或过去的时间");
    }
    if end - start >= 30 * DAY {
        return Err("一次最多查询 30 天，请缩短时间范围");
    }
    Ok(Filter::Fixed(start, end))
}

#[derive(Default)]
pub struct Picker {
    fields: [String; 2],
    open: bool,
    error: Option<&'static str>,
}

impl Picker {
    pub fn show(&mut self, ui: &mut Ui, right: Pos2, filter: Filter) -> Option<Filter> {
        let (label, width) = match filter {
            Filter::Recent(i) => (format!("最近 {}", PRESETS[i].1), 132.),
            Filter::Fixed(a, b) => (
                format!("{}  至  {}", local(a, FORMAT), local(b, FORMAT)),
                340.,
            ),
        };
        let rect = Rect::from_center_size(right - vec2(width / 2., 0.), vec2(width, 34.));
        let response = hit(ui, rect, "time-filter").on_hover_text("按时间筛选");
        let p = ui.painter();
        p.rect_filled(
            rect,
            9,
            if response.hovered() {
                rgb(211, 241, 231)
            } else {
                rgb(229, 246, 241)
            },
        );
        text(p, rect.center() - vec2(9., 0.), C, label, 14., TEAL);
        let a = right - vec2(17., 0.);
        p.add(Shape::line(
            vec![a + vec2(-4., -2.), a + vec2(0., 2.), a + vec2(4., -2.)],
            Stroke::new(1.6_f32, TEAL),
        ));
        let now = Local::now().timestamp_millis();
        if response.clicked() {
            let (start, end) = filter.bounds(now);
            // The end minute is inclusive. Keep a 30-day preset within the custom limit.
            let start = if end - start == 30 * DAY {
                start + 60_000
            } else {
                start
            };
            self.fields = [local(start, FORMAT), local(end, FORMAT)];
            self.open = true;
            self.error = None;
        }
        if !self.open {
            return None;
        }
        let mut choice = None;
        let popup = Modal::new(Id::new("traffic time"))
            .backdrop_color(Color32::from_black_alpha(60))
            .frame(Frame::new().fill(WHITE).corner_radius(16).inner_margin(24))
            .show(ui.ctx(), |ui| {
                ui.set_width(466.);
                ui.spacing_mut().item_spacing = vec2(8., 8.);
                ui.label(RichText::new("按时间筛选").size(20.).color(INK));
                ui.add_space(6.);
                for (name, range) in [("分钟", 0..4), ("小时", 4..9), ("天", 9..11)] {
                    ui.horizontal(|ui| {
                        ui.add_sized([46., 32.], Label::new(RichText::new(name).color(MUTED)));
                        for i in range {
                            let selected = filter == Filter::Recent(i);
                            let button = Button::new(
                                RichText::new(PRESETS[i].1).size(14.).color(if selected {
                                    WHITE
                                } else {
                                    INK
                                }),
                            )
                            .fill(if selected { TEAL } else { rgb(242, 247, 249) })
                            .corner_radius(8);
                            if ui.add_sized([75., 32.], button).clicked() {
                                choice = Some(Filter::Recent(i));
                            }
                        }
                    });
                }
                ui.add_space(4.);
                ui.separator();
                ui.add_space(4.);
                ui.columns(2, |cols| {
                    for (i, title) in ["开始时间", "结束时间"].into_iter().enumerate() {
                        let col = &mut cols[i];
                        col.label(RichText::new(title).size(14.).color(INK));
                        if col
                            .add(
                                TextEdit::singleline(&mut self.fields[i])
                                    .id_salt(title)
                                    .hint_text("YYYY-MM-DD HH:mm")
                                    .font(FontId::proportional(16.))
                                    .margin(Margin::symmetric(10, 8))
                                    .desired_width(200.),
                            )
                            .changed()
                        {
                            self.error = None;
                        }
                    }
                });
                if let Some(err) = self.error {
                    ui.label(RichText::new(err).color(rgb(177, 61, 34)));
                } else {
                    ui.label(
                        RichText::new("本地时间，包含结束分钟，单次最多查询 30 天").color(MUTED),
                    );
                }
                ui.add_space(4.);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let apply = Button::new(RichText::new("应用筛选").size(14.).color(WHITE))
                        .fill(TEAL)
                        .corner_radius(8);
                    if ui.add_sized([106., 36.], apply).clicked()
                        || ui.input(|i| i.key_pressed(Key::Enter))
                    {
                        match custom(&self.fields, now) {
                            Ok(f) => choice = Some(f),
                            Err(e) => self.error = Some(e),
                        }
                    }
                    if ui
                        .add_sized([78., 36.], Button::new("取消").frame(false))
                        .clicked()
                    {
                        self.open = false;
                    }
                });
            });
        if popup.should_close() || choice.is_some() {
            self.open = false;
        }
        choice
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_minute_filter_checks_bounds() {
        let now = parse_time("2026-12-28 12:00").unwrap();
        let range = |a: &str, b: &str| custom(&[a.into(), b.into()], now);
        assert_eq!(
            range("2026-12-28 12:00", "2026-12-28 12:00"),
            Ok(Filter::Fixed(now, now + 59999))
        );
        assert!(range("2026-12-28 12:00", "2026-12-28 11:00").is_err());
        assert!(range("2026-12-28 11:00", "2026-12-28 12:01").is_err());
        assert!(range("2026-02-29 00:00", "2026-03-01 00:00").is_err());
        assert!(range("2026-01-01 00:00", "2026-01-30 23:59").is_ok());
        assert!(range("2026-01-01 00:00", "2026-01-31 00:00").is_err());
        for (i, days) in [(9, 7), (10, 30)] {
            assert_eq!(Filter::Recent(i).bounds(now), (now - days * DAY, now));
        }
    }
    #[test]
    fn open_choose_preset_and_apply_custom_time_at_minimum_size() {
        let ctx = Context::default();
        ctx.style_mut(|s| s.spacing.interact_size.y = 36.);
        let mut picker = Picker::default();
        let mut selected = Filter::default();
        let frame = |picker: &mut Picker, selected: &mut Filter, events| {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(740., 605.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    if let Some(f) = picker.show(ui, pos2(692., 286.), *selected) {
                        *selected = f;
                    }
                });
            });
        };
        let click = |picker: &mut Picker, selected: &mut Filter, pos| {
            frame(picker, selected, vec![]);
            frame(picker, selected, vec![]);
            for pressed in [true, false] {
                frame(
                    picker,
                    selected,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        for (index, x) in [(9, 228.), (10, 310.)] {
            click(&mut picker, &mut selected, pos2(624., 286.));
            assert!(picker.open);
            click(&mut picker, &mut selected, pos2(x, 290.));
            assert_eq!(selected, Filter::Recent(index));
            assert!(!picker.open);
        }
        click(&mut picker, &mut selected, pos2(624., 286.));
        assert!(picker.open);
        picker.fields = ["2025-01-05 09:00".into(), "2025-01-05 08:00".into()];
        click(&mut picker, &mut selected, pos2(548., 450.));
        assert!(picker.open && picker.error.is_some());
        picker.fields[1] = "2025-01-05 10:30".into();
        click(&mut picker, &mut selected, pos2(548., 450.));
        assert!(!picker.open);
        assert_eq!(
            selected,
            Filter::Fixed(
                parse_time("2025-01-05 09:00").unwrap(),
                parse_time("2025-01-05 10:30").unwrap() + 59999
            )
        );
    }
}
