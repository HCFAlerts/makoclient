#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicContext {
    Menu,
    Game,
    Creative,
    Nether,
    End,
    EndBoss,
    Credits,
}

impl MusicContext {
    pub fn event(self) -> &'static str {
        match self {
            Self::Menu => "music.menu",
            Self::Game => "music.game",
            Self::Creative => "music.game.creative",
            Self::Nether => "music.game.nether",
            Self::End => "music.game.end",
            Self::EndBoss => "music.game.end.dragon",
            Self::Credits => "music.game.end.credits",
        }
    }

    pub fn delay_seconds(self) -> (f64, f64) {
        match self {
            Self::Menu => (1.0, 30.0),
            Self::Game => (600.0, 1200.0),
            Self::Creative | Self::Nether => (60.0, 180.0),
            Self::End => (300.0, 1200.0),
            Self::EndBoss => (0.0, 0.0),
            Self::Credits => (4.0, 4.0),
        }
    }
}

const FIRST_DELAY_SECONDS: f64 = 5.0;

#[derive(Debug, Clone, Copy)]
pub struct Scheduler {
    next_at: f64,
    context: Option<MusicContext>,
}

impl Scheduler {
    pub fn new(now: f64) -> Self {
        Self {
            next_at: now + FIRST_DELAY_SECONDS,
            context: None,
        }
    }

    pub fn context(&self) -> Option<MusicContext> {
        self.context
    }

    fn delay(context: MusicContext, roll: f32) -> f64 {
        let (min, max) = context.delay_seconds();
        min + (max - min) * f64::from(roll.clamp(0.0, 1.0))
    }

    pub fn set_context(&mut self, context: Option<MusicContext>, now: f64, roll: f32) {
        if self.context == context {
            return;
        }
        self.context = context;
        if let Some(context) = context {
            self.next_at = self.next_at.min(now + Self::delay(context, roll));
        }
    }

    pub fn due(&self, now: f64) -> bool {
        self.context.is_some() && now >= self.next_at
    }

    pub fn track_ended(&mut self, now: f64, roll: f32) {
        if let Some(context) = self.context {
            self.next_at = self.next_at.min(now + Self::delay(context, roll));
        }
    }

    pub fn track_started(&mut self, now: f64, roll: f32) {
        if let Some(context) = self.context {
            self.next_at = now + Self::delay(context, roll);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_first_delay_and_a_context() {
        let mut scheduler = Scheduler::new(100.0);
        assert!(!scheduler.due(200.0));
        scheduler.set_context(Some(MusicContext::Menu), 100.0, 1.0);
        assert!(!scheduler.due(104.0));
        assert!(scheduler.due(105.0));
    }

    #[test]
    fn next_track_is_scheduled_after_the_delay_range() {
        let mut scheduler = Scheduler::new(0.0);
        scheduler.set_context(Some(MusicContext::Game), 0.0, 0.0);
        assert!(scheduler.due(5.0));
        scheduler.track_started(10.0, 0.0);
        assert!(!scheduler.due(609.0));
        assert!(scheduler.due(610.0));
        scheduler.track_started(10.0, 1.0);
        assert!(!scheduler.due(1209.0));
        assert!(scheduler.due(1210.0));
    }

    #[test]
    fn ending_a_track_never_delays_longer_than_planned() {
        let mut scheduler = Scheduler::new(0.0);
        scheduler.set_context(Some(MusicContext::Game), 0.0, 0.0);
        scheduler.track_started(0.0, 1.0);
        scheduler.track_ended(100.0, 0.0);
        assert!(scheduler.due(700.0));
        assert!(!scheduler.due(699.0));
    }

    #[test]
    fn changing_context_shortens_the_wait() {
        let mut scheduler = Scheduler::new(0.0);
        scheduler.set_context(Some(MusicContext::Game), 0.0, 0.0);
        scheduler.track_started(0.0, 1.0);
        scheduler.set_context(Some(MusicContext::Menu), 50.0, 0.0);
        assert!(scheduler.due(51.0));
        scheduler.set_context(None, 60.0, 0.0);
        assert!(!scheduler.due(1000.0));
    }

    #[test]
    fn events_follow_context() {
        assert_eq!(MusicContext::Menu.event(), "music.menu");
        assert_eq!(MusicContext::Creative.event(), "music.game.creative");
        assert_eq!(MusicContext::EndBoss.event(), "music.game.end.dragon");
        assert_eq!(MusicContext::Credits.event(), "music.game.end.credits");
    }

    #[test]
    fn boss_and_credits_music_start_at_once_or_after_four_seconds() {
        let mut scheduler = Scheduler::new(0.0);
        scheduler.set_context(Some(MusicContext::EndBoss), 100.0, 0.7);
        assert!(scheduler.due(100.0));
        let mut credits = Scheduler::new(0.0);
        credits.set_context(Some(MusicContext::Credits), 100.0, 0.3);
        assert!(credits.due(105.0));
        credits.track_started(200.0, 0.9);
        assert!(!credits.due(203.9));
        assert!(credits.due(204.0));
    }
}
