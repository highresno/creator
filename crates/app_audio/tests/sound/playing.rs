//! Playing, with a sound card that does what the test says, at the times the test says.

use crate::common::{Files, Scene, content, missing, span};
use app_audio::{Feed, MixInput, Opened, OutputError, Player, Rate, SilentOutput, SoundOutput, Stereo};
use app_project::LayerId;
use app_time::{Fps, Frame};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Hands the feed to the test instead of to a sound card.
struct TestCard {
    feeds: Mutex<Sender<Feed>>,
    rates: Mutex<Vec<u32>>,
}

impl SoundOutput for TestCard {
    fn open(&self, feed: Feed) -> Result<Opened, OutputError> {
        let hz = self.rates.lock().unwrap().pop().ok_or_else(|| OutputError("none left".into()))?;
        let rate = Rate::new(hz).ok_or_else(|| OutputError("busy".into()))?;
        self.feeds.lock().unwrap().send(feed).unwrap();
        Ok(Opened { rate, keep: Box::new(()) })
    }
}

struct Bench {
    scene: Scene,
    clip: LayerId,
    player: Player,
    feeds: Receiver<Feed>,
    feed: Option<Feed>,
    rate: Rate,
    /// The time of the test. Later than the real one, so nothing ever is too late.
    now: Instant,
}

/// The time from handing a sample over until it is heard.
const DELAY: Duration = Duration::from_millis(30);

impl Bench {
    /// `rates`: those of the cards that are found, one after the other.
    fn new(path: &str, length: i64, rates: &[u32]) -> Self {
        let mut scene = Scene::new(Fps::FPS_25, length);
        let clip = scene.sound(path, span(0, length));
        let (sender, feeds) = channel();
        let rates_left = Mutex::new(rates.iter().rev().copied().collect());
        let card = TestCard { feeds: Mutex::new(sender), rates: rates_left };
        let player = Player::new(Arc::new(Files::default()), Box::new(card));
        let rate = Rate::new(rates[0]).unwrap();
        Self { scene, clip, player, feeds, feed: None, rate, now: Instant::now() }
    }

    fn play(&mut self, from: i64) {
        self.player.play(self.scene.input(), Frame(from));
    }

    /// The card asks for 10 ms, and the time goes on by as much. Waits for the mixing thread if there is nothing yet:
    /// `None` = there still is nothing.
    fn tick(&mut self) -> Vec<Stereo> {
        let mut out = vec![[0.0; 2]; self.rate.hz() as usize / 100];
        if self.feed.is_none() {
            self.feed = Some(self.feeds.recv_timeout(Duration::from_secs(5)).unwrap());
        }
        let feed = self.feed.as_mut().unwrap();
        // Faster than a real card asks. So a busy computer gets the time it needs, unless there is nothing to come.
        let asked = Instant::now();
        while !feed.is_ready(self.rate) && asked.elapsed() < Duration::from_millis(300) {
            std::thread::sleep(Duration::from_millis(1));
        }
        feed.fill(&mut out, self.rate, self.now + DELAY);
        self.now += Duration::from_millis(10);
        out
    }

    /// Until there is sound. The time stands still meanwhile for who looks, as nothing was heard.
    fn until_sound(&mut self) -> Vec<Stereo> {
        for _ in 0..3000 {
            let out = self.tick();
            if out.iter().any(|s| s[0] != 0.0) {
                return out;
            }
        }
        panic!("no sound came");
    }

    fn frame(&mut self) -> i64 {
        self.player.frame_at(self.now).unwrap().0
    }
}

/// Which sample of the "count" file this is.
fn count_of(sample: Stereo) -> i64 {
    (f64::from(sample[0]) * 1_000_003.0).round() as i64
}

