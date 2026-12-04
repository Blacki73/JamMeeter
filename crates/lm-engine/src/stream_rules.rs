//! Single streams moved out of their application's group (a Firefox tab on
//! another strip than the rest of Firefox).
//!
//! PipeWire gives a browser tab no identity: all of Firefox's streams carry
//! the same properties except `media.name` (the page title) and their ids
//! (checked on the user's system 2026-12-04). Reloading a page or opening
//! another one ends the tab's stream and starts a new one. So a moved stream
//! is followed like this:
//!
//! - while it runs, by its id, whatever its title becomes;
//! - when it has ended, a new stream of the same application takes its place
//!   if it has the same title (reload), or else if it starts within
//!   [`FOLLOW`] after the end (other page in the same tab, played soon).
//!
//! This is a guess, not an identity: another tab of the same application
//! that starts playing within `FOLLOW` after a moved tab was closed lands on
//! the moved tab's strip. Rules live only while LinuxMeeter runs.

use std::time::{Duration, Instant};

use lm_protocol::StripId;

/// How long after a moved stream ended a new stream of the same application
/// counts as its successor (whatever its title).
pub const FOLLOW: Duration = Duration::from_secs(10);
/// Ended rules are kept this long for a reload with the same title.
pub const KEEP: Duration = Duration::from_secs(30 * 60);
/// At most this many rules (oldest ended ones go first).
pub const MAX_RULES: usize = 32;

#[derive(Debug, Clone, PartialEq)]
struct Rule {
    app: String,
    title: Option<String>,
    strip: StripId,
    /// The stream it follows now; `None` once that one ended.
    stream: Option<u32>,
    ended: Option<Instant>,
}

#[derive(Debug, Default)]
pub struct StreamRules {
    rules: Vec<Rule>,
}

impl StreamRules {
    /// The user moved `stream` alone to `strip`. Moving it back to its
    /// application's own strip (`home`) drops the rule.
    pub fn moved(&mut self, app: &str, stream: u32, title: Option<&str>, strip: StripId, home: Option<StripId>) {
        self.rules.retain(|r| r.stream != Some(stream));
        if home == Some(strip) {
            return;
        }
        self.rules.push(Rule {
            app: app.to_string(),
            title: title.map(str::to_string),
            strip,
            stream: Some(stream),
            ended: None,
        });
        self.trim();
    }

    /// The whole application was moved: its single streams follow it.
    pub fn app_moved(&mut self, app: &str) {
        self.rules.retain(|r| r.app != app);
    }

    pub fn strip_removed(&mut self, strip: StripId) {
        self.rules.retain(|r| r.strip != strip);
    }

