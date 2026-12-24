//! Finds the skin behind a [`SkinRef`]: the cache first, then Mojang or `MineSkin`. It blocks,
//! so it runs on login and background threads only.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::config::Settings;
use crate::logic::choose::Plan;
use crate::logic::gate::{Gate, cap_pause};
use crate::logic::skin::{SkinRef, Texture};
use crate::storage::Store;
use crate::web::Http;
use crate::web::mineskin::{MineSkin, SignError};
use crate::web::mojang::{self, Endpoints, LookupError};
use crate::workers::Stop;

/// How long a background lookup may take.
const BACKGROUND_WAIT: Duration = Duration::from_secs(10);
/// How long a name without an account is remembered.
const MISSING_FOR: Duration = Duration::from_secs(600);
const MISSING_LIMIT: usize = 10_000;
const STOPPING: &str = "the server is shutting down";

#[derive(Debug, PartialEq, Eq)]
pub enum SkinError {
    /// No account of that name.
    NotFound,
    RateLimited(Duration),
    /// Too many unknown names were looked up by themselves; this one waits.
    Deferred(Duration),
    Unavailable(String),
    /// Image URLs need a `MineSkin` key.
    UrlOff,
    /// `MineSkin` refused the image.
    Rejected(String),
}

/// Who asks: how long it may take and whether an older answer will do.
#[derive(Clone, Copy, Debug)]
pub enum Want {
    /// A joining player, until the deadline.
    Login(Instant),
    Command,
    /// `/skin update`: ask again and report failures.
    Refresh,
    /// A later look for a player: not while logins stay away from Mojang.
    Retry,
}

/// Where the skin a player wears came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Chosen,
    Own,
    Default,
    /// The profile the player logged in with.
    Login,
    None,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Chosen => "chosen",
            Source::Own => "own",
            Source::Default => "default",
            Source::Login => "login",
            Source::None => "none",
        }
    }
}

/// The outcome of a [`Plan`].
#[derive(Debug)]
pub struct Dressed {
    /// `None`: nothing to put on.
    pub texture: Option<Texture>,
    pub skin: Option<SkinRef>,
    pub source: Source,
    /// The lookup failed for now; try again later.
    pub retry: Option<SkinError>,
}

impl Dressed {
    fn nothing(source: Source) -> Dressed {
        Dressed {
            texture: None,
            skin: None,
            source,
            retry: None,
        }
    }
}

