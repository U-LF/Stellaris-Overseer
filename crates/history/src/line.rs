//! Which recorded saves lead up to the game being shown.
//!
//! Load an old save and play on, and the saves made before that belong to a
//! game that no longer happened. Nothing is thrown away (you may go back to
//! it); the ones that are not part of the shown game's past are left out.
//!
//! The game's own event log decides. A save is part of the past when its log
//! is the beginning of the shown one's, and the shown one has nothing older
//! that is missing from it. Two games rarely stay alike for more than a few
//! weeks. For those weeks the log can't tell, and the order the files were
//! written in does: a save made after one with a later date means that an
//! older save was loaded in between.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;

use crate::store::Entry;
use crate::{day, Event, FileRef, Point, Store};

/// Log entries two saves must share after a date to be sure they are the same game there.
const PROOF: usize = 3;

/// The past of one save, oldest first; the save itself is last.
#[derive(Debug, Clone, Default)]
pub struct Line {
    pub(crate) which: Vec<usize>,
    /// Saves with an earlier date that belong to another turn of events.
    pub left_out: usize,
}

/// One country's log up to a save: each entry's day.
struct Chain {
    days: Vec<i64>,
    /// The oldest entry is known; otherwise the start of the log is damaged.
    whole: bool,
}

struct Past<'a> {
    chains: BTreeMap<u64, Chain>,
    /// Entry id → its place in its country's chain.
    place: HashMap<&'a str, usize>,
}

impl<'a> Past<'a> {
    fn of(store: &'a Store, tip: &'a Entry) -> Past<'a> {
        let mut chains = BTreeMap::new();
        let mut place = HashMap::new();
        for (c, last) in &tip.log {
            let mut ids = Vec::new();
            let mut days = Vec::new();
            let mut at = Some(last.as_str()).filter(|id| !id.is_empty());
            let mut whole = true;
            while let Some(id) = at {
                let Some(e) = store.events.get(id) else {
                    whole = false;
                    break;
                };
                ids.push(id);
                days.push(day(&e.date).unwrap_or(0));
                at = e.prev.as_deref();
            }
            ids.reverse();
            days.reverse();
            for (i, id) in ids.iter().enumerate() {
                place.insert(*id, i);
            }
            chains.insert(*c, Chain { days, whole });
        }
        Past { chains, place }
    }

    /// Whether `e`'s logs are the beginning of the shown save's.
    fn holds(&self, store: &Store, e: &Entry) -> bool {
        let fits = e.log.iter().all(|(c, last)| {
            // an empire that is gone by now can't contradict anything
            let Some(chain) = self.chains.get(c) else {
                return true;
            };
            if last.is_empty() {
                return !chain.whole || chain.days.first().is_none_or(|first| *first >= e.day);
            }
            match self.place.get(last.as_str()) {
                // nothing may have happened between it and the entry that follows
                Some(i) => chain.days.get(i + 1).is_none_or(|next| *next >= e.day),
                // an entry this file lost says nothing either way
                None => !chain.whole || !store.events.contains_key(last),
            }
        });
        // an empire without a log then can only have logged something since
        fits && self
            .chains
            .iter()
            .filter(|(c, chain)| chain.whole && !e.log.contains_key(c))
            .all(|(_, chain)| chain.days.first().is_none_or(|first| *first >= e.day))
    }

    /// How many entries after `day` `e` shares with the shown save.
    fn shared_after(&self, e: &Entry, day: i64) -> usize {
        e.log
            .iter()
            .filter_map(|(c, last)| {
                let i = *self.place.get(last.as_str())?;
                let days = &self.chains.get(c)?.days[..=i];
                Some(days.iter().rev().take_while(|d| **d > day).count())
            })
            .sum()
    }
}

