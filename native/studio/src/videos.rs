//! The videos to choose from, and the order they are listed in.

use std::cmp::Ordering;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Date {
    /// Since 1970.
    pub ms: f64,
    /// In local time.
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    pub file: String,
    pub created: Date,
    pub edited: Date,
    /// Unknown until the video has been measured.
    pub seconds: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Name,
    Created,
    Edited,
    Length,
}

impl Key {
    pub const ALL: [Self; 4] = [Self::Name, Self::Created, Self::Edited, Self::Length];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Created => "Created",
            Self::Edited => "Edited",
            Self::Length => "Length",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    pub key: Key,
    pub descending: bool,
}

impl Default for Order {
    fn default() -> Self {
        Self { key: Key::Edited, descending: true }
    }
}

impl Order {
    /// Sorts by `key`, or turns the order around if it already does. Names
    /// begin with A; the rest with the newest or longest.
    pub fn choose(self, key: Key) -> Self {
        let descending = if key == self.key { !self.descending } else { key != Key::Name };
        Self { key, descending }
    }

    /// The date to show: the one that decides the order, or the last edit.
    pub fn date(self, video: &Entry) -> &str {
        if self.key == Key::Created { &video.created.text } else { &video.edited.text }
    }

    /// Expects the videos in the order of their names, which Node knows how to
    /// sort in every language.
    pub fn sort(self, videos: &mut [Entry]) {
        let value = |video: &Entry| match self.key {
            Key::Name => None,
            Key::Created => Some(video.created.ms),
            Key::Edited => Some(video.edited.ms),
            Key::Length => video.seconds,
        };
        if self.key == Key::Name {
            if self.descending {
                videos.reverse();
            }
            return;
        }
        videos.sort_by(|a, b| match (value(a), value(b)) {
            (Some(a), Some(b)) if self.descending => b.total_cmp(&a),
            (Some(a), Some(b)) => a.total_cmp(&b),
            // Unknown ones come last either way.
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (None, None) => Ordering::Equal,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(ms: f64) -> Date {
        Date { ms, text: String::new() }
    }

    fn sorted(order: Order) -> String {
        let video = |id: &str, created, edited, seconds| Entry {
            id: id.to_owned(),
            file: String::new(),
            created: date(created),
            edited: date(edited),
            seconds,
        };
        let mut videos =
            [video("a", 3.0, 1.0, Some(20.0)), video("b", 1.0, 3.0, None), video("c", 2.0, 2.0, Some(10.0))];
        order.sort(&mut videos);
        videos.map(|v| v.id).concat()
    }

    #[test]
    fn sorts_both_ways() {
        let both = |key| [false, true].map(|descending| sorted(Order { key, descending }));
        assert_eq!(both(Key::Name), ["abc", "cba"]);
        assert_eq!(both(Key::Created), ["bca", "acb"]);
        assert_eq!(both(Key::Edited), ["acb", "bca"]);
        assert_eq!(both(Key::Length), ["cab", "acb"]);
    }

    #[test]
    fn starts_with_the_last_edited_and_turns_around() {
        let order = Order::default();
        assert_eq!(sorted(order), "bca");
        assert_eq!(sorted(order.choose(Key::Edited)), "acb");
        assert_eq!(order.choose(Key::Name), Order { key: Key::Name, descending: false });
        assert_eq!(order.choose(Key::Length), Order { key: Key::Length, descending: true });
    }
}