pub struct Skins {
    pub store: Store,
    pub mineskin: MineSkin,
    mojang: Endpoints,
    http: Http,
    expire_seconds: u64,
    gate: Mutex<Gate>,
    missing: Mutex<HashMap<String, Instant>>,
    stop: Arc<Stop>,
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Skins {
    pub fn new(settings: &Settings, store: Store, stop: Arc<Stop>) -> Skins {
        let mineskin = &settings.mineskin;
        Skins {
            store,
            mineskin: MineSkin::new(&mineskin.url, &mineskin.api_key, mineskin.secret_skins),
            mojang: Endpoints {
                name_url: settings.mojang.name_url.clone(),
                profile_url: settings.mojang.profile_url.clone(),
            },
            http: Http::new(),
            expire_seconds: settings.skins.expire_minutes.saturating_mul(60),
            gate: Mutex::new(Gate::default()),
            missing: Mutex::new(HashMap::new()),
            stop,
        }
    }

    /// The cached skin, however old.
    pub fn cached(&self, skin: &SkinRef) -> Option<Texture> {
        self.store.read(|d| d.skin(skin).map(|c| c.texture.clone()))
    }

    /// Whether the cache answers for this skin, so that nobody has to be asked.
    pub fn ready(&self, skin: &SkinRef) -> bool {
        self.store.read(|d| {
            d.skin(skin).is_some_and(|cached| {
                skin.account().is_none()
                    || unix_now().saturating_sub(cached.fetched) < self.expire_seconds
            })
        })
    }

    /// Whether `MineSkin` has to make this skin first.
    pub fn needs_generation(&self, skin: &SkinRef) -> bool {
        skin.account().is_none() && self.mineskin.enabled() && self.cached(skin).is_none()
    }

    /// How long until logins ask Mojang again.
    pub fn closed_for(&self) -> Duration {
        lock(&self.gate).closed_for(Instant::now())
    }

    /// What the cache alone can dress a plan with, without asking anyone.
    pub fn at_hand(&self, plan: &Plan) -> Dressed {
        let (skin, source) = match plan {
            Plan::Use(skin) => (skin.clone(), Source::Chosen),
            Plan::Own { name, .. } => (SkinRef::name(name), Source::Own),
            Plan::Keep | Plan::Nothing => return Dressed::nothing(Source::None),
        };
        match self.cached(&skin) {
            Some(texture) => Dressed {
                texture: Some(texture),
                skin: Some(skin),
                source,
                retry: None,
            },
            None => Dressed::nothing(Source::None),
        }
    }

    pub fn resolve(&self, skin: &SkinRef, want: Want) -> Result<Texture, SkinError> {
        match skin {
            SkinRef::Url { url, variant } => {
                // An image's skin never changes.
                if let Some(texture) = self.cached(skin) {
                    return Ok(texture);
                }
                if !self.mineskin.enabled() {
                    return Err(SkinError::UrlOff);
                }
                if matches!(want, Want::Login(_)) {
                    return Err(SkinError::Unavailable("image not generated yet".to_owned()));
                }
                let texture = self
                    .mineskin
                    .generate(&self.http, url, *variant, &self.stop)
                    .map_err(|e| match e {
                        SignError::Limited(pause) => SkinError::RateLimited(pause),
                        SignError::Rejected(code) => SkinError::Rejected(code),
                        SignError::Unavailable(why) => SkinError::Unavailable(why),
                    })?;
                self.keep(skin, &texture);
                Ok(texture)
            }
            SkinRef::Name { name } => self.account(skin, name, want),
        }
    }

    fn keep(&self, skin: &SkinRef, texture: &Texture) {
        self.store
            .update(|d| d.store(skin, texture.clone(), unix_now()));
    }

    fn account(&self, skin: &SkinRef, name: &str, want: Want) -> Result<Texture, SkinError> {
        let refresh = matches!(want, Want::Refresh);
        let cached = self.store.read(|d| d.skin(skin).cloned());
        if let Some(cached) = &cached
            && !refresh
            && unix_now().saturating_sub(cached.fetched) < self.expire_seconds
        {
            return Ok(cached.texture.clone());
        }
        // An outdated skin is better than none, except when the player asks for a new one.
        let stale = cached.filter(|_| !refresh).map(|c| c.texture);
        let or_stale = |error| stale.clone().ok_or(error);
        let key = skin.key();
        if !refresh
            && lock(&self.missing)
                .get(&key)
                .is_some_and(|t| t.elapsed() < MISSING_FOR)
        {
            return or_stale(SkinError::NotFound);
        }
        let now = Instant::now();
        let (limit, open) = {
            let gate = lock(&self.gate);
            (gate.limit_left(now), gate.open_for_login(now))
        };
        if let Some(pause) = limit {
            return or_stale(SkinError::RateLimited(pause));
        }
        if self.stop.is_set() {
            return or_stale(SkinError::Unavailable(STOPPING.to_owned()));
        }
        // Lookups nobody asked for, of names never found before: anyone can cause these.
        if matches!(want, Want::Login(_) | Want::Retry)
            && open
            && stale.is_none()
            && let Err(wait) = lock(&self.gate).unknown_name(now)
        {
            return Err(SkinError::Deferred(wait));
        }
        let deadline = match want {
            Want::Login(_) | Want::Retry if !open => {
                return or_stale(SkinError::Unavailable("Mojang did not answer".to_owned()));
            }
            Want::Login(deadline) => deadline,
            Want::Command | Want::Refresh | Want::Retry => now + BACKGROUND_WAIT,
        };
        match mojang::skin(&self.http, &self.mojang, name, deadline, &self.stop) {
            Ok(Some(texture)) => {
                lock(&self.gate).succeeded();
                lock(&self.missing).remove(&key);
                self.keep(skin, &texture);
                Ok(texture)
            }
            Ok(None) => {
                lock(&self.gate).succeeded();
                let mut missing = lock(&self.missing);
                if missing.len() >= MISSING_LIMIT {
                    missing.clear();
                }
                missing.insert(key, Instant::now());
                or_stale(SkinError::NotFound)
            }
            Err(LookupError::RateLimited(pause)) => {
                let pause = cap_pause(pause);
                lock(&self.gate).rate_limited(Instant::now(), pause);
                or_stale(SkinError::RateLimited(pause))
            }
            Err(LookupError::Unavailable(why)) => {
                lock(&self.gate).failed(Instant::now());
                or_stale(SkinError::Unavailable(why))
            }
        }
    }

    /// Looks up what a plan asks for.
    pub fn dress(&self, plan: Plan, want: Want) -> Dressed {
        match plan {
            Plan::Keep => Dressed::nothing(Source::Login),
            Plan::Nothing => Dressed::nothing(Source::None),
            Plan::Use(skin) => self.one(skin, Source::Chosen, want),
            Plan::Own { name, fallback } => {
                let own = self.one(SkinRef::Name { name }, Source::Own, want);
                match fallback {
                    Some(fallback) if own.retry.is_none() && own.texture.is_none() => {
                        self.one(fallback, Source::Default, want)
                    }
                    _ => own,
                }
            }
        }
    }

    fn one(&self, skin: SkinRef, source: Source, want: Want) -> Dressed {
        match self.resolve(&skin, want) {
            Ok(texture) => Dressed {
                texture: Some(texture),
                skin: Some(skin),
                source,
                retry: None,
            },
            Err(error) => {
                let retry = matches!(
                    error,
                    SkinError::RateLimited(_) | SkinError::Deferred(_) | SkinError::Unavailable(_)
                );
                Dressed {
                    texture: None,
                    skin: None,
                    source: Source::None,
                    retry: retry.then_some(error),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::web::stub;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    /// A service with accounts `bob` (and every other name missing) that counts requests;
    /// `busy` answers 500.
    fn skins(expire_minutes: u64) -> (Skins, Arc<AtomicUsize>) {
        let requests = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&requests);
        let base = stub::serve(move |request| {
            counter.fetch_add(1, Ordering::SeqCst);
            let path = request.split(' ').nth(1).unwrap_or_default();
            Some(match path {
                "/n/bob" => ("200 OK", format!(r#"{{"id":"{ID}"}}"#)),
                "/n/busy" => ("500 Error", String::new()),
                p if p.starts_with("/p/") => (
                    "200 OK",
                    r#"{"properties":[{"name":"textures","value":"v"}]}"#.to_owned(),
                ),
                _ => ("404 Not Found", String::new()),
            })
        });
        let mut settings = Settings::default();
        settings.mojang.name_url = format!("{base}/n/{{name}}");
        settings.mojang.profile_url = format!("{base}/p/{{uuid}}");
        settings.skins.expire_minutes = expire_minutes;
        let (store, _) = Store::open(Path::new("/nonexistent"), 0);
        (Skins::new(&settings, store, Arc::default()), requests)
    }

    fn login() -> Want {
        Want::Login(Instant::now() + Duration::from_secs(5))
    }

    #[test]
    fn fresh_and_missing_names_are_not_asked_again() {
        let (skins, requests) = skins(15);
        let bob = SkinRef::name("bob");
        assert!(skins.resolve(&bob, login()).is_ok());
        assert!(skins.resolve(&SkinRef::name("BOB"), Want::Command).is_ok());
        assert_eq!(requests.load(Ordering::SeqCst), 2);
        let nobody = SkinRef::name("nobody");
        assert_eq!(skins.resolve(&nobody, login()), Err(SkinError::NotFound));
        assert_eq!(
            skins.resolve(&nobody, Want::Command),
            Err(SkinError::NotFound)
        );
        assert_eq!(requests.load(Ordering::SeqCst), 3);
        assert!(skins.resolve(&bob, Want::Refresh).is_ok());
        assert_eq!(requests.load(Ordering::SeqCst), 5);
    }

    #[test]
    fn an_outage_stops_logins_from_waiting() {
        let (skins, requests) = skins(0);
        assert!(skins.resolve(&SkinRef::name("bob"), Want::Command).is_ok());
        let busy = SkinRef::name("busy");
        assert!(matches!(
            skins.resolve(&busy, login()),
            Err(SkinError::Unavailable(_))
        ));
        let before = requests.load(Ordering::SeqCst);
        // The expired skin still serves, without a request.
        assert!(skins.resolve(&SkinRef::name("bob"), login()).is_ok());
        assert!(skins.resolve(&SkinRef::name("new"), login()).is_err());
        assert_eq!(requests.load(Ordering::SeqCst), before);
    }

    #[test]
    fn made_up_names_cannot_make_logins_ask_without_end() {
        let (skins, requests) = skins(15);
        let mut deferred = 0;
        for i in 0..100 {
            let name = SkinRef::name(&format!("fake{i}"));
            if let Err(SkinError::Deferred(_)) = skins.resolve(&name, login()) {
                deferred += 1;
            }
        }
        assert_eq!(requests.load(Ordering::SeqCst) + deferred, 100);
        assert!(deferred >= 60);
        // A command still asks, and the login stays open for cached skins.
        assert!(skins.resolve(&SkinRef::name("bob"), Want::Command).is_ok());
        assert!(skins.resolve(&SkinRef::name("bob"), login()).is_ok());
        assert!(skins.closed_for().is_zero());
    }

    #[test]
    fn a_missing_own_account_falls_back_to_the_default() {
        let (skins, _) = skins(15);
        let plan = Plan::Own {
            name: "nobody".into(),
            fallback: Some(SkinRef::name("bob")),
        };
        let dressed = skins.dress(plan, login());
        assert_eq!(dressed.source, Source::Default);
        assert!(dressed.texture.is_some() && dressed.retry.is_none());
        let plan = Plan::Own {
            name: "busy".into(),
            fallback: None,
        };
        let dressed = skins.dress(plan, login());
        assert!(dressed.texture.is_none() && dressed.retry.is_some());
    }

    #[test]
    fn clearing_shows_only_what_is_cached_and_retries_wait_out_an_outage() {
        let (skins, requests) = skins(0);
        let plan = Plan::Own {
            name: "bob".into(),
            fallback: None,
        };
        assert!(skins.at_hand(&plan).texture.is_none());
        assert_eq!(requests.load(Ordering::SeqCst), 0);
        assert!(skins.resolve(&SkinRef::name("bob"), Want::Command).is_ok());
        assert!(skins.at_hand(&plan).texture.is_some());
        // Kept but outdated (`expire-minutes` is 0 here), so it is asked for again.
        assert!(!skins.ready(&SkinRef::name("bob")));
        assert!(
            skins
                .resolve(&SkinRef::name("busy"), Want::Command)
                .is_err()
        );
        assert!(!skins.closed_for().is_zero());
        let before = requests.load(Ordering::SeqCst);
        assert!(skins.resolve(&SkinRef::name("new"), Want::Retry).is_err());
        assert_eq!(requests.load(Ordering::SeqCst), before);
    }

    #[test]
    fn images_need_a_key() {
        let (skins, _) = skins(15);
        let url = SkinRef::Url {
            url: "https://a/b.png".into(),
            variant: None,
        };
        assert_eq!(skins.resolve(&url, Want::Command), Err(SkinError::UrlOff));
    }
}