impl Store {
    /// The past of the save `file`, or of the save written last.
    pub fn line(&self, file: Option<&FileRef>) -> Line {
        let shown = file
            .and_then(|f| self.entry_of(f))
            .or_else(|| (0..self.entries.len()).max_by_key(|&i| self.entries[i].saved));
        shown.map(|tip| self.line_at(tip)).unwrap_or_default()
    }

    fn line_at(&self, tip: usize) -> Line {
        let t = &self.entries[tip];
        let past = Past::of(self, t);
        let earlier: Vec<usize> = (0..self.entries.len())
            .filter(|&i| i != tip && self.entries[i].day <= t.day)
            .collect();
        let held: Vec<usize> = earlier
            .iter()
            .copied()
            .filter(|&i| past.holds(self, &self.entries[i]))
            .collect();
        let at = |i: usize| &self.entries[i];
        // a later file with an earlier date: an older save was loaded in between
        let undone = |i: usize| {
            held.iter().chain([&tip]).any(|&q| {
                at(q).day <= at(i).day
                    && at(q).saved > at(i).saved
                    // what was written after the shown save says nothing about its past
                    && at(q).saved <= t.saved
                    && q != i
                    && (at(q).day == at(i).day || past.shared_after(at(i), at(q).day) < PROOF)
            })
        };
        let mut which: Vec<usize> = held
            .iter()
            .copied()
            // of two saves of the shown day, the shown one is the point
            .filter(|&i| at(i).day != t.day)
            .filter(|&i| {
                // written after the shown save: it can't be part of its past, unless
                // the log proves it (files copied from elsewhere get new times)
                let after = at(i).saved > t.saved;
                !(undone(i) || after && !self.proven(&past, i, &held))
            })
            .collect();
        which.sort_by_key(|&i| (at(i).day, at(i).saved));
        // two saves of the same day are one point, not two turns of events
        let left_out = earlier
            .iter()
            .filter(|&&i| at(i).day != t.day && which.iter().all(|&w| at(w).day != at(i).day))
            .count();
        which.push(tip);
        Line { which, left_out }
    }

    /// The log has enough after the save before it to place `i` in the past for sure.
    fn proven(&self, past: &Past, i: usize, held: &[usize]) -> bool {
        let before = held
            .iter()
            .map(|&q| self.entries[q].day)
            .filter(|d| *d < self.entries[i].day)
            .max()
            .unwrap_or(i64::MIN);
        past.shared_after(&self.entries[i], before) >= PROOF
    }

    fn entry_of(&self, f: &FileRef) -> Option<usize> {
        let id = self.point_of(f)?;
        self.entries.iter().position(|e| e.id == id)
    }

    pub fn dates(&self, line: &Line) -> Vec<&str> {
        line.which
            .iter()
            .map(|&i| self.entries[i].date.as_str())
            .collect()
    }

    pub fn points(&self, line: &Line) -> Result<Vec<(FileRef, Point)>> {
        let entries = || line.which.iter().map(|&i| &self.entries[i]);
        let files: Vec<&FileRef> = entries().map(|e| &e.file).collect();
        let found = crate::store::figures(self.path(), entries());
        Ok(found
            .into_iter()
            .map(|(i, p)| (files[i].clone(), p))
            .collect())
    }

    /// Everything the log of the line's last save says, and what the logs of
    /// empires that are gone by then said when they were last seen. In order.
    pub fn events(&self, line: &Line) -> Vec<&Event> {
        let mut last: BTreeMap<u64, &str> = BTreeMap::new();
        for &i in &line.which {
            for (c, id) in self.entries[i].log.iter().filter(|(_, id)| !id.is_empty()) {
                last.insert(*c, id);
            }
        }
        let mut out = Vec::new();
        for id in last.values() {
            let mut at = Some(*id);
            while let Some(e) = at.and_then(|id| self.events.get(id)) {
                out.push(e);
                at = e.prev.as_deref();
            }
        }
        out.sort_by_key(|e| (day(&e.date), e.country));
        out
    }
}

#[cfg(test)]
mod tests;
