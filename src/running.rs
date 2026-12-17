//! Run a node, Mining and Node: what a node is and the switch that starts one, the dialog that asks what it should
//! do, the miner's rate over the last hour with its settings, and what the node's log says of the chain.

use crate::settings::{rule, way};
use crate::{App, Chain, Message, cap, grouped, icon, node, note, style, wallet, word, words::said};
use iced::widget::svg::{Handle, Svg};
use iced::widget::{Column, Row, button, column, container, progress_bar, row, space, text, toggler};
use iced::{Alignment, Element, Length};
use std::fmt::Write as _;

/// A figure on a card of its own: its label, the figure with its unit, and a line beneath.
fn figure<'a>(name: &'static str, value: String, unit: &str, under: String) -> Element<'a, Message> {
    let value = row![text(value).size(28).color(style::HEAD), text(unit.to_owned()).size(15).color(style::DIM)]
        .spacing(6)
        .align_y(Alignment::End);
    container(column![cap(name), value, text(under).size(13).color(style::DIM)].spacing(8))
        .style(style::card)
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// A round button holding one icon.
fn round<'a>(drawn: &'static str, pressed: Option<Message>) -> Element<'a, Message> {
    let colour = if pressed.is_some() { style::INK } else { style::FAINT };
    button(icon(drawn, 18.0, colour))
        .style(style::inside)
        .width(40)
        .height(40)
        .padding(10)
        .on_press_maybe(pressed)
        .into()
}

/// The rates of the last hour as a line over its shaded ground, 0 at the foot and the highest near the top.
fn chart<'a>(rates: &[u64]) -> Svg<'a> {
    let (wide, high) = (6_000, 2_000);
    let most = rates.iter().copied().max().unwrap_or(0).max(1).saturating_mul(115) / 100;
    // One rate alone is a level line.
    let steps = u64::try_from(rates.len().max(2) - 1).unwrap_or(1);
    let mut line = String::new();
    for (at, rate) in (0u64..).zip(rates.iter().chain(rates.last().filter(|_| rates.len() == 1))) {
        let _ = write!(line, "{},{} ", at * wide / steps, high - rate.saturating_mul(high) / most.max(1));
    }
    let drawn = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {wide} {high}' preserveAspectRatio='none'>\
         <path d='M0 5H{wide}M0 {half}H{wide}M0 {foot}H{wide}' stroke='#242624' stroke-width='10' fill='none'/>\
         <polygon points='0,{high} {line}{wide},{high}' fill='#3ee6b0' fill-opacity='0.12'/>\
         <polyline points='{line}' fill='none' stroke='#3ee6b0' stroke-width='20' stroke-linejoin='round'/></svg>",
        half = high / 2,
        foot = high - 5,
    );
    Svg::new(Handle::from_memory(drawn.into_bytes()))
        .width(Length::Fill)
        .height(200)
        .content_fit(iced::ContentFit::Fill)
}

