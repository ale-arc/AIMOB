//! Model searches in flight (#810): at most one per appraisal, each with its cancellation signal,
//! and the throttle that keeps progress from flooding the IPC channel.

use crate::error::{DesktopError, DesktopResult};
use aimob_core::model_search::SearchProgress;
use std::{
    cell::Cell,
    collections::HashMap,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};
use uuid::Uuid;

/// Cancellation signals of the searches running now, keyed by appraisal.
#[derive(Default)]
pub struct RunningSearches {
    signals: Mutex<HashMap<Uuid, Arc<AtomicBool>>>,
}

impl RunningSearches {
    /// Registers a search for the appraisal; refused while another one is still running there.
    pub fn begin(self: &Arc<Self>, appraisal_id: Uuid) -> DesktopResult<SearchTicket> {
        let mut signals = self.signals.lock().unwrap_or_else(PoisonError::into_inner);
        if signals.contains_key(&appraisal_id) {
            return Err(DesktopError::conflict(
                "Já há uma busca de modelos em curso nesta avaliação. Aguarde ou cancele-a.",
            ));
        }
        let signal = Arc::new(AtomicBool::new(false));
        signals.insert(appraisal_id, Arc::clone(&signal));
        Ok(SearchTicket { registry: Arc::clone(self), appraisal_id, signal })
    }

    /// Signals the appraisal's running search to stop; `false` when none is running.
    pub fn cancel(&self, appraisal_id: Uuid) -> bool {
        let signals = self.signals.lock().unwrap_or_else(PoisonError::into_inner);
        match signals.get(&appraisal_id) {
            Some(signal) => {
                signal.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }
}

/// A registered search. Dropping it, however the search ended, frees the appraisal.
pub struct SearchTicket {
    registry: Arc<RunningSearches>,
    appraisal_id: Uuid,
    signal: Arc<AtomicBool>,
}

impl SearchTicket {
    pub fn cancelled(&self) -> bool {
        self.signal.load(Ordering::Relaxed)
    }
}

impl Drop for SearchTicket {
    fn drop(&mut self) {
        let mut signals = self.registry.signals.lock().unwrap_or_else(PoisonError::into_inner);
        if signals.get(&self.appraisal_id).is_some_and(|held| Arc::ptr_eq(held, &self.signal)) {
            signals.remove(&self.appraisal_id);
        }
    }
}

/// Admits the first and the last progress and about one per hundredth of the plan in between, so
/// the values sent never decrease and the last one is the evaluated total.
#[derive(Default)]
pub struct ProgressThrottle {
    last_sent: Cell<Option<usize>>,
}

impl ProgressThrottle {
    pub fn admit(&self, progress: SearchProgress) -> bool {
        let step = (progress.planned / 100).max(1);
        let admitted = match self.last_sent.get() {
            None => true,
            Some(last) => {
                progress.evaluated == progress.planned || progress.evaluated >= last + step
            }
        };
        if admitted {
            self.last_sent.set(Some(progress.evaluated));
        }
        admitted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_search_on_the_same_appraisal_is_refused_until_the_first_ends() {
        let registry = Arc::new(RunningSearches::default());
        let id = Uuid::new_v4();
        let ticket = registry.begin(id).expect("first");
        assert!(registry.begin(id).is_err());
        assert!(registry.begin(Uuid::new_v4()).is_ok());
        drop(ticket);
        assert!(registry.begin(id).is_ok());
    }

    #[test]
    fn cancel_reaches_only_the_running_search_of_that_appraisal() {
        let registry = Arc::new(RunningSearches::default());
        let id = Uuid::new_v4();
        assert!(!registry.cancel(id));
        let ticket = registry.begin(id).expect("begin");
        let other = registry.begin(Uuid::new_v4()).expect("other");
        assert!(registry.cancel(id));
        assert!(ticket.cancelled());
        assert!(!other.cancelled());
    }

    #[test]
    fn throttle_sends_first_last_and_about_a_hundredth_in_between() {
        let throttle = ProgressThrottle::default();
        let planned = 1_000;
        let sent: Vec<usize> = (0..=planned)
            .filter(|&evaluated| throttle.admit(SearchProgress { evaluated, planned }))
            .collect();
        assert_eq!(sent.first(), Some(&0));
        assert_eq!(sent.last(), Some(&planned));
        assert!(sent.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(sent.len(), 101);
    }
}
