use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use mako_auth::{Auth, AuthError, Endpoints, GameSession, MAX_LOOKUP, PlayerCosmetics, Secret};

use crate::cosmetics::CapeChoice;

const FRESH_FOR: Duration = Duration::from_secs(5 * 60);
const RETRY_AFTER: Duration = Duration::from_secs(60);
const SCAN_EVERY: Duration = Duration::from_secs(2);
const TOKEN_REUSE: Duration = Duration::from_secs(50 * 60);
const MAX_BATCHES_PER_SCAN: usize = 2;
const MAX_KNOWN: usize = 4096;

enum Job {
    Equip(CapeChoice),
    Lookup(Vec<u128>),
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
    found: Option<Receiver<Found>>,
    known: HashMap<u128, Entry>,
    pending: HashSet<u128>,
    sent: Option<CapeChoice>,
    next_scan: Option<Instant>,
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
        own: CapeChoice,
        own_uuid: Option<u128>,
        players: impl Iterator<Item = u128>,
    ) {
        let Some(jobs) = self.jobs.clone() else {
            return;
        };
        self.receive(now);
        if self.sent != Some(own) && jobs.send(Job::Equip(own)).is_ok() {
            self.sent = Some(own);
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
                Ok(answer) => self.apply(answer, now),
                Err(TryRecvError::Empty) => {
                    self.found = Some(found);
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.jobs = None;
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

fn worker(endpoints: Endpoints, session: GameSession, inbox: Receiver<Job>, outbox: Sender<Found>) {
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
            Job::Equip(cape) => equip(&auth, &session, &mut token, cape),
            Job::Lookup(asked) => {
                let capes = lookup(&auth, &asked);
                if outbox.send(Found { asked, capes }).is_err() {
                    return;
                }
            }
        }
    }
}

fn equip(
    auth: &Auth,
    session: &GameSession,
    token: &mut Option<(Secret, Instant)>,
    cape: CapeChoice,
) {
    for attempt in 0..2 {
        if token
            .as_ref()
            .is_none_or(|(_, at)| at.elapsed() >= TOKEN_REUSE)
        {
            match auth.backend_login(session) {
                Ok(fresh) => *token = Some((fresh, Instant::now())),
                Err(error) => {
                    log::info!("cosmetics sign-in failed: {error}");
                    return;
                }
            }
        }
        let Some((secret, _)) = token.as_ref() else {
            return;
        };
        match auth.backend_equip(secret, cape.item()) {
            Ok(_) => return,
            Err(AuthError::InvalidSession) if attempt == 0 => *token = None,
            Err(error) => {
                log::info!("cannot save the equipped cape: {error}");
                return;
            }
        }
    }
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

    fn sync() -> (CosmeticsSync, Receiver<Job>, Sender<Found>) {
        let (jobs, inbox) = mpsc::channel();
        let (outbox, found) = mpsc::channel();
        let sync = CosmeticsSync {
            jobs: Some(jobs),
            found: Some(found),
            ..CosmeticsSync::disabled()
        };
        (sync, inbox, outbox)
    }

    fn lookups(inbox: &Receiver<Job>) -> Vec<Vec<u128>> {
        inbox
            .try_iter()
            .filter_map(|job| match job {
                Job::Lookup(uuids) => Some(uuids),
                Job::Equip(_) => None,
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
                Job::Lookup(_) => None,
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
            .send(Found {
                asked: vec![1, 2],
                capes: Some(vec![(1, CapeChoice::MakoBeta)]),
            })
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
            .send(Found {
                asked: vec![1],
                capes: Some(vec![(1, CapeChoice::MakoBeta)]),
            })
            .unwrap();
        let stale = now + FRESH_FOR + SCAN_EVERY;
        sync.tick(stale, CapeChoice::None, None, [1].into_iter());
        lookups(&inbox);
        outbox
            .send(Found {
                asked: vec![1],
                capes: None,
            })
            .unwrap();
        let after = stale + SCAN_EVERY;
        sync.tick(after, CapeChoice::None, None, [1].into_iter());
        assert_eq!(sync.cape(1), Some(CapeChoice::MakoBeta));
        assert!(lookups(&inbox).is_empty());
        sync.tick(after + RETRY_AFTER, CapeChoice::None, None, [1].into_iter());
        assert_eq!(lookups(&inbox), [vec![1]]);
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
