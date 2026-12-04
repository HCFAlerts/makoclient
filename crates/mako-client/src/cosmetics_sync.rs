use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use mako_auth::{
    Auth, AuthError, Endpoints, GameSession, MAX_LOOKUP, PlayerCosmetics, Redeem, Secret,
};

use crate::cosmetics::{CapeChoice, Claim, Owned, item_label, unlocked_in, valid_item};

const FRESH_FOR: Duration = Duration::from_secs(5 * 60);
const RETRY_AFTER: Duration = Duration::from_secs(60);
const SCAN_EVERY: Duration = Duration::from_secs(2);
const TOKEN_REUSE: Duration = Duration::from_secs(50 * 60);
const MAX_BATCHES_PER_SCAN: usize = 2;
const MAX_KNOWN: usize = 4096;
const NO_SESSION: &str = "Sign in with your Minecraft account to claim a code.";
const NO_SERVER: &str = "The Mako server did not answer. Try again later.";
const OWNED_EVERY: Duration = Duration::from_secs(5 * 60);

static BADGE_GENERATIONS: AtomicU64 = AtomicU64::new(0);

fn next_badge_generation() -> u64 {
    BADGE_GENERATIONS.fetch_add(1, Ordering::Relaxed) + 1
}

enum Job {
    Equip(CapeChoice),
    Lookup(Vec<u128>),
    Refresh,
    Redeem(String),
}

enum Answer {
    Capes(Found),
    Owned(Owned),
    Claim(Claim),
}

impl From<Found> for Answer {
    fn from(found: Found) -> Self {
        Self::Capes(found)
    }
}

struct Found {
    asked: Vec<u128>,
    players: Option<Vec<(u128, Option<CapeChoice>)>>,
}

struct Entry {
    mako: bool,
    cape: Option<CapeChoice>,
    until: Instant,
}

pub struct CosmeticsSync {
    jobs: Option<Sender<Job>>,
    found: Option<Receiver<Answer>>,
    known: HashMap<u128, Entry>,
    pending: HashSet<u128>,
    sent: Option<CapeChoice>,
    sent_hat: Option<Option<Arc<str>>>,
    next_scan: Option<Instant>,
    next_refresh: Option<Instant>,
    owned: Option<Owned>,
    badge_generation: u64,
}

impl CosmeticsSync {
    pub fn disabled() -> Self {
        Self {
            jobs: None,
            found: None,
            known: HashMap::new(),
            pending: HashSet::new(),
            sent: None,
            sent_hat: None,
            next_scan: None,
            next_refresh: None,
            owned: None,
            badge_generation: next_badge_generation(),
        }
    }

    pub fn badge_generation(&self) -> u64 {
        self.badge_generation
    }

    fn bump_badges(&mut self) {
        self.badge_generation = next_badge_generation();
    }

