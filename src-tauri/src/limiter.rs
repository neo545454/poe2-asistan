//! Trade sitesinin `X-Rate-Limit-*` başlıklarına uyan istek sınırlayıcı.
//! Limit doluysa istek hiç gönderilmez, kalan süre arayüze bildirilir.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub max: usize,
    pub window: Duration,
}

impl Rule {
    /// Uzun pencerelerin cezası yarım saati bulur; sınıra dayanmamak için bir istek boş bırakılır.
    fn room(&self) -> usize {
        if self.window >= LONG && self.max > 10 { self.max - 1 } else { self.max }
    }
}

const LONG: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hit {
    at: Instant,
    /// Zamanı tahminidir (tarayıcıdan ya da program kapanmadan önce); sunucu daha az sayıyorsa silinir.
    guess: bool,
}

/// Programın bir sonraki açılışına kalan sayım: kaç saniye sonra değil, saat olarak (Unix saniyesi).
#[derive(Default, Serialize, Deserialize)]
pub struct Saved {
    hits: Vec<u64>,
    blocked_until: u64,
}

pub struct Limiter {
    rules: Vec<Rule>,
    hits: Vec<Hit>,
    blocked_until: Option<Instant>,
}

/// "5:10:60,15:60:300" -> (adet, pencere, ceza)
fn parse_triples(text: &str) -> Vec<(u64, u64, u64)> {
    text.split(',')
        .filter_map(|part| {
            let mut n = part.trim().split(':').map(|v| v.parse::<u64>().ok());
            Some((n.next()??, n.next()??, n.next()??))
        })
        .collect()
}

impl Limiter {
    /// Sunucudan ilk cevap gelene kadar geçerli olan ihtiyatlı başlangıç kuralları.
    pub fn new(rules: &[(usize, u64)]) -> Self {
        Self {
            rules: rules
                .iter()
                .map(|&(max, secs)| Rule { max, window: Duration::from_secs(secs) })
                .collect(),
            hits: Vec::new(),
            blocked_until: None,
        }
    }

    pub fn wait_time(&self, now: Instant) -> Duration {
        let mut wait = self
            .blocked_until
            .map_or(Duration::ZERO, |until| until.saturating_duration_since(now));
        for rule in &self.rules {
            let mut active: Vec<Duration> = self
                .hits
                .iter()
                .map(|hit| (hit.at + rule.window).saturating_duration_since(now))
                .filter(|left| !left.is_zero())
                .collect();
            let max = rule.room();
            if max > 0 && active.len() >= max {
                active.sort();
                wait = wait.max(active[active.len() - max]);
            }
        }
        wait
    }

    /// Her pencerede hakkın en az beşte biri kullanıcıya kalacaksa true. Kullanıcının başlatmadığı aramalar
    /// (`background`) uzun pencerelerde beşte ikisini bırakır.
    pub fn has_spare(&self, now: Instant, background: bool) -> bool {
        let used = |rule: &Rule| self.hits.iter().filter(|hit| hit.at + rule.window > now).count();
        let share = |rule: &Rule| if background && rule.window >= LONG { 3 } else { 4 };
        self.wait_time(now).is_zero() && self.rules.iter().all(|rule| (used(rule) + 1) * 5 <= rule.max * share(rule))
    }

    /// `clock`: şu anın Unix saniyesi
    pub fn save(&self, now: Instant, clock: u64) -> Saved {
        Saved {
            hits: self.hits.iter().map(|hit| clock.saturating_sub(now.saturating_duration_since(hit.at).as_secs())).collect(),
            blocked_until: self.blocked_until.filter(|until| *until > now).map_or(0, |until| clock + until.duration_since(now).as_secs_f64().ceil() as u64),
        }
    }

    /// Program kapanıp açılınca sayım sıfırlanmasın; yoksa ilk aramalar sınırı aşıp ceza alabilir.
    pub fn restore(&mut self, saved: &Saved, now: Instant, clock: u64) {
        let longest = self.longest();
        for at in &saved.hits {
            // Saat geri alınmışsa istek şimdi yapılmış sayılır.
            let age = Duration::from_secs(clock.saturating_sub(*at));
            if let Some(at) = now.checked_sub(age).filter(|_| age < longest) {
                self.hits.push(Hit { at, guess: true });
            }
        }
        let left = saved.blocked_until.saturating_sub(clock).min(3600);
        if left > 0 {
            self.block(Duration::from_secs(left), now);
        }
    }

    fn longest(&self) -> Duration {
        self.rules.iter().map(|r| r.window).max().unwrap_or_default()
    }

    /// Yer varsa isteği sayar; yoksa beklenmesi gereken süreyi döndürür.
    pub fn try_acquire(&mut self, now: Instant) -> Result<(), Duration> {
        let wait = self.wait_time(now);
        if !wait.is_zero() {
            return Err(wait);
        }
        let longest = self.longest();
        self.hits.retain(|hit| hit.at + longest > now);
        self.hits.push(Hit { at: now, guess: false });
        Ok(())
    }

