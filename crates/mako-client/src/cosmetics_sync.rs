use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use mako_auth::{
    Auth, AuthError, Endpoints, GameSession, MAX_LOOKUP, PlayerCosmetics, Redeem, Secret,
};

use crate::cosmetics::{CapeChoice, Claim, Owned, item_label, unlocked_in};

const FRESH_FOR: Duration = Duration::from_secs(5 * 60);
const RETRY_AFTER: Duration = Duration::from_secs(60);
const SCAN_EVERY: Duration = Duration::from_secs(2);
const TOKEN_REUSE: Duration = Duration::from_secs(50 * 60);
const MAX_BATCHES_PER_SCAN: usize = 2;
const MAX_KNOWN: usize = 4096;
const NO_SESSION: &str = "Sign in with your Minecraft account to claim a code.";
const NO_SERVER: &str = "The Mako server did not answer. Try again later.";
const OWNED_EVERY: Duration = Duration::from_secs(5 * 60);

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
    capes: Option<Vec<(u128, CapeChoice)>>,
}

struct Entry {
    cape: Option<CapeChoice>,
    until: Instant,
}

pub struct CosmeticsSync {
    jobs: Option<Sender<Job>>,
    found: Option<Receiver<Answer>>,
    known: HashMap<u128, Entry>,
    pending: HashSet<u128>,
    sent: Option<CapeChoice>,
    next_scan: Option<Instant>,
    next_refresh: Option<Instant>,
    owned: Option<Owned>,
}

