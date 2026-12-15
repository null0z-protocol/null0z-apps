//! Help: a topic a screen, each a few questions and their answers, from the words file.

use crate::{App, Message, Screen, icon, style, word};
use iced::widget::{Column, button, column, container, row, text};
use iced::{Alignment, Element, Length};

/// A topic: its name, the screen it is about, and its questions with their answers.
type Topic = (&'static str, Option<Screen>, &'static [(&'static str, &'static str)]);

#[rustfmt::skip]
const TOPICS: [Topic; 12] = [
    ("help.topic.start", None,                   &[("help.start.q1", "help.start.a1"), ("help.start.q2", "help.start.a2"), ("help.start.q3", "help.start.a3"), ("help.start.q4", "help.start.a4")]),
    ("nav.home",         Some(Screen::Home),     &[("help.home.q1", "help.home.a1"), ("help.home.q2", "help.home.a2"), ("help.home.q3", "help.home.a3")]),
    ("nav.send",         Some(Screen::Send),     &[("help.send.q1", "help.send.a1"), ("help.send.q2", "help.send.a2"), ("help.send.q3", "help.send.a3"), ("help.send.q4", "help.send.a4"), ("help.send.q5", "help.send.a5")]),
    ("nav.receive",      Some(Screen::Receive),  &[("help.receive.q1", "help.receive.a1"), ("help.receive.q2", "help.receive.a2")]),
    ("help.topic.move",  Some(Screen::Move),     &[("help.move.q1", "help.move.a1"), ("help.move.q2", "help.move.a2"), ("help.move.q3", "help.move.a3"), ("help.move.q4", "help.move.a4")]),
    ("nav.activity",     Some(Screen::Activity), &[("help.activity.q1", "help.activity.a1"), ("help.activity.q2", "help.activity.a2")]),
    ("nav.run",          Some(Screen::Node),     &[("help.run.q1", "help.run.a1"), ("help.run.q2", "help.run.a2"), ("help.run.q3", "help.run.a3")]),
    ("nav.mining",       None,                   &[("help.mining.q1", "help.mining.a1"), ("help.mining.q2", "help.mining.a2"), ("help.mining.q3", "help.mining.a3"), ("help.mining.q4", "help.mining.a4"), ("help.mining.q5", "help.mining.a5")]),
    ("nav.node",         None,                   &[("help.node.q1", "help.node.a1"), ("help.node.q2", "help.node.a2"), ("help.node.q3", "help.node.a3")]),
    ("nav.network",      Some(Screen::Network),  &[("help.network.q1", "help.network.a1"), ("help.network.q2", "help.network.a2"), ("help.network.q3", "help.network.a3"), ("help.network.q4", "help.network.a4")]),
    ("nav.settings",     Some(Screen::Settings), &[("help.settings.q1", "help.settings.a1"), ("help.settings.q2", "help.settings.a2"), ("help.settings.q3", "help.settings.a3")]),
    ("help.topic.words", None,                   &[("help.words.q1", "help.words.a1"), ("help.words.q2", "help.words.a2"), ("help.words.q3", "help.words.a3"), ("help.words.q4", "help.words.a4")]),
];

/// The topic about `screen`: Getting started for one with none of its own, the 24 words for the screens that
/// show or take them.
pub fn topic(screen: Screen) -> usize {
    match screen {
        Screen::Words | Screen::Check | Screen::Restore => TOPICS.len() - 1,
        Screen::Mining => 7,
        Screen::Sending | Screen::Sent | Screen::Failed => 2,
        _ => TOPICS.iter().position(|(_, about, _)| *about == Some(screen)).unwrap_or(0),
    }
}

impl App {
    /// Help: the topics, and the questions of the one chosen. `links` is whether the topic's screen can be opened
    /// from here, which it cannot before the wallet is open.
    pub fn help(&self, links: bool) -> Element<'_, Message> {
        let topics = TOPICS.iter().enumerate().map(|(at, (name, ..))| {
            let current = at == self.topic;
            let colour = if current { style::INK } else { style::MUTED };
            button(row![text(word(name)).width(Length::Fill), icon("right", 18.0, colour)].align_y(Alignment::Center))
                .style(style::nav(current))
                .padding([10, 12])
                .width(Length::Fill)
                .on_press(Message::Topic(at))
                .into()
        });
        let (name, about, asked) = TOPICS[self.topic.min(TOPICS.len() - 1)];
        // Mining and Node are in the list of screens only while a node runs.
        let about = match name {
            "nav.mining" if self.node.0.is_some() => Some(Screen::Mining),
            "nav.node" if self.node.0.is_some() => Some(Screen::Node),
            _ => about,
        };
        let open = about.filter(|_| links).map(|screen| {
            button(row![text(word("help.open")), icon("right", 18.0, style::INK)].spacing(8).align_y(Alignment::Center))
                .style(style::inside)
                .padding([9, 18])
                .on_press(Message::Go(screen))
        });
        let head = row![text(word(name)).size(20).font(style::BOLD).color(style::HEAD).width(Length::Fill)]
            .push(open)
            .align_y(Alignment::Center);
        let answers = asked.iter().flat_map(|(question, answer)| {
            [
                crate::settings::rule(),
                column![text(word(question)).color(style::HEAD), text(word(answer)).color(style::MUTED)]
                    .spacing(4)
                    .into(),
            ]
        });
        let card = Column::with_children(answers.skip(1)).spacing(18);
        row![
            Column::with_children(topics).spacing(2).width(248),
            container(column![head, card].spacing(20)).style(style::card).padding(24).width(Length::Fill),
        ]
        .spacing(24)
        .into()
    }
}