    pub fn mako_players(&self, own_uuid: Option<u128>) -> impl Iterator<Item = u128> + '_ {
        self.known
            .iter()
            .filter(|(_, entry)| entry.mako)
            .map(|(&uuid, _)| uuid)
            .chain(own_uuid)
    }

    pub fn start(endpoints: Endpoints, session: Option<GameSession>) -> Self {
        let Some(session) = session else {
            return Self::disabled();
        };
        let (jobs, inbox) = mpsc::channel();
        let (outbox, found) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("mako-cosmetics".into())
            .spawn(move || worker(endpoints, session, inbox, outbox));
        match spawned {
            Ok(_) => Self {
                jobs: Some(jobs),
                found: Some(found),
                ..Self::disabled()
            },
            Err(error) => {
                log::warn!("cannot start the cosmetics thread: {error}");
                Self::disabled()
            }
        }
    }

    pub fn cape(&self, uuid: u128) -> Option<CapeChoice> {
        self.known.get(&uuid).and_then(|entry| entry.cape)
    }

    pub fn tick(
        &mut self,
        now: Instant,
        choice: CapeChoice,
        own_uuid: Option<u128>,
        players: impl Iterator<Item = u128>,
    ) {
        let Some(jobs) = self.jobs.clone() else {
            if crate::cosmetics::take_claim().is_some() {
                crate::cosmetics::set_claim(Claim::Failed(NO_SESSION));
            }
            return;
        };
        self.receive(now);
        if let Some(code) = crate::cosmetics::take_claim()
            && jobs.send(Job::Redeem(code)).is_err()
        {
            crate::cosmetics::set_claim(Claim::Failed(NO_SERVER));
        }
        if self.next_refresh.is_none_or(|at| now >= at) && jobs.send(Job::Refresh).is_ok() {
            self.next_refresh = Some(now + OWNED_EVERY);
        }
        if let Some(owned) = &self.owned {
            let own = if unlocked_in(choice, Some(owned)) {
                choice
            } else {
                CapeChoice::NONE
            };
            let hat = crate::model_cosmetics::effective_hat();
            let changed = self.sent != Some(own) || self.sent_hat.as_ref() != Some(&hat);
            if changed && jobs.send(Job::Equip(own)).is_ok() {
                self.sent = Some(own);
                self.sent_hat = Some(hat);
            }
        }
        if self.next_scan.is_some_and(|at| now < at) {
            return;
        }
        self.next_scan = Some(now + SCAN_EVERY);
        let wanted = self.stale(now, own_uuid, players);
        for batch in wanted.chunks(MAX_LOOKUP) {
            if jobs.send(Job::Lookup(batch.to_vec())).is_err() {
                return;
            }
            self.pending.extend(batch);
        }
        self.trim(now);
    }

    fn stale(
        &self,
        now: Instant,
        own_uuid: Option<u128>,
        players: impl Iterator<Item = u128>,
    ) -> Vec<u128> {
        let mut wanted = Vec::new();
        let mut seen = HashSet::new();
        for uuid in players {
            if wanted.len() >= MAX_LOOKUP * MAX_BATCHES_PER_SCAN {
                break;
            }
            let fresh = self.known.get(&uuid).is_some_and(|entry| now < entry.until);
            if Some(uuid) != own_uuid
                && uuid != 0
                && !fresh
                && !self.pending.contains(&uuid)
                && seen.insert(uuid)
            {
                wanted.push(uuid);
            }
        }
        wanted
    }

    fn receive(&mut self, now: Instant) {
        let Some(found) = self.found.take() else {
            return;
        };
        loop {
            match found.try_recv() {
                Ok(Answer::Capes(found)) => self.apply(found, now),
                Ok(Answer::Owned(owned)) => {
                    crate::cosmetics::set_owned(owned.clone());
                    if self.owned.is_none() {
                        self.bump_badges();
                    }
                    self.owned = Some(owned);
                }
                Ok(Answer::Claim(claim)) => {
                    if matches!(claim, Claim::Done(_)) {
                        self.next_refresh = Some(now);
                    }
                    crate::cosmetics::set_claim(claim);
                }
                Err(TryRecvError::Empty) => {
                    self.found = Some(found);
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.jobs = None;
                    if crate::cosmetics::claim() == Claim::Sending {
                        crate::cosmetics::set_claim(Claim::Failed(NO_SERVER));
                    }
                    return;
                }
            }
        }
    }

    fn apply(&mut self, answer: Found, now: Instant) {
        for uuid in &answer.asked {
            self.pending.remove(uuid);
        }
        match answer.players {
            Some(players) => {
                let players: HashMap<u128, Option<CapeChoice>> = players.into_iter().collect();
                for uuid in answer.asked {
                    let found = players.get(&uuid).copied();
                    let mako = found.is_some();
                    let entry = Entry {
                        mako,
                        cape: found.flatten(),
                        until: now + FRESH_FOR,
                    };
                    let was = self.known.insert(uuid, entry).is_some_and(|old| old.mako);
                    if was != mako {
                        self.bump_badges();
                    }
                }
            }
            None => {
                for uuid in answer.asked {
                    let entry = self.known.entry(uuid).or_insert(Entry {
                        mako: false,
                        cape: None,
                        until: now,
                    });
                    entry.until = now + RETRY_AFTER;
                }
            }
        }
    }

    fn trim(&mut self, now: Instant) {
        if self.known.len() <= MAX_KNOWN {
            return;
        }
        self.bump_badges();
        self.known.retain(|_, entry| now < entry.until);
        if self.known.len() > MAX_KNOWN {
            self.known.clear();
        }
    }
}