#[test]
fn the_picture_shows_what_is_heard_and_not_what_was_handed_over() {
    let mut b = Bench::new("48000 count", 250, &[48_000]);
    b.play(10);
    assert_eq!(b.frame(), 10, "waits on the first frame");
    let mut heard = Vec::new();
    b.until_sound();
    for _ in 0..100 {
        let at = b.now;
        let out = b.tick();
        // The first sample of this piece is heard DELAY after `at`.
        heard.push((at + DELAY, count_of(out[0])));
        let frame = b.frame();
        if let Some((_, sample)) = heard.iter().rev().find(|(when, _)| *when <= b.now) {
            assert_eq!(frame, sample / 1920, "the sound of sample {sample} is heard");
        }
    }
    assert!(b.frame() > 30);
}

#[test]
fn it_follows_the_clock_of_the_sound_card() {
    // A card that is 1 % slow: after 6 s of ours it has played 5.94 s, and so has the picture.
    let mut b = Bench::new("48000 count", 1000, &[48_000]);
    b.play(0);
    b.until_sound();
    for _ in 0..594 {
        b.tick();
        b.now += Duration::from_micros(101);
    }
    let last = count_of(*b.tick().last().unwrap());
    b.now += DELAY;
    assert_eq!(b.frame(), last / 1920);
}

#[test]
fn a_jump_is_heard_and_seen_at_once_and_in_step() {
    let mut b = Bench::new("48000 count", 900_000, &[48_000]);
    b.play(0);
    b.until_sound();
    for _ in 0..20 {
        b.tick();
    }
    // Two hours in, and a little.
    let target = 180_007;
    b.play(target);
    assert_eq!(b.frame(), target, "the picture is there at once");
    // The old sound fades out, the new one fades in, and after that every sample is the next one of the new place.
    let mut sound = Vec::new();
    for _ in 0..40 {
        sound.extend(b.tick());
    }
    let begin = sound.iter().skip(300).position(|s| s[0] != 0.0).unwrap() + 300;
    let settled = begin + 200;
    let first = count_of(sound[settled]);
    let from_target = (first - target * 1920).rem_euclid(1_000_003);
    assert!((0..=settled as i64).contains(&from_target), "{from_target} samples after the target");
    let at = |i: usize| content("x count", 48_000, (first + (i - settled) as i64) as u64);
    assert!((settled..sound.len()).all(|i| sound[i][0] == at(i)), "a sample of another place");
    assert!((target + 5..target + 11).contains(&b.frame()), "{}", b.frame());
}

#[test]
fn it_goes_round_in_the_range_without_a_gap() {
    let mut b = Bench::new("48000 count", 250, &[48_000]);
    let comp = b.scene.comp;
    b.scene.edit(|e| {
        e.comp(comp)?.range = span(100, 105);
        Ok(())
    });
    // From outside the range: begins at its start.
    b.play(3);
    assert_eq!(b.frame(), 100);
    let mut sound = b.until_sound();
    let mut frames = Vec::new();
    for _ in 0..60 {
        sound.extend(b.tick());
        frames.push(b.frame());
    }
    for (i, s) in sound.iter().enumerate().skip(200) {
        assert_eq!(count_of(*s), 192_000 + (i as i64 % 9600), "at {i}");
    }
    frames.dedup();
    assert_eq!(frames[..8], [100, 101, 102, 103, 104, 100, 101, 102]);
}

#[test]
fn a_stop_is_heard_at_once_and_does_not_click() {
    let mut b = Bench::new("48000 one", 250, &[48_000]);
    b.play(0);
    let mut sound = b.until_sound();
    sound.extend(b.tick());
    b.player.stop();
    assert!(!b.player.is_playing() && b.player.frame().is_none());
    let after = b.tick();
    assert!(after[240..].iter().all(|s| *s == [0.0; 2]));
    sound.extend(after);
    let jump = sound.windows(2).map(|w| (w[0][0] - w[1][0]).abs()).fold(0.0, f32::max);
    assert!(jump < 0.05, "{jump}");
}