impl CosmeticsSync {
    pub fn disabled() -> Self {
        Self {
            jobs: None,
            found: None,
            known: HashMap::new(),
            pending: HashSet::new(),
            sent: None,
            next_scan: None,
            next_refresh: None,
            owned: None,
        }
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
        if let Some(owned) = self.owned {
            let own = if unlocked_in(choice, Some(owned)) {
                choice
            } else {
                CapeChoice::None
            };
            if self.sent != Some(own) && jobs.send(Job::Equip(own)).is_ok() {
                self.sent = Some(own);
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
                    crate::cosmetics::set_owned(owned);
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
        match answer.capes {
            Some(capes) => {
                let capes: HashMap<u128, CapeChoice> = capes.into_iter().collect();
                for uuid in answer.asked {
                    let cape = capes.get(&uuid).copied();
                    self.known.insert(
                        uuid,
                        Entry {
                            cape,
                            until: now + FRESH_FOR,
                        },
                    );
                }
            }
            None => {
                for uuid in answer.asked {
                    let entry = self.known.entry(uuid).or_insert(Entry {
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
                if let Err(error) = signed_in(&auth, &session, &mut token, |secret| {
                    auth.backend_equip(secret, cape.item())
                }) {
                    log::info!("cannot save the equipped cape: {error}");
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
                let capes = lookup(&auth, &asked);
                if outbox.send(Found { asked, capes }.into()).is_err() {
                    return;
                }
            }
        }
    }
}

fn claim_text(answer: Result<Redeem, AuthError>) -> Claim {
    match answer {
        Ok(Redeem::Granted(items)) => {
            let names: Vec<&str> = items.iter().filter_map(|item| item_label(item)).collect();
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

fn lookup(auth: &Auth, asked: &[u128]) -> Option<Vec<(u128, CapeChoice)>> {
    let uuids: Vec<String> = asked.iter().map(|uuid| format!("{uuid:032x}")).collect();
    match auth.backend_lookup(&uuids) {
        Ok(players) => Some(players.iter().filter_map(remote_cape).collect()),
        Err(error) => {
            log::debug!("cosmetics lookup failed: {error}");
            None
        }
    }
}

fn remote_cape(player: &PlayerCosmetics) -> Option<(u128, CapeChoice)> {
    let uuid = u128::from_str_radix(&player.uuid, 16).ok()?;
    let cape = CapeChoice::from_item(player.cape.as_deref()?)?;
    Some((uuid, cape))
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
            CapeChoice::MakoBeta,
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
        sync.tick(now, CapeChoice::MakoBeta, None, std::iter::empty());
        sync.tick(now, CapeChoice::MakoBeta, None, std::iter::empty());
        let jobs: Vec<Job> = inbox.try_iter().collect();
        assert_eq!(jobs.len(), 1);
        assert!(matches!(jobs.first(), Some(Job::Refresh)));
        sync.tick(
            now + OWNED_EVERY,
            CapeChoice::MakoBeta,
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
        sync.tick(now, CapeChoice::MakoBeta, None, std::iter::empty());
        outbox
            .send(Answer::Owned(Owned::from_items([crate::cosmetics::BETA])))
            .unwrap();
        sync.tick(now, CapeChoice::MakoBeta, None, std::iter::empty());
        let equips: Vec<CapeChoice> = inbox
            .try_iter()
            .filter_map(|job| match job {
                Job::Equip(cape) => Some(cape),
                Job::Lookup(_) | Job::Refresh | Job::Redeem(_) => None,
            })
            .collect();
        assert_eq!(equips, [CapeChoice::None]);
    }

    #[test]
    fn equip_is_sent_once_per_change() {
        let (mut sync, inbox, _outbox) = sync();
        let now = Instant::now();
        sync.tick(now, CapeChoice::MakoBeta, None, std::iter::empty());
        sync.tick(now, CapeChoice::MakoBeta, None, std::iter::empty());
        sync.tick(now, CapeChoice::None, None, std::iter::empty());
        let equips: Vec<CapeChoice> = inbox
            .try_iter()
            .filter_map(|job| match job {
                Job::Equip(cape) => Some(cape),
                Job::Lookup(_) | Job::Refresh | Job::Redeem(_) => None,
            })
            .collect();
        assert_eq!(equips, [CapeChoice::MakoBeta, CapeChoice::None]);
    }

    #[test]
    fn lookups_skip_self_pending_and_fresh_players() {
        let (mut sync, inbox, outbox) = sync();
        let now = Instant::now();
        sync.tick(now, CapeChoice::None, Some(7), [7, 1, 2, 2, 0].into_iter());
        assert_eq!(lookups(&inbox), [vec![1, 2]]);

        sync.tick(
            now + SCAN_EVERY,
            CapeChoice::None,
            Some(7),
            [1, 2].into_iter(),
        );
        assert!(lookups(&inbox).is_empty());

        outbox
            .send(Answer::Capes(Found {
                asked: vec![1, 2],
                capes: Some(vec![(1, CapeChoice::MakoBeta)]),
            }))
            .unwrap();
        let later = now + SCAN_EVERY * 2;
        sync.tick(later, CapeChoice::None, Some(7), [1, 2, 3].into_iter());
        assert_eq!(sync.cape(1), Some(CapeChoice::MakoBeta));
        assert_eq!(sync.cape(2), None);
        assert_eq!(lookups(&inbox), [vec![3]]);

        sync.tick(
            later + FRESH_FOR,
            CapeChoice::None,
            Some(7),
            [1].into_iter(),
        );
        assert_eq!(lookups(&inbox), [vec![1]]);
        assert_eq!(sync.cape(1), Some(CapeChoice::MakoBeta));
    }

    #[test]
    fn scans_are_spaced_and_batched() {
        let (mut sync, inbox, _outbox) = sync();
        let now = Instant::now();
        let players = 1..=(MAX_LOOKUP as u128 * 3);
        sync.tick(now, CapeChoice::None, None, players.clone());
        let sent = lookups(&inbox);
        assert_eq!(sent.len(), MAX_BATCHES_PER_SCAN);
        assert!(sent.iter().all(|batch| batch.len() == MAX_LOOKUP));
        sync.tick(now, CapeChoice::None, None, players.clone());
        assert!(lookups(&inbox).is_empty());
        sync.tick(now + SCAN_EVERY, CapeChoice::None, None, players);
        assert_eq!(lookups(&inbox).concat().len(), MAX_LOOKUP);
    }

    #[test]
    fn a_failed_lookup_keeps_the_old_cape_and_retries_later() {
        let (mut sync, inbox, outbox) = sync();
        let now = Instant::now();
        sync.tick(now, CapeChoice::None, None, [1].into_iter());
        outbox
            .send(Answer::Capes(Found {
                asked: vec![1],
                capes: Some(vec![(1, CapeChoice::MakoBeta)]),
            }))
            .unwrap();
        let stale = now + FRESH_FOR + SCAN_EVERY;
        sync.tick(stale, CapeChoice::None, None, [1].into_iter());
        lookups(&inbox);
        outbox
            .send(Answer::Capes(Found {
                asked: vec![1],
                capes: None,
            }))
            .unwrap();
        let after = stale + SCAN_EVERY;
        sync.tick(after, CapeChoice::None, None, [1].into_iter());
        assert_eq!(sync.cape(1), Some(CapeChoice::MakoBeta));
        assert!(lookups(&inbox).is_empty());
        sync.tick(after + RETRY_AFTER, CapeChoice::None, None, [1].into_iter());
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
    fn remote_capes_need_a_known_item_and_a_hex_uuid() {
        let player = |uuid: &str, cape: Option<&str>| PlayerCosmetics {
            uuid: uuid.into(),
            cape: cape.map(Into::into),
        };
        let uuid = "069a79f444e94726a5befca90e38aaf5";
        assert_eq!(
            remote_cape(&player(uuid, Some("mako_beta"))),
            Some((0x069a79f444e94726a5befca90e38aaf5, CapeChoice::MakoBeta))
        );
        assert_eq!(remote_cape(&player(uuid, Some("future_cape"))), None);
        assert_eq!(remote_cape(&player(uuid, None)), None);
        assert_eq!(remote_cape(&player("zz", Some("mako_beta"))), None);
    }
}