fn worker(
    endpoints: Endpoints,
    session: GameSession,
    inbox: Receiver<Job>,
    outbox: Sender<Answer>,
) {
    let auth = match Auth::new(endpoints) {
        Ok(auth) => auth,
        Err(error) => {
            log::warn!("cosmetics are off: {error}");
            return;
        }
    };
    let mut token: Option<(Secret, Instant)> = None;
    while let Ok(job) = inbox.recv() {
        match job {
            Job::Equip(cape) => {
                let hat = crate::model_cosmetics::effective_hat();
                if let Err(error) = signed_in(&auth, &session, &mut token, |secret| {
                    auth.backend_equip(secret, cape.item().as_deref(), hat.as_deref())
                }) {
                    log::info!("cannot save the equipped cosmetics: {error}");
                }
            }
            Job::Refresh => {
                match signed_in(&auth, &session, &mut token, |secret| {
                    auth.backend_me(secret)
                }) {
                    Ok(me) => {
                        let items = me.entitlements.iter().chain(&me.cosmetics);
                        let owned = Owned::from_items(items.map(String::as_str));
                        if outbox.send(Answer::Owned(owned)).is_err() {
                            return;
                        }
                    }
                    Err(error) => log::info!("cannot read owned cosmetics: {error}"),
                }
            }
            Job::Redeem(code) => {
                let answer = signed_in(&auth, &session, &mut token, |secret| {
                    auth.backend_redeem(secret, &code)
                });
                if outbox.send(Answer::Claim(claim_text(answer))).is_err() {
                    return;
                }
            }
            Job::Lookup(asked) => {
                let players = lookup(&auth, &asked);
                if outbox.send(Found { asked, players }.into()).is_err() {
                    return;
                }
            }
        }
    }
}

fn claim_text(answer: Result<Redeem, AuthError>) -> Claim {
    match answer {
        Ok(Redeem::Granted(items)) => {
            let names: Vec<Arc<str>> = items.iter().filter_map(|item| item_label(item)).collect();
            if names.is_empty() {
                Claim::Done("Code claimed.".into())
            } else {
                Claim::Done(format!("Claimed: {}.", names.join(", ")))
            }
        }
        Ok(Redeem::Invalid) => Claim::Failed("This code is not valid."),
        Ok(Redeem::Used) => Claim::Failed("You already used this code."),
        Ok(Redeem::Owned) => Claim::Failed("You already own everything this code gives."),
        Err(AuthError::RateLimited) => Claim::Failed("Too many tries. Wait a minute."),
        Err(AuthError::InvalidSession) => Claim::Failed("Restart the game and try again."),
        Err(_) => Claim::Failed(NO_SERVER),
    }
}

fn signed_in<T>(
    auth: &Auth,
    session: &GameSession,
    token: &mut Option<(Secret, Instant)>,
    call: impl Fn(&Secret) -> Result<T, AuthError>,
) -> Result<T, AuthError> {
    for attempt in 0..2 {
        if token
            .as_ref()
            .is_none_or(|(_, at)| at.elapsed() >= TOKEN_REUSE)
        {
            *token = Some((auth.backend_login(session)?, Instant::now()));
        }
        let Some((secret, _)) = token.as_ref() else {
            break;
        };
        match call(secret) {
            Err(AuthError::InvalidSession) if attempt == 0 => *token = None,
            result => return result,
        }
    }
    Err(AuthError::InvalidSession)
}

fn lookup(auth: &Auth, asked: &[u128]) -> Option<Vec<(u128, Option<CapeChoice>)>> {
    let uuids: Vec<String> = asked.iter().map(|uuid| format!("{uuid:032x}")).collect();
    match auth.backend_lookup(&uuids) {
        Ok(players) => {
            crate::model_cosmetics::remember(asked, players.iter().filter_map(remote_hat));
            Some(players.iter().filter_map(remote_player).collect())
        }
        Err(error) => {
            log::debug!("cosmetics lookup failed: {error}");
            None
        }
    }
}