#[test]
fn an_edit_while_it_plays_is_heard_soon_and_without_a_gap() {
    let mut b = Bench::new("48000 one", 250, &[48_000]);
    b.play(0);
    b.until_sound();
    b.scene.volume(b.clip, -6.0206);
    b.player.change(b.scene.input());
    let mut sound = Vec::new();
    for _ in 0..40 {
        sound.extend(b.tick());
    }
    let changed = sound.iter().position(|s| s[0] < 0.51).unwrap();
    assert!(changed < 12_000, "after {changed} samples");
    assert!(sound.iter().skip(200).all(|s| s[0] > 0.49), "no gap");
    let jump = sound.windows(2).skip(200).map(|w| (w[0][0] - w[1][0]).abs()).fold(0.0, f32::max);
    assert!(jump < 0.002, "it clicks: {jump}");
}

/// Plays, takes the card away, and gives the frame that was heard then.
fn lose_the_card(b: &mut Bench, next: u32) -> i64 {
    b.play(1000);
    b.until_sound();
    for _ in 0..50 {
        b.tick();
    }
    // The real time must have reached what was heard, as the player asks its own clock then.
    std::thread::sleep(b.now.saturating_duration_since(Instant::now()));
    let before = b.frame();
    b.feed.take().unwrap().alarm().ring();
    b.rate = Rate::new(next).unwrap();
    before
}

#[test]
fn when_the_sound_card_goes_away_it_goes_on_with_the_next_one() {
    // On the second one the samples are counted as in the file, so the place is known to the sample.
    for (first, second) in [(44_100, 48_000), (48_000, 48_000), (96_000, 48_000)] {
        let mut b = Bench::new("48000 count", 3000, &[first, second]);
        let before = lose_the_card(&mut b, second);
        b.now = Instant::now();
        b.until_sound();
        let sample = *b.tick().last().unwrap();
        let heard = count_of(sample) + 1_000_003;
        // What was heard then is at most 30 ms (the delay) and a little further than what was shown.
        let from = before * 1920;
        assert!((from..from + 9600).contains(&heard), "{first}: {heard} after {from}");
        b.now += DELAY;
        assert!((before..before + 6).contains(&b.frame()), "{first}: from {before} to {}", b.frame());
    }
}

#[test]
fn a_sound_card_that_would_not_open_is_told_and_tried_again() {
    let mut b = Bench::new("48000 count", 3000, &[48_000, 0, 48_000]);
    lose_the_card(&mut b, 48_000);
    let start = Instant::now();
    while b.player.faults().output.is_none() {
        assert!(start.elapsed() < Duration::from_secs(5), "never told");
        std::thread::sleep(Duration::from_millis(2));
    }
    b.now = Instant::now();
    b.until_sound();
    assert_eq!(b.player.faults().output, None);
}

#[test]
fn a_clock_that_trembles_never_takes_the_picture_back() {
    let mut b = Bench::new("48000 count", 250, &[48_000]);
    b.play(0);
    b.until_sound();
    for _ in 0..30 {
        b.tick();
    }
    let frame = b.frame();
    assert_eq!(b.player.frame_at(b.now - Duration::from_millis(100)), Some(Frame(frame)));
}

#[test]
fn a_file_that_is_gone_is_told_while_the_rest_plays() {
    let mut b = Bench::new("48000 one", 250, &[48_000]);
    b.scene.sound("gone", span(0, 250));
    b.play(0);
    b.until_sound();
    assert_eq!(b.player.faults().files.into_values().collect::<Vec<_>>(), [missing()]);
}

#[test]
fn without_a_sound_card_the_time_still_goes() {
    let mut scene = Scene::new(Fps::FPS_25, 250);
    scene.sound("48000 one", span(0, 250));
    let none = TestCard { feeds: Mutex::new(channel().0), rates: Mutex::default() };
    for output in [Box::new(SilentOutput) as Box<dyn SoundOutput>, Box::new(none)] {
        let mut player = Player::new(Arc::new(Files::default()), output);
        let input: MixInput = scene.input();
        player.play(input, Frame(0));
        let start = Instant::now();
        while player.frame().unwrap() < Frame(5) {
            assert!(start.elapsed() < Duration::from_secs(5), "it stands still");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(start.elapsed() >= Duration::from_millis(200), "too fast");
    }
}