    pub fn clear(&mut self) {
        self.rules.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// The followed stream's title changed (same tab, other page or video).
    pub fn title(&mut self, stream: u32, title: &str) {
        for r in self.rules.iter_mut().filter(|r| r.stream == Some(stream)) {
            if r.title.as_deref() != Some(title) {
                r.title = Some(title.to_string());
            }
        }
    }

    pub fn ended(&mut self, stream: u32, now: Instant) {
        for r in self.rules.iter_mut().filter(|r| r.stream == Some(stream)) {
            r.stream = None;
            r.ended = Some(now);
        }
    }

    /// Whether a new stream of `app` could be a successor: then its
    /// placement waits for its title.
    pub fn waiting(&self, app: &str, now: Instant) -> bool {
        self.rules.iter().any(|r| r.app == app && r.ended.is_some_and(|t| now.duration_since(t) < KEEP))
    }

    /// A new stream of `app` (title if known by now): the strip of the rule
    /// it takes over, if any. Same title first (the most recently ended),
    /// else the most recently ended rule within [`FOLLOW`].
    pub fn place(&mut self, app: &str, stream: u32, title: Option<&str>, now: Instant) -> Option<StripId> {
        self.forget_old(now);
        let open = |r: &&mut Rule| r.app == app && r.stream.is_none();
        let latest = |a: &&mut Rule, b: &&mut Rule| a.ended.cmp(&b.ended);
        let by_title = title.and_then(|t| {
            self.rules.iter_mut().filter(open).filter(|r| r.title.as_deref() == Some(t)).max_by(latest)
        });
        let rule = match by_title {
            Some(r) => r,
            None => self
                .rules
                .iter_mut()
                .filter(open)
                .filter(|r| r.ended.is_some_and(|t| now.duration_since(t) <= FOLLOW))
                .max_by(latest)?,
        };
        rule.stream = Some(stream);
        rule.ended = None;
        if let Some(t) = title {
            rule.title = Some(t.to_string());
        }
        Some(rule.strip)
    }

    fn forget_old(&mut self, now: Instant) {
        self.rules.retain(|r| r.ended.is_none_or(|t| now.duration_since(t) < KEEP));
    }

    fn trim(&mut self) {
        while self.rules.len() > MAX_RULES {
            // Oldest ended first; running ones only if nothing else is left.
            let i = self
                .rules
                .iter()
                .enumerate()
                .filter(|(_, r)| r.ended.is_some())
                .min_by_key(|(_, r)| r.ended)
                .map_or(0, |(i, _)| i);
            self.rules.remove(i);
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.rules.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FF: &str = "Firefox";
    const SYSTEM: StripId = 1;
    const MUSIC: StripId = 2;

    fn at(t0: Instant, s: u64) -> Instant {
        t0 + Duration::from_secs(s)
    }

    /// Reload: the stream ends, a new one with the same title appears (maybe
    /// only once the video starts, long after FOLLOW).
    #[test]
    fn a_reloaded_tab_returns_to_its_strip_by_title() {
        let t0 = Instant::now();
        let mut r = StreamRules::default();
        r.moved(FF, 10, Some("Soul With Me - YouTube"), MUSIC, Some(SYSTEM));
        r.ended(10, at(t0, 1));
        assert!(r.waiting(FF, at(t0, 2)));
        assert_eq!(r.place(FF, 11, Some("Soul With Me - YouTube"), at(t0, 60)), Some(MUSIC));
        // The new stream is followed now.
        r.ended(11, at(t0, 70));
        assert_eq!(r.place(FF, 12, Some("Soul With Me - YouTube"), at(t0, 71)), Some(MUSIC));
    }

    /// Another page in the same tab: new title, but it plays right away.
    #[test]
    fn a_new_page_in_the_tab_follows_when_it_plays_soon() {
        let t0 = Instant::now();
        let mut r = StreamRules::default();
        r.moved(FF, 10, Some("Video A - YouTube"), MUSIC, Some(SYSTEM));
        r.ended(10, at(t0, 0));
        assert_eq!(r.place(FF, 11, Some("Ganz andere Seite"), at(t0, 4)), Some(MUSIC));
        // Too late: no guess.
        r.ended(11, at(t0, 10));
        assert_eq!(r.place(FF, 12, Some("Noch eine Seite"), at(t0, 10 + 11)), None);
    }

    /// YouTube's next video keeps the stream; only the title changes. The
    /// rule follows the stream, and a later reload matches the new title.
    #[test]
    fn title_changes_of_the_running_stream_are_followed() {
        let t0 = Instant::now();
        let mut r = StreamRules::default();
        r.moved(FF, 10, Some("Video A"), MUSIC, Some(SYSTEM));
        r.title(10, "Video B");
        r.ended(10, at(t0, 0));
        assert_eq!(r.place(FF, 11, Some("Video A"), at(t0, 100)), None, "old title no longer counts");
        assert_eq!(r.place(FF, 12, Some("Video B"), at(t0, 100)), Some(MUSIC));
    }

    /// Other tabs, other applications and running moved streams are left
    /// alone.
    #[test]
    fn unrelated_streams_are_not_taken() {
        let t0 = Instant::now();
        let mut r = StreamRules::default();
        r.moved(FF, 10, Some("Tab A"), MUSIC, Some(SYSTEM));
        // Still running: a new tab is not its successor.
        assert!(!r.waiting(FF, t0));
        assert_eq!(r.place(FF, 11, Some("Tab B"), t0), None);
        r.ended(10, t0);
        assert_eq!(r.place("haruna", 12, Some("Tab A"), at(t0, 1)), None, "other application");
        assert_eq!(r.place(FF, 13, Some("Tab C"), at(t0, 2)), Some(MUSIC), "within FOLLOW: taken as successor");
    }

    /// Two moved tabs, both reloaded: each finds its own strip by title;
    /// without a title match the most recently ended one wins.
    #[test]
    fn two_moved_tabs_keep_their_own_strips() {
        const CHAT: StripId = 3;
        let t0 = Instant::now();
        let mut r = StreamRules::default();
        r.moved(FF, 10, Some("Musik"), MUSIC, Some(SYSTEM));
        r.moved(FF, 20, Some("Call"), CHAT, Some(SYSTEM));
        r.ended(10, at(t0, 0));
        r.ended(20, at(t0, 1));
        assert_eq!(r.place(FF, 21, Some("Call"), at(t0, 2)), Some(CHAT));
        assert_eq!(r.place(FF, 11, Some("Musik"), at(t0, 3)), Some(MUSIC));
        r.ended(11, at(t0, 4));
        r.ended(21, at(t0, 5));
        assert_eq!(r.place(FF, 30, Some("?"), at(t0, 6)), Some(CHAT), "most recently ended");
    }

    #[test]
    fn moving_back_home_or_moving_the_app_drops_rules() {
        let t0 = Instant::now();
        let mut r = StreamRules::default();
        r.moved(FF, 10, Some("A"), MUSIC, Some(SYSTEM));
        r.moved(FF, 10, Some("A"), SYSTEM, Some(SYSTEM));
        assert_eq!(r.len(), 0, "dragged back to Firefox's strip");
        r.moved(FF, 10, Some("A"), MUSIC, Some(SYSTEM));
        r.moved(FF, 11, Some("B"), MUSIC, Some(SYSTEM));
        r.app_moved(FF);
        r.ended(10, t0);
        assert_eq!(r.place(FF, 12, Some("A"), t0), None);
        r.moved(FF, 13, Some("C"), MUSIC, None);
        r.strip_removed(MUSIC);
        assert_eq!(r.len(), 0);
    }

    #[test]
    fn old_rules_are_forgotten_and_the_count_is_capped() {
        let t0 = Instant::now();
        let mut r = StreamRules::default();
        r.moved(FF, 10, Some("A"), MUSIC, Some(SYSTEM));
        r.ended(10, t0);
        assert_eq!(r.place(FF, 11, Some("A"), t0 + KEEP + Duration::from_secs(1)), None);
        assert!(!r.waiting(FF, t0 + KEEP));
        for i in 0..(MAX_RULES as u32 + 5) {
            r.moved(FF, 100 + i, Some("x"), MUSIC, Some(SYSTEM));
            r.ended(100 + i, at(t0, i as u64));
        }
        assert_eq!(r.len(), MAX_RULES);
        // The newest survive.
        assert_eq!(r.place(FF, 999, Some("x"), at(t0, 40)), Some(MUSIC));
    }
}