    /// Cevap başlıklarındaki limitleri ve sunucunun saydığı istekleri uygular.
    pub fn update(&mut self, limits: &str, state: &str, now: Instant) {
        let limits = parse_triples(limits);
        if limits.is_empty() {
            return;
        }
        let state = parse_triples(state);
        // Sunucuyla aramızdaki gecikme için pencereye bir saniye eklenir.
        self.rules = limits
            .iter()
            .map(|&(max, window, _)| Rule {
                max: max as usize,
                window: Duration::from_secs(window + 1),
            })
            .collect();

        // Tarayıcıdan yapılan aramalar da aynı limite sayılır. Kısa pencereden
        // başlanır ki aynı istek uzun pencerede ikinci kez eklenmesin.
        let mut order: Vec<usize> = (0..self.rules.len().min(state.len())).collect();
        order.sort_by_key(|&i| self.rules[i].window);
        let mut shorter = Duration::ZERO;
        for i in order {
            let rule = self.rules[i];
            let mut seen = self.hits.iter().filter(|hit| hit.at + rule.window > now).count();
            // Sunucu daha az sayıyorsa zamanı tahmin edilenler çoktan düşmüştür; boşuna bekletmesinler.
            while seen > state[i].0 as usize {
                let oldest = self.hits.iter().enumerate().filter(|(_, hit)| hit.guess && hit.at + rule.window > now).min_by_key(|(_, hit)| hit.at).map(|(at, _)| at);
                let Some(oldest) = oldest else { break };
                self.hits.remove(oldest);
                seen -= 1;
            }
            // Eksik istekler bu pencerede ama bir kısa pencerenin dışında yapılmıştır.
            let at = now.checked_sub(shorter).unwrap_or(now);
            for _ in seen..state[i].0 as usize {
                self.hits.push(Hit { at, guess: true });
            }
            if state[i].2 > 0 {
                self.block(Duration::from_secs(state[i].2), now);
            }
            shorter = rule.window;
        }
    }

    pub fn block(&mut self, time: Duration, now: Instant) {
        let until = now + time;
        self.blocked_until = Some(self.blocked_until.map_or(until, |old| old.max(until)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEC: Duration = Duration::from_secs(1);

    #[test]
    fn allows_up_to_max_then_reports_wait() {
        let mut l = Limiter::new(&[(2, 10)]);
        let t = Instant::now();
        assert!(l.try_acquire(t).is_ok());
        assert!(l.try_acquire(t + SEC).is_ok());
        assert_eq!(l.try_acquire(t + 2 * SEC), Err(8 * SEC));
        assert!(l.try_acquire(t + 10 * SEC).is_ok());
    }

    #[test]
    fn background_requests_leave_a_share_of_the_limit() {
        let mut l = Limiter::new(&[(5, 10), (30, 300)]);
        let t = Instant::now();
        for _ in 0..4 {
            assert!(l.has_spare(t, false));
            l.try_acquire(t).unwrap();
        }
        assert!(!l.has_spare(t, false));
        assert!(l.has_spare(t + 10 * SEC, false));
        for i in 1..4 {
            for _ in 0..5 {
                l.try_acquire(t + i * 10 * SEC).unwrap();
            }
        }
        // Uzun pencerede 19 istek var: arka plan durur, kullanıcının başlattığı sürer.
        assert!(!l.has_spare(t + 40 * SEC, true) && l.has_spare(t + 40 * SEC, false));
        l.block(60 * SEC, t);
        assert!(!l.has_spare(t + 50 * SEC, false));
    }

    #[test]
    fn long_windows_are_never_filled_completely() {
        let mut l = Limiter::new(&[(30, 300)]);
        let t = Instant::now();
        assert_eq!((0..40).filter(|_| l.try_acquire(t).is_ok()).count(), 29);
    }

    #[test]
    fn remembers_requests_and_penalties_after_a_restart() {
        let rules = [(5, 11), (30, 301)];
        let (t, clock) = (Instant::now() + 10000 * SEC, 1_000_000);
        let mut old = Limiter::new(&rules);
        for i in 0..3 {
            old.try_acquire(t + i * SEC).unwrap();
        }
        old.block(600 * SEC, t + 2 * SEC);
        let saved: Saved = serde_json::from_str(&serde_json::to_string(&old.save(t + 2 * SEC, clock)).unwrap()).unwrap();
        let mut new = Limiter::new(&rules);
        new.restore(&saved, t, clock + 100);
        assert_eq!(new.hits.len(), 3);
        assert_eq!(new.try_acquire(t), Err(500 * SEC));
        // Sunucu daha azını sayıyorsa eskiler silinir.
        new.update("5:10:60,30:300:1800", "1:10:0,1:300:0", t);
        assert_eq!(new.hits.len(), 1);
        // Çoktan geçmiş istekler ve ceza alınmaz.
        let mut late = Limiter::new(&rules);
        late.restore(&saved, t, clock + 5000);
        assert!(late.hits.is_empty() && late.try_acquire(t).is_ok());
    }

    #[test]
    fn applies_server_rules_and_foreign_requests() {
        let mut l = Limiter::new(&[(1, 5)]);
        let t = Instant::now() + 10000 * SEC;
        l.try_acquire(t).unwrap();
        // Sunucu 5 istek saymış: 4'ü tarayıcıdan.
        l.update("5:10:60,15:60:300", "5:10:0,5:60:0", t);
        assert_eq!(l.try_acquire(t), Err(11 * SEC));
        assert_eq!(l.hits.len(), 5);
        assert!(l.try_acquire(t + 11 * SEC).is_ok());
    }

    #[test]
    fn older_requests_do_not_fill_the_short_window() {
        let mut l = Limiter::new(&[(5, 10)]);
        let t = Instant::now() + 10000 * SEC;
        l.try_acquire(t).unwrap();
        l.update("5:10:60,15:60:300", "1:10:0,14:60:0", t);
        assert!(l.try_acquire(t).is_ok());
        assert_eq!(l.try_acquire(t), Err(50 * SEC));
    }

    #[test]
    fn respects_active_penalty() {
        let mut l = Limiter::new(&[(5, 10)]);
        let t = Instant::now();
        l.update("5:10:60", "6:10:60", t);
        assert_eq!(l.try_acquire(t), Err(60 * SEC));
    }

    #[test]
    fn ignores_malformed_headers() {
        let mut l = Limiter::new(&[(2, 10)]);
        l.update("bozuk", "", Instant::now());
        assert_eq!(l.rules.len(), 1);
    }
}
