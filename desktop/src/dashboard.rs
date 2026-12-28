use crate::{
    C, L, R,
    art::*,
    backend::Status,
    time_filter::{Picker, local},
    traffic::{Chart, DAY, Filter, Latest, Record, Request, View, amount, speed},
};
use eframe::egui::*;
use std::sync::mpsc::Sender;

const SERIES: [(&str, Color32); 2] = [("下载", TEAL), ("上传", rgb(64, 102, 201))];

#[derive(Default)]
pub struct Dashboard {
    pub view: View,
    latest: Latest,
    tx: Option<Sender<Request>>,
    picker: Picker,
    pending: bool,
}

impl Dashboard {
    pub fn new(tx: Sender<Request>, latest: Latest) -> Self {
        Self {
            tx: Some(tx),
            latest,
            ..Self::default()
        }
    }

    pub fn poll(&mut self) {
        if let Some(view) = self.latest.lock().unwrap().take() {
            self.view = view;
            self.pending = false;
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, state: &Status, ready: bool) {
        let p = ui.painter().clone();
        let trend = Rect::from_min_max(body.min + vec2(0., 162.), body.max);
        card(&p, trend);
        let y = trend.top() + 34.;
        text(&p, pos2(trend.left() + 24., y), L, "速率趋势", 19., INK);
        if let Some(filter) = self
            .picker
            .show(ui, pos2(trend.right() - 22., y), self.view.filter)
        {
            self.pending = self
                .tx
                .as_ref()
                .is_some_and(|tx| tx.send(Request::Select(filter)).is_ok());
        }
        let chart = &self.view.chart;
        let fixed = matches!(self.view.filter, Filter::Fixed(..));
        if let Some(error) = self.view.error {
            text(
                &p,
                pos2(trend.left() + 121., y),
                L,
                error,
                12.,
                rgb(177, 61, 34),
            );
        } else if self.pending || chart.end == 0 {
            text(&p, pos2(trend.left() + 121., y), L, "正在读取…", 13., MUTED);
        } else if !state.connected {
            text(
                &p,
                pos2(trend.left() + 121., y),
                L,
                if state.error.is_some() {
                    "状态未知"
                } else {
                    "未连接"
                },
                13.,
                MUTED,
            );
        } else if self.view.counters.is_none() {
            text(
                &p,
                pos2(trend.left() + 121., y),
                L,
                "暂时无法读取网卡流量",
                13.,
                MUTED,
            );
        }
        let width = (body.width() - 16.) / 2.;
        let average = fixed || !state.connected;
        for (i, (label, color)) in SERIES.into_iter().enumerate() {
            let r = Rect::from_min_size(
                body.min + vec2(i as f32 * (width + 16.), 0.),
                vec2(width, 146.),
            );
            card(&p, r);
            let x = r.left() + 24.;
            let y = r.top();
            p.circle_filled(pos2(x + 4., y + 28.), 4., color);
            let mode = if average { "平均" } else { "实时" };
            text(
                &p,
                pos2(x + 17., y + 28.),
                L,
                format!("{mode}{label}速率"),
                15.,
                INK,
            );
            let value = if average {
                (chart.observed_ms > 0)
                    .then(|| chart.total[i] as f64 * 1000. / chart.observed_ms as f64)
            } else {
                self.view.current.map(|v| v[i])
            };
            text(
                &p,
                pos2(x, y + 70.),
                L,
                value.map_or("—".into(), speed),
                30.,
                color,
            );
            if !chart.points.is_empty() {
                text(
                    &p,
                    pos2(r.right() - 24., y + 28.),
                    R,
                    format!("峰值  {}", speed(chart.peak[i])),
                    13.,
                    MUTED,
                );
            }
            p.hline(x..=r.right() - 24., y + 99., Stroke::new(1_f32, PALE));
            text(
                &p,
                pos2(x, y + 121.),
                L,
                format!("时段{label}量"),
                14.,
                MUTED,
            );
            let total = if chart.points.is_empty() {
                "—".into()
            } else {
                amount(chart.total[i] as f64)
            };
            text(&p, pos2(r.right() - 24., y + 121.), R, total, 16., INK);
            let mut hint = "时段用量按采样时间累计，平均速率仅计算有记录的时间。".to_string();
            if let Some(bytes) = self.view.counters {
                hint.push_str(&format!(
                    "\n当前网卡累计{label} {}",
                    amount(bytes[i] as f64)
                ));
            }
            ui.interact(r, ui.id().with(("traffic-card", i)), Sense::hover())
                .on_hover_text(hint);
        }
        if chart.points.is_empty() {
            let msg = if self.pending || chart.end == 0 || !ready {
                "正在读取流量历史…"
            } else if state.connected && !fixed && self.view.counters.is_some() {
                "正在采样，几秒后显示速率…"
            } else {
                "该时段暂无流量记录，请选择其他时间范围"
            };
            text(&p, trend.center(), C, msg, 16., MUTED);
            return;
        }
        let plot = Rect::from_min_max(trend.min + vec2(104., 81.), trend.max - vec2(47., 53.));
        draw_chart(ui, plot, chart, fixed);
    }
}

fn draw_chart(ui: &Ui, plot: Rect, chart: &Chart, fixed: bool) {
    let p = ui.painter();
    let max = chart.peak[0].max(chart.peak[1]).max(4.) * 1.1;
    let span = chart.end - chart.start;
    let time_format = if span <= 180_000 {
        "%H:%M:%S"
    } else if span < DAY {
        "%H:%M"
    } else if span <= 7 * DAY {
        "%m-%d %H:%M"
    } else {
        "%m-%d"
    };
    for i in 0..=4 {
        let t = i as f32 / 4.;
        let y = plot.bottom() - plot.height() * t;
        p.hline(plot.x_range(), y, Stroke::new(1_f32, PALE));
        text(
            p,
            pos2(plot.left() - 13., y),
            R,
            speed(max * t as f64),
            12.,
            MUTED,
        );
        let label = if !fixed && i == 4 {
            "现在".into()
        } else {
            local(chart.start + span * i / 4, time_format)
        };
        text(
            p,
            pos2(plot.left() + plot.width() * t, plot.bottom() + 25.),
            C,
            label,
            13.,
            MUTED,
        );
    }
    let x = |r: &Record| {
        plot.left() + plot.width() * ((r.time - chart.start) as f64 / span as f64) as f32
    };
    let point = |r: &Record, i: usize| {
        pos2(
            x(r),
            plot.bottom() - plot.height() * (r.rates()[i] / max) as f32,
        )
    };
    for group in chart.points.chunk_by(|_, r| !r.gap) {
        for (i, (_, color)) in SERIES.into_iter().enumerate() {
            if group.len() == 1 || x(group.last().unwrap()) - x(&group[0]) < 1. {
                for r in group {
                    p.circle_filled(point(r, i), 2.5, color);
                }
            } else {
                let line = group.iter().map(|r| point(r, i)).collect::<Vec<_>>();
                p.add(Shape::line(line, Stroke::new(2.2_f32, color)));
            }
        }
    }
    let latest = chart.points.last().unwrap();
    for (i, (_, color)) in SERIES.into_iter().enumerate() {
        p.circle_filled(point(latest, i), 3.5, color);
    }
    if let Some(mouse) = ui
        .ctx()
        .pointer_hover_pos()
        .filter(|_| ui.rect_contains_pointer(plot))
    {
        let r = chart
            .points
            .iter()
            .min_by(|a, b| (x(a) - mouse.x).abs().total_cmp(&(x(b) - mouse.x).abs()))
            .unwrap();
        if (x(r) - mouse.x).abs() <= 22. {
            p.vline(x(r), plot.y_range(), Stroke::new(1_f32, MUTED));
            for (i, (_, color)) in SERIES.into_iter().enumerate() {
                p.circle_filled(point(r, i), 4., color);
            }
            let left = if x(r) > plot.center().x {
                x(r) - 194.
            } else {
                x(r) + 12.
            };
            let tip = Rect::from_min_size(pos2(left, plot.top()), vec2(182., 89.));
            p.rect_filled(tip, 10, INK);
            text(
                p,
                tip.min + vec2(14., 19.),
                L,
                local(r.time, "%Y-%m-%d %H:%M:%S"),
                13.,
                rgb(190, 218, 227),
            );
            for (i, (name, _)) in SERIES.into_iter().enumerate() {
                text(
                    p,
                    tip.min + vec2(14., 45. + i as f32 * 23.),
                    L,
                    format!("{name}   {}", speed(r.rates()[i])),
                    14.,
                    WHITE,
                );
            }
        }
    }
}