fn remote_player(player: &PlayerCosmetics) -> Option<(u128, Option<CapeChoice>)> {
    let uuid = u128::from_str_radix(&player.uuid, 16).ok()?;
    let cape = player.cape.as_deref().and_then(CapeChoice::intern);
    Some((uuid, cape))
}

fn remote_hat(player: &PlayerCosmetics) -> Option<(u128, Arc<str>)> {
    let uuid = u128::from_str_radix(&player.uuid, 16).ok()?;
    let hat = player.hat.as_deref().filter(|hat| valid_item(hat))?;
    Some((uuid, hat.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sync() -> (CosmeticsSync, Receiver<Job>, Sender<Answer>) {
        let (jobs, inbox) = mpsc::channel();
        let (outbox, found) = mpsc::channel();
        let sync = CosmeticsSync {
            jobs: Some(jobs),
            found: Some(found),
            owned: Some(Owned::from_items(["mako_beta"])),
            ..CosmeticsSync::disabled()
        };
        (sync, inbox, outbox)
    }

    fn lookups(inbox: &Receiver<Job>) -> Vec<Vec<u128>> {
        inbox
            .try_iter()
            .filter_map(|job| match job {
                Job::Lookup(uuids) => Some(uuids),
                Job::Equip(_) | Job::Refresh | Job::Redeem(_) => None,
            })
            .collect()
    }

    #[test]
    fn without_a_session_nothing_is_sent() {
        let mut sync = CosmeticsSync::start(Endpoints::default(), None);
        sync.tick(
            Instant::now(),
            CapeChoice::MAKO_BETA,
            None,
            [1, 2].into_iter(),
        );
        assert!(sync.jobs.is_none());
        assert_eq!(sync.cape(1), None);
    }

    #[test]
    fn equip_waits_for_the_owned_list_and_refresh_repeats() {
        let (mut sync, inbox, _outbox) = sync();
        sync.owned = None;
        let now = Instant::now();
        sync.tick(now, CapeChoice::MAKO_BETA, None, std::iter::empty());
        sync.tick(now, CapeChoice::MAKO_BETA, None, std::iter::empty());
        let jobs: Vec<Job> = inbox.try_iter().collect();
        assert_eq!(jobs.len(), 1);
        assert!(matches!(jobs.first(), Some(Job::Refresh)));
        sync.tick(
            now + OWNED_EVERY,
            CapeChoice::MAKO_BETA,
            None,
            std::iter::empty(),
        );
        assert!(matches!(inbox.try_iter().next(), Some(Job::Refresh)));
    }

    #[test]
    fn first_equip_uses_the_owned_list_that_just_arrived() {
        let (mut sync, inbox, outbox) = sync();
        sync.owned = None;
        let now = Instant::now();
        sync.tick(now, CapeChoice::MAKO_BETA, None, std::iter::empty());
        outbox
            .send(Answer::Owned(Owned::from_items([crate::cosmetics::BETA])))
            .unwrap();
        sync.tick(now, CapeChoice::MAKO_BETA, None, std::iter::empty());
        let equips: Vec<CapeChoice> = inbox
            .try_iter()
            .filter_map(|job| match job {
                Job::Equip(cape) => Some(cape),
                Job::Lookup(_) | Job::Refresh | Job::Redeem(_) => None,
            })
            .collect();
        assert_eq!(equips, [CapeChoice::NONE]);
    }

    #[test]
    fn equip_is_sent_once_per_change() {
        let (mut sync, inbox, _outbox) = sync();
        let now = Instant::now();
        sync.tick(now, CapeChoice::MAKO_BETA, None, std::iter::empty());
        sync.tick(now, CapeChoice::MAKO_BETA, None, std::iter::empty());
        sync.tick(now, CapeChoice::NONE, None, std::iter::empty());
        let equips: Vec<CapeChoice> = inbox
            .try_iter()
            .filter_map(|job| match job {
                Job::Equip(cape) => Some(cape),
                Job::Lookup(_) | Job::Refresh | Job::Redeem(_) => None,
            })
            .collect();
        assert_eq!(equips, [CapeChoice::MAKO_BETA, CapeChoice::NONE]);
    }

    #[test]
    fn lookups_skip_self_pending_and_fresh_players() {
        let (mut sync, inbox, outbox) = sync();
        let now = Instant::now();
        sync.tick(now, CapeChoice::NONE, Some(7), [7, 1, 2, 2, 0].into_iter());
        assert_eq!(lookups(&inbox), [vec![1, 2]]);

        sync.tick(
            now + SCAN_EVERY,
            CapeChoice::NONE,
            Some(7),
            [1, 2].into_iter(),
        );
        assert!(lookups(&inbox).is_empty());

        outbox
            .send(Answer::Capes(Found {
                asked: vec![1, 2],
                players: Some(vec![(1, Some(CapeChoice::MAKO_BETA))]),
            }))
            .unwrap();
        let later = now + SCAN_EVERY * 2;
        sync.tick(later, CapeChoice::NONE, Some(7), [1, 2, 3].into_iter());
        assert_eq!(sync.cape(1), Some(CapeChoice::MAKO_BETA));
        assert_eq!(sync.cape(2), None);
        assert_eq!(lookups(&inbox), [vec![3]]);

        sync.tick(
            later + FRESH_FOR,
            CapeChoice::NONE,
            Some(7),
            [1].into_iter(),
        );
        assert_eq!(lookups(&inbox), [vec![1]]);
        assert_eq!(sync.cape(1), Some(CapeChoice::MAKO_BETA));
    }

    #[test]
    fn scans_are_spaced_and_batched() {
        let (mut sync, inbox, _outbox) = sync();
        let now = Instant::now();
        let players = 1..=(MAX_LOOKUP as u128 * 3);
        sync.tick(now, CapeChoice::NONE, None, players.clone());
        let sent = lookups(&inbox);
        assert_eq!(sent.len(), MAX_BATCHES_PER_SCAN);
        assert!(sent.iter().all(|batch| batch.len() == MAX_LOOKUP));
        sync.tick(now, CapeChoice::NONE, None, players.clone());
        assert!(lookups(&inbox).is_empty());
        sync.tick(now + SCAN_EVERY, CapeChoice::NONE, None, players);
        assert_eq!(lookups(&inbox).concat().len(), MAX_LOOKUP);
    }

    #[test]
    fn a_failed_lookup_keeps_the_old_cape_and_retries_later() {
        let (mut sync, inbox, outbox) = sync();
        let now = Instant::now();
        sync.tick(now, CapeChoice::NONE, None, [1].into_iter());
        outbox
            .send(Answer::Capes(Found {
                asked: vec![1],
                players: Some(vec![(1, Some(CapeChoice::MAKO_BETA))]),
            }))
            .unwrap();
        let stale = now + FRESH_FOR + SCAN_EVERY;
        sync.tick(stale, CapeChoice::NONE, None, [1].into_iter());
        lookups(&inbox);
        outbox
            .send(Answer::Capes(Found {
                asked: vec![1],
                players: None,
            }))
            .unwrap();
        let after = stale + SCAN_EVERY;
        sync.tick(after, CapeChoice::NONE, None, [1].into_iter());
        assert_eq!(sync.cape(1), Some(CapeChoice::MAKO_BETA));
        assert!(lookups(&inbox).is_empty());
        sync.tick(after + RETRY_AFTER, CapeChoice::NONE, None, [1].into_iter());
        assert_eq!(lookups(&inbox), [vec![1]]);
    }

    #[test]
    fn claim_answers_are_clear() {
        assert_eq!(
            claim_text(Ok(Redeem::Granted(vec![
                "beta".into(),
                "mako_beta".into(),
                "future".into()
            ]))),
            Claim::Done("Claimed: Beta access, Mako Beta.".into())
        );
        assert_eq!(
            claim_text(Ok(Redeem::Granted(vec!["future".into()]))),
            Claim::Done("Code claimed.".into())
        );
        for answer in [
            Ok(Redeem::Invalid),
            Ok(Redeem::Used),
            Ok(Redeem::Owned),
            Err(AuthError::RateLimited),
            Err(AuthError::InvalidSession),
            Err(AuthError::Offline),
        ] {
            assert!(matches!(claim_text(answer), Claim::Failed(_)));
        }
    }

    #[test]
    fn remote_players_need_a_hex_uuid_and_capes_a_valid_item() {
        let player = |uuid: &str, cape: Option<&str>| PlayerCosmetics {
            uuid: uuid.into(),
            cape: cape.map(Into::into),
            hat: None,
        };
        let uuid = "069a79f444e94726a5befca90e38aaf5";
        let id = 0x069a79f444e94726a5befca90e38aaf5;
        assert_eq!(
            remote_player(&player(uuid, Some("mako_beta"))),
            Some((id, Some(CapeChoice::MAKO_BETA)))
        );
        let (_, later) = remote_player(&player(uuid, Some("future_cape"))).unwrap();
        let later = later.unwrap();
        assert_eq!(later.item().as_deref(), Some("future_cape"));
        assert!(!later.known());
        assert_eq!(
            remote_player(&player(uuid, Some("Bad Cape"))),
            Some((id, None))
        );
        assert_eq!(remote_player(&player(uuid, None)), Some((id, None)));
        assert_eq!(remote_player(&player("zz", Some("mako_beta"))), None);
    }

    #[test]
    fn remote_hats_need_a_hex_uuid_and_a_valid_item() {
        let player = |uuid: &str, hat: Option<&str>| PlayerCosmetics {
            uuid: uuid.into(),
            cape: None,
            hat: hat.map(Into::into),
        };
        let uuid = "069a79f444e94726a5befca90e38aaf5";
        let id = 0x069a79f444e94726a5befca90e38aaf5;
        let (found, hat) = remote_hat(&player(uuid, Some("mako_crown"))).unwrap();
        assert_eq!((found, &*hat), (id, "mako_crown"));
        assert_eq!(remote_hat(&player(uuid, Some("Bad Hat"))), None);
        assert_eq!(remote_hat(&player(uuid, None)), None);
        assert_eq!(remote_hat(&player("zz", Some("mako_crown"))), None);
    }

    #[test]
    fn every_answered_player_and_the_own_one_is_a_mako_player() {
        let (mut sync, _inbox, outbox) = sync();
        sync.owned = None;
        let now = Instant::now();
        let start = sync.badge_generation();
        assert_eq!(sync.mako_players(Some(7)).collect::<Vec<_>>(), [7]);
        assert_eq!(sync.mako_players(None).count(), 0);
        outbox
            .send(Answer::Capes(Found {
                asked: vec![1, 2, 3],
                players: Some(vec![(1, Some(CapeChoice::MAKO_BETA)), (2, None)]),
            }))
            .unwrap();
        outbox
            .send(Answer::Owned(Owned::from_items(["mako_beta"])))
            .unwrap();
        sync.tick(now, CapeChoice::NONE, Some(7), std::iter::empty());
        let mut players: Vec<u128> = sync.mako_players(Some(7)).collect();
        players.sort_unstable();
        assert_eq!(players, [1, 2, 7]);
        assert_eq!(sync.cape(2), None);
        let changed = sync.badge_generation();
        assert!(changed > start);

        outbox
            .send(Answer::Capes(Found {
                asked: vec![1, 2],
                players: Some(vec![(1, None), (2, None)]),
            }))
            .unwrap();
        sync.tick(now, CapeChoice::NONE, Some(7), std::iter::empty());
        assert_eq!(sync.badge_generation(), changed);

        outbox
            .send(Answer::Capes(Found {
                asked: vec![2],
                players: Some(Vec::new()),
            }))
            .unwrap();
        sync.tick(now, CapeChoice::NONE, Some(7), std::iter::empty());
        assert!(sync.badge_generation() > changed);
        let mut players: Vec<u128> = sync.mako_players(Some(7)).collect();
        players.sort_unstable();
        assert_eq!(players, [1, 7]);
    }
}
