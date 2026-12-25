use std::{
    io,
    net::UdpSocket,
    time::{Duration, Instant},
};
use tinyasr::{Event, Word};

const LIMIT: usize = 144;

#[derive(Default)]
pub struct Transcript {
    fixed: Vec<Word>,
    draft: Vec<Word>,
}

impl Transcript {
    pub fn update(&mut self, events: Vec<Event>) -> Option<String> {
        let mut changed = false;
        for event in events {
            match event {
                Event::Commit(words) => {
                    self.fixed.extend(words);
                    self.fixed.drain(..self.fixed.len().saturating_sub(LIMIT));
                    self.draft.clear();
                }
                Event::Partial { mut open, tail } => {
                    open.extend(tail);
                    if open.is_empty() && self.draft.is_empty() && self.fixed.is_empty() {
                        continue;
                    }
                    self.draft = open;
                }
                Event::Replace(words) => {
                    self.fixed = words;
                    self.draft.clear();
                }
                _ => continue,
            }
            changed = true;
        }
        changed.then(|| {
            let mut text = String::new();
            let mut end = 0.0;
            for w in self.fixed.iter().chain(&self.draft) {
                if w.start - end >= 4.0 {
                    text.clear();
                }
                if !text.is_empty() && !w.join {
                    text.push(' ');
                }
                text.push_str(&w.text);
                end = w.end;
            }
            window(&text)
        })
    }
}

// Count UTF-16 units conservatively for Unity. Keep the newest words and
// fall back to a character boundary for languages without spaces.
fn window(text: &str) -> String {
    let text = text.replace(char::is_control, " ");
    if text.encode_utf16().count() <= LIMIT {
        return text;
    }
    let mut room = LIMIT - 1;
    let mut start = text.len();
    for (i, c) in text.char_indices().rev() {
        if c.len_utf16() > room {
            break;
        }
        room -= c.len_utf16();
        start = i;
    }
    let mut tail = &text[start..];
    if !text[..start].ends_with(char::is_whitespace)
        && let Some((part, rest)) = tail.split_once(char::is_whitespace)
        && part.chars().count() < 32
    {
        tail = rest;
    }
    format!("…{}", tail.trim_start())
}

pub struct Chat {
    socket: UdpSocket,
    last: String,
    next: Instant,
}

impl Chat {
    pub fn new(target: std::net::SocketAddrV4) -> io::Result<Self> {
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.connect(target)?;
        Ok(Self {
            socket,
            last: String::new(),
            next: Instant::now(),
        })
    }

    // A newer hypothesis supersedes all queued text, even during cooldown.
    pub fn tick(&mut self, caption: &str) -> io::Result<()> {
        let now = Instant::now();
        if now < self.next || caption == self.last {
            return Ok(());
        }
        // OSC strings are NUL-terminated and padded to multiples of four.
        // T sends immediately, F suppresses VRChat's notification sound.
        let mut packet = b"/chatbox/input\0\0,sTF\0\0\0\0".to_vec();
        packet.extend_from_slice(caption.as_bytes());
        packet.resize((packet.len() + 4) & !3, 0);
        self.socket.send(&packet)?;
        self.last = caption.to_owned();
        self.next = now + Duration::from_secs(1);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str) -> Word {
        Word {
            text: text.into(),
            start: 0.,
            end: 1.,
            join: false,
        }
    }

    #[test]
    fn revisions_replace_only_the_uncommitted_words() {
        let mut t = Transcript::default();
        let partial = |s| Event::Partial {
            open: vec![word("a")],
            tail: vec![word(s)],
        };
        let first = t.update(vec![Event::Commit(vec![word("Take")]), partial("cap")]);
        assert_eq!(first.as_deref(), Some("Take a cap"));
        assert_eq!(t.update(vec![partial("cab")]).unwrap(), "Take a cab");
        assert_eq!(
            t.update(vec![Event::Commit(vec![word("a"), word("cab.")])])
                .unwrap(),
            "Take a cab."
        );
        let mut new = word("Hi");
        new.start = 6.;
        assert_eq!(t.update(vec![Event::Commit(vec![new])]).unwrap(), "Hi");
    }

    #[test]
    fn scroll_by_word_or_unicode_scalar() {
        assert_eq!(window(&"x".repeat(144)).len(), 144);
        let long = window(&format!("{}end", "apple ".repeat(35)));
        assert!(long.starts_with("…apple ") && long.ends_with("end"));
        for text in [long, window(&"語".repeat(185)), window(&"🌎".repeat(90))] {
            assert!((140..=144).contains(&text.encode_utf16().count()));
        }
    }

    #[test]
    fn osc_sends_latest_utf8_with_padding() {
        let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
        receiver
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let mut chat =
            Chat::new(receiver.local_addr().unwrap().to_string().parse().unwrap()).unwrap();
        chat.tick("first").unwrap();
        chat.tick("stale").unwrap();
        chat.next = Instant::now();
        chat.tick("café").unwrap();
        let mut buf = [0; 256];
        receiver.recv(&mut buf).unwrap();
        let n = receiver.recv(&mut buf).unwrap();
        assert_eq!(
            &buf[..n],
            "/chatbox/input\0\0,sTF\0\0\0\0café\0\0\0".as_bytes()
        );
    }
}