impl App {
    /// Run a node while none runs: what one is, the switch that starts it, and what it needs.
    pub fn run_off(&self) -> Element<'_, Message> {
        let reward = format!("{} {}", wallet::coins(node::REWARD), word("unit.nlz"));
        let switch = toggler(false).size(22).style(style::switch).on_toggle(|_| Message::Asking(true));
        let point = |drawn: &'static str, title: &'static str, line: String| {
            let ground = container(icon(drawn, 18.0, style::MUTED))
                .style(style::block(style::FIELD, 12.0))
                .center_x(40)
                .center_y(40);
            row![
                ground,
                column![text(word(title)).color(style::HEAD), text(line).size(13).color(style::MUTED)].spacing(2)
            ]
            .spacing(16)
            .align_y(Alignment::Center)
        };
        let about = column![
            row![
                column![
                    text(word("run.is_off")).size(17).font(style::BOLD).color(style::HEAD),
                    if self.died {
                        text(word("run.died")).size(13).color(style::WARN).into()
                    } else {
                        note(word("run.is_off.text"))
                    }
                ]
                .spacing(4)
                .width(Length::Fill),
                switch,
            ]
            .spacing(24)
            .align_y(Alignment::Center),
            rule(),
            point("node", "run.node", word("run.node.text").to_owned()),
            point("pick", "run.mine", said("run.mine.text", &[("reward", &reward)])),
        ]
        .spacing(20);
        let need = |name: &'static str| {
            row![icon("check", 18.0, style::DIM), text(word(name))].spacing(12).align_y(Alignment::Center)
        };
        let needs = column![cap("run.needs"), need("run.needs.disk"), need("run.needs.on")].spacing(14);
        row![
            container(about).style(style::card).padding(24).width(Length::FillPortion(3)),
            container(needs).style(style::card).padding(24).width(Length::FillPortion(2)),
        ]
        .spacing(24)
        .into()
    }

    /// The dialog Run a node's switch opens: a node alone or one that mines, where its rewards go, and Start.
    pub fn asking(&self) -> Element<'_, Message> {
        let mine = self.node.1;
        let reward = format!("{} {}", wallet::coins(node::REWARD), word("unit.nlz"));
        let role = |chosen: bool, mines: bool, title: &'static str, line: String, drawn: &'static str| {
            let lit = if chosen { style::GREEN } else { style::CARD };
            let dot = container(space()).width(8).height(8).style(style::fill(lit));
            let ring = container(dot).style(style::radio(chosen)).center_x(18).center_y(18);
            let said = column![
                text(word(title)).font(style::BOLD).color(style::HEAD),
                text(line).size(13).color(style::MUTED)
            ]
            .spacing(2)
            .width(Length::Fill);
            button(row![ring, said, icon(drawn, 18.0, style::DIM)].spacing(14).align_y(Alignment::Center))
                .style(style::choice(chosen))
                .padding([16, 20])
                .width(Length::Fill)
                .on_press(Message::Mine(mines))
        };
        let close = button(icon("x", 18.0, style::INK))
            .style(style::inside)
            .width(40)
            .height(40)
            .padding(10)
            .on_press(Message::Asking(false));
        let rewards = mine.then(|| {
            column![
                row![text(word("settings.rewards")).color(style::HEAD).width(Length::Fill), self.rewards()]
                    .align_y(Alignment::Center),
                note(word(if self.kept.public { "first.rewards.public.text" } else { "first.rewards.private.text" })),
            ]
            .spacing(10)
        });
        let later = row![icon("help", 16.0, style::DIM), note(word("first.later"))].spacing(10);
        let no = button(text(word("run.ask.no"))).style(style::tall).padding([14, 22]).on_press(Message::Asking(false));
        let yes = button(text(word("run.ask.yes")).font(style::BOLD)).style(style::act).padding([14, 24]);
        let dialog = column![
            row![text(word("run.ask.title")).size(20).font(style::BOLD).color(style::HEAD).width(Length::Fill), close]
                .align_y(Alignment::Center),
            role(!mine, false, "first.role.node", word("first.role.node.text").to_owned(), "node"),
            role(mine, true, "first.role.miner", said("first.role.miner.text", &[("reward", &reward)]), "pick"),
        ]
        .push(rewards)
        .push(later)
        .push(row![space().width(Length::Fill), no, yes.on_press(Message::Start)].spacing(12))
        .spacing(20);
        container(dialog).style(style::dialog).padding(28).max_width(544).into()
    }

    /// Where mining's rewards go: the private balance or the public one.
    fn rewards(&self) -> Element<'_, Message> {
        let to = |public: bool, name: &'static str| {
            way(self.kept.public == public, word(name).to_owned(), Message::Rewards(public))
        };
        container(row![to(false, "balance.private"), to(true, "balance.public")]).style(style::track).padding(3).into()
    }

    /// Mining: the switch, the rate now and over the last hour, what it has found, and its settings.
    pub fn mining(&self) -> Element<'_, Message> {
        let (seen, on) = (&self.node.2, self.node.1);
        let reward = format!("{} {}", wallet::coins(node::REWARD), word("unit.nlz"));
        let lit = if on { style::GREEN } else { style::DIM };
        let state = row![
            container(space()).width(8).height(8).style(style::fill(lit)),
            text(word(if on { "mining.on" } else { "mining.off" })).size(17).color(style::HEAD).width(Length::Fill),
            toggler(on).size(22).style(style::switch).on_toggle(Message::Mining),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let rate = seen.rate.filter(|_| on).unwrap_or(0);
        let rate = row![
            text(grouped(rate)).size(56).color(if on { style::HEAD } else { style::DIM }),
            container(text(word("mining.unit")).color(style::DIM)).padding(iced::padding::bottom(12)),
        ]
        .spacing(12)
        .align_y(Alignment::End);
        let small = |name: &'static str| text(word(name)).font(style::MONO).size(11).color(style::DIM);
        let hour = (on && !seen.rates.is_empty()).then(|| {
            column![
                chart(&seen.rates),
                row![small("mining.hour_ago"), space().width(Length::Fill), small("mining.now")]
            ]
            .spacing(8)
        });
        let off = (!on).then(|| note(&said("mining.off.note", &[("reward", &reward)])));
        let now = container(column![state, rate].push(hour).push(off).spacing(16))
            .style(style::card)
            .padding(24)
            .width(Length::Fill);
        let last = seen
            .last
            .as_ref()
            .map_or_else(|| word("mining.found.since").to_owned(), |time| said("mining.found.last", &[("time", time)]));
        let earned = wallet::coins(seen.found.saturating_mul(node::REWARD));
        let to = if self.kept.public { "mining.earned.public" } else { "mining.earned.private" };
        // A block alone every so many seconds, at this rate: as blocks a day, or the days one takes.
        let day = 86_400;
        let (pace, unit) = match seen.alone.filter(|&alone| on && alone > 0) {
            Some(alone) if alone > day => {
                ("1".to_owned(), said("mining.pace.days", &[("n", &alone.div_ceil(day).to_string())]))
            }
            Some(alone) if day / alone == 1 => ("1".to_owned(), word("mining.pace.unit").to_owned()),
            Some(alone) => (grouped(day / alone), word("mining.pace.units").to_owned()),
            None => ("\u{2026}".to_owned(), String::new()),
        };
        let figures = row![
            figure("mining.found", grouped(seen.found), "", last),
            figure("mining.earned", self.amount(earned), word("unit.nlz"), word(to).to_owned()),
            figure("mining.pace", pace, &unit, word("mining.pace.note").to_owned()),
        ]
        .spacing(16)
        // Room for a caption on two lines, which a narrow window makes of it.
        .height(164);
        let most = std::thread::available_parallelism().map_or(1, |most| u16::try_from(most.get()).unwrap_or(u16::MAX));
        let threads = self.kept.threads.min(most);
        let stepper = row![
            round("minus", (threads > 1).then(|| Message::Threads(threads - 1))),
            text(said("mining.threads.of", &[("n", &threads.to_string()), ("most", &most.to_string())]))
                .width(84)
                .align_x(Alignment::Center),
            round("plus", (threads < most).then(|| Message::Threads(threads + 1))),
        ]
        .spacing(4)
        .align_y(Alignment::Center);
        let cells: Vec<u16> = (0..most).collect();
        let cells = cells.chunks(8).map(|eight| {
            let cells = eight.iter().map(|&at| {
                let lit = if at < threads { style::INK } else { style::FIELD };
                container(space()).width(Length::Fill).height(22).style(style::block(lit, 6.0)).into()
            });
            Row::with_children(cells).spacing(6).into()
        });
        let fast =
            |fast: bool, name: &'static str| way(self.kept.fast == fast, word(name).to_owned(), Message::Fast(fast));
        let fast = container(row![fast(true, "mining.fast.on"), fast(false, "mining.fast.off")])
            .style(style::track)
            .padding(3);
        let head = |name: &'static str| text(word(name)).color(style::HEAD).width(Length::Fill);
        let settings = column![
            cap("nav.settings"),
            row![head("mining.threads"), stepper].align_y(Alignment::Center),
            Column::with_children(cells).spacing(6),
            note(word("mining.threads.note")),
            rule(),
            row![head("mining.fast"), fast].align_y(Alignment::Center),
            note(word("mining.fast.note")),
            rule(),
            row![head("mining.rewards"), self.rewards()].align_y(Alignment::Center),
            note(word("mining.restart")),
            row![icon("help", 16.0, style::DIM), note(word("mining.idle"))].spacing(10),
        ]
        .spacing(16);
        row![
            column![now, figures].spacing(24).width(Length::Fill),
            container(settings).style(style::card).padding(24).width(368),
        ]
        .spacing(24)
        .into()
    }

    /// Since when the node runs, at which port, and the button that stops it.
    fn node_run(&self) -> Column<'_, Message> {
        let since =
            self.node.2.since.as_ref().map(|time| text(said("node.running", &[("time", time)])).color(style::HEAD));
        let stopping = self.stopping.is_some();
        let name = text(word(if stopping { "node.stopping" } else { "node.stop" }));
        let stop = button(row![icon("stop", 18.0, style::INK), name].spacing(8).align_y(Alignment::Center))
            .style(style::inside)
            .padding([9, 18])
            .on_press_maybe((!stopping).then_some(Message::Stop));
        let moved = self.moved.map(|(asked, port)| {
            note(&said("node.moved", &[("asked", &asked.to_string()), ("port", &port.to_string())]))
        });
        // The port the node took, which is the next free one where the asked one was held.
        let port =
            text(said("node.port", &[("port", &self.port().to_string())])).font(style::MONO).size(12).color(style::DIM);
        column![]
            .push(since)
            .push(port)
            .push(stop)
            .push(note(word(if stopping { "node.stopping.note" } else { "node.stop.note" })))
            .push(moved)
            .spacing(14)
    }

    /// Node, while one runs: how far it is, its figures, the latest blocks, and the button that stops it.
    pub fn node_on(&self) -> Element<'_, Message> {
        let (seen, mine) = (&self.node.2, self.node.1);
        // The chain's height is the one the side list shows, the wallet's; this node's own, while it fetches, is
        // said beneath it.
        let height = match self.chain {
            Chain::Read(height) | Chain::Reading(Some(height), _) => Some(height),
            _ => seen.height,
        };
        let behind = seen.height.zip(height).filter(|(own, height)| own < height);
        let catching = behind.map(|(own, all)| {
            // In thousandths, which a bar's part and a percentage are both made from.
            let part = u16::try_from(own.saturating_mul(1_000) / all.max(1)).unwrap_or(1_000);
            let of = said("node.catching.of", &[("height", &grouped(own)), ("all", &grouped(all))]);
            let bar = progress_bar(0.0..=1_000.0, f32::from(part)).girth(3).style(|_| progress_bar::Style {
                background: style::EDGE2.into(),
                bar: style::GREEN.into(),
                border: iced::border::rounded(99),
            });
            let said = column![
                text(word("node.catching")).size(17).font(style::BOLD).color(style::HEAD),
                note(word("node.catching.text"))
            ]
            .spacing(4)
            .width(Length::Fill);
            let percent = text(format!("{}%", part / 10)).size(28).color(style::HEAD);
            container(
                column![
                    row![said, percent].spacing(24).align_y(Alignment::Center),
                    bar,
                    text(of).size(13).color(style::DIM)
                ]
                .spacing(14),
            )
            .style(style::card)
            .padding(24)
            .width(Length::Fill)
        });
        let count = |value: Option<u64>| value.map_or_else(|| "\u{2026}".to_owned(), grouped);
        // Until the node has said its own height, the one shown is the wallet's, and nothing is known of the node's.
        let own = match (behind, seen.height) {
            (Some((own, _)), _) => said("node.behind", &[("height", &grouped(own))]),
            (None, Some(_)) => word("node.up").to_owned(),
            (None, None) => word("node.starting").to_owned(),
        };
        let last = seen
            .last
            .as_ref()
            .map_or_else(|| word("mining.found.since").to_owned(), |time| said("mining.found.last", &[("time", time)]));
        let rate = if mine { word("mining.unit") } else { word("node.rate.off") };
        let figures = row![
            figure("node.height", count(height), "", own),
            figure("node.peers", count(seen.peers), "", word("node.peers.note").to_owned()),
            figure("node.rate", count(seen.rate.filter(|_| mine).or(Some(0))), "", rate.to_owned()),
            figure("mining.found", grouped(seen.found), "", last),
        ]
        .spacing(16)
        // Room for a caption on two lines, which a narrow window makes of it.
        .height(164);
        let (narrow, wide) = (Length::FillPortion(2), Length::FillPortion(3));
        let cell = |said: String| text(said).width(narrow);
        let blocks = seen.blocks.iter().flat_map(|(block, time, own)| {
            let by = word(if *own { "node.by.own" } else { "node.by.other" });
            [
                rule(),
                row![
                    cell(grouped(*block)),
                    cell(time.clone()),
                    text(by).color(if *own { style::GREEN } else { style::MUTED }).width(wide).align_x(Alignment::End)
                ]
                .padding([14, 8])
                .into(),
            ]
        });
        let none = seen.blocks.is_empty().then(|| note(word("node.recent.none")));
        let recent = column![
            text(word("node.recent")).size(17).font(style::BOLD).color(style::HEAD),
            row![
                cap("node.col.block").width(narrow),
                cap("node.col.when").width(narrow),
                cap("node.col.by").width(wide).align_x(Alignment::End)
            ]
            .padding([4, 8]),
            Column::with_children(blocks),
        ]
        .push(none)
        .spacing(8);
        let run = self.node_run();
        column![]
            .push(catching)
            .push(figures)
            .push(
                row![
                    container(recent).style(style::card).padding(24).width(Length::Fill),
                    container(run).style(style::card).padding(24).width(368),
                ]
                .spacing(24),
            )
            .spacing(24)
            .into()
    }
}
