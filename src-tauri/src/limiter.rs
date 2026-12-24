//! Trade sitesinin `X-Rate-Limit-*` başlıklarına uyan istek sınırlayıcı.
//! Limit doluysa istek hiç gönderilmez, kalan süre arayüze bildirilir.

use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub max: usize,
    pub window: Duration,
}

pub struct Limiter {
    rules: Vec<Rule>,
    hits: Vec<Instant>,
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
                .map(|hit| (*hit + rule.window).saturating_duration_since(now))
                .filter(|left| !left.is_zero())
                .collect();
            if rule.max > 0 && active.len() >= rule.max {
                active.sort();
                wait = wait.max(active[active.len() - rule.max]);
            }
        }
        wait
    }

    /// Hiçbir pencerenin yarısı dolmadıysa true. Kendiliğinden yapılan istekler kalan yarıyı kullanıcıya bırakır.
    pub fn half_free(&self, now: Instant) -> bool {
        let used = |rule: &Rule| self.hits.iter().filter(|hit| **hit + rule.window > now).count();
        self.wait_time(now).is_zero() && self.rules.iter().all(|rule| (used(rule) + 1) * 2 <= rule.max)
    }

    /// Yer varsa isteği sayar; yoksa beklenmesi gereken süreyi döndürür.
    pub fn try_acquire(&mut self, now: Instant) -> Result<(), Duration> {
        let wait = self.wait_time(now);
        if !wait.is_zero() {
            return Err(wait);
        }
        let longest = self.rules.iter().map(|r| r.window).max().unwrap_or_default();
        self.hits.retain(|hit| *hit + longest > now);
        self.hits.push(now);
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
            let seen = self.hits.iter().filter(|hit| **hit + rule.window > now).count();
            // Eksik istekler bu pencerede ama bir kısa pencerenin dışında yapılmıştır.
            let at = now.checked_sub(shorter).unwrap_or(now);
            for _ in seen..state[i].0 as usize {
                self.hits.push(at);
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
    fn background_requests_leave_half_of_the_limit() {
        let mut l = Limiter::new(&[(5, 10), (30, 300)]);
        let t = Instant::now();
        for _ in 0..2 {
            assert!(l.half_free(t));
            l.try_acquire(t).unwrap();
        }
        assert!(!l.half_free(t));
        assert!(l.half_free(t + 10 * SEC));
        l.block(60 * SEC, t);
        assert!(!l.half_free(t + 10 * SEC));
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
