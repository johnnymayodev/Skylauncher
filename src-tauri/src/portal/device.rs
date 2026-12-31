//! The Portal of Power itself: what is standing on it, and how it answers a game.
//!
//! Nothing here knows how the messages arrive; `usbip` carries them.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use super::figure::{BLOCK_COUNT, Block, Figure};

pub const SLOT_COUNT: usize = 16;
pub const REPORT_SIZE: usize = 32;

pub type Report = [u8; REPORT_SIZE];

/// How long a game may go without reading the portal before it counts as gone. Spyro's
/// Adventure pauses for up to 0.4 seconds while it starts and loads.
const QUIET: Duration = Duration::from_secs(3);

/// What a status report says about one slot. Bit 0 means a figure is there, and bit 1
/// means that has just changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
enum Presence {
    #[default]
    Empty = 0,
    Ready = 1,
    Removing = 2,
    Added = 3,
}

impl Presence {
    fn has_figure(self) -> bool {
        matches!(self, Self::Ready | Self::Added)
    }
}

#[derive(Debug, Default)]
struct Slot {
    figure: Option<Figure>,
    /// What the game was last told.
    reported: Presence,
    /// What it still has to be told, one step per report, so it never misses a change.
    upcoming: VecDeque<Presence>,
}

impl Slot {
    fn is_occupied(&self) -> bool {
        self.upcoming.back().unwrap_or(&self.reported).has_figure()
    }

    fn is_free(&self) -> bool {
        self.reported == Presence::Empty && self.upcoming.is_empty()
    }

    fn report_next(&mut self) {
        if let Some(next) = self.upcoming.pop_front() {
            self.reported = next;
            if self.is_free() {
                self.figure = None;
            }
        }
    }
}

/// The colour the game has set, as red, green and blue.
pub type Light = [u8; 3];

#[derive(Debug, Default)]
pub struct Portal {
    slots: [Slot; SLOT_COUNT],
    /// Whether a game has switched the portal on. Games don't switch it off when they
    /// close.
    active: bool,
    last_read: Option<Instant>,
    counter: u8,
    light: Light,
    replies: VecDeque<Report>,
    save_error: Option<String>,
}

impl Portal {
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Whether a game is using the portal right now. A running game never stops reading it.
    pub fn is_in_use(&self) -> bool {
        self.active && self.last_read.is_some_and(|read| read.elapsed() < QUIET)
    }

    pub fn light(&self) -> Light {
        self.light
    }

    /// Why the game's last save didn't reach the figure's file, if it didn't.
    pub fn save_error(&self) -> Option<&str> {
        self.save_error.as_deref()
    }

    /// The figures standing on the portal, with their slots.
    pub fn figures(&self) -> impl Iterator<Item = (usize, &Figure)> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.is_occupied())
            .filter_map(|(number, slot)| Some((number, slot.figure.as_ref()?)))
    }

    /// Whether any slot still holds this figure, including one that's being lifted.
    pub fn has_figure(&self, path: &std::path::Path) -> bool {
        self.slots
            .iter()
            .any(|slot| slot.figure.as_ref().is_some_and(|f| f.path() == path))
    }

    /// Puts a figure on the portal and returns its slot.
    pub fn place(&mut self, mut figure: Figure) -> Result<usize, String> {
        if self
            .figures()
            .any(|(_, other)| other.path() == figure.path())
        {
            return Err("That figure is already on the portal.".into());
        }
        let number = self
            .slots
            .iter()
            .position(Slot::is_free)
            .ok_or("The portal is full. Remove a figure first.")?;
        // The same figure may have just been lifted, with the game not told yet. Carry on
        // with that copy, so two copies can't save over each other.
        let lifted = self.slots.iter_mut().find(|slot| {
            slot.figure
                .as_ref()
                .is_some_and(|f| f.path() == figure.path())
        });
        if let Some(latest) = lifted.and_then(|slot| slot.figure.take()) {
            figure = latest;
        }
        let slot = &mut self.slots[number];
        slot.figure = Some(figure);
        if self.active {
            slot.upcoming.extend([Presence::Added, Presence::Ready]);
        } else {
            slot.reported = Presence::Ready;
        }
        self.save_error = None;
        Ok(number)
    }

    pub fn remove(&mut self, number: usize) -> Result<(), String> {
        let slot = self
            .slots
            .get_mut(number)
            .filter(|slot| slot.is_occupied())
            .ok_or("That figure is no longer on the portal.")?;
        if self.active && slot.reported.has_figure() {
            slot.upcoming.extend([Presence::Removing, Presence::Empty]);
        } else {
            // No game has seen this figure, so there's nothing to tell it.
            *slot = Slot::default();
        }
        Ok(())
    }

    /// Lifts one figure and places another. If the new one can't be placed, nothing moves.
    pub fn swap(&mut self, number: usize, figure: Figure) -> Result<usize, String> {
        let is_same =
            |(other, current): (usize, &Figure)| other == number && current.path() == figure.path();
        if self.figures().any(is_same) {
            return Ok(number);
        }
        // Lifting first would free this slot when no game is watching, but then a refused
        // figure would leave the portal empty.
        let placed = self.place(figure)?;
        if let Err(error) = self.remove(number) {
            self.remove(placed)?;
            return Err(error);
        }
        Ok(placed)
    }

    /// The portal lost its connection or was switched off by the game. Figures stay on it.
    fn deactivate(&mut self) {
        self.active = false;
        self.light = Light::default();
        for slot in &mut self.slots {
            if slot.is_occupied() {
                slot.reported = Presence::Ready;
                slot.upcoming.clear();
            } else {
                *slot = Slot::default();
            }
        }
    }

    pub fn unplugged(&mut self) {
        self.deactivate();
        self.replies.clear();
    }

    /// What the game gets when it next reads: an answer if one is waiting, otherwise a
    /// status report.
    ///
    /// Answers must not be held back. Waiting even 22 ms, as Dolphin's own portal does,
    /// makes Spyro's Adventure reset the portal over and over and never read a figure.
    pub fn next_report(&mut self) -> Report {
        self.last_read = Some(Instant::now());
        self.replies
            .pop_front()
            .unwrap_or_else(|| self.status_report())
    }

    fn status_report(&mut self) -> Report {
        let mut presence = 0u32;
        for (number, slot) in self.slots.iter_mut().enumerate() {
            if self.active {
                slot.report_next();
            }
            presence |= (slot.reported as u32) << (number * 2);
        }
        let mut report = [0; REPORT_SIZE];
        report[0] = b'S';
        report[1..5].copy_from_slice(&presence.to_le_bytes());
        report[5] = self.counter;
        report[6] = self.active.into();
        self.counter = self.counter.wrapping_add(1);
        report
    }

    fn reply(&mut self, bytes: &[u8]) {
        let mut report = [0; REPORT_SIZE];
        report[..bytes.len()].copy_from_slice(bytes);
        self.replies.push_back(report);
    }

    /// Handles a command from the game. `None` means the portal doesn't understand it.
    pub fn command(&mut self, command: &[u8]) -> Option<()> {
        match *command {
            [b'R', ..] => self.reply(&[b'R', 0x02, 0x1b]),
            [b'A', on, ..] => {
                if on == 1 {
                    self.activate();
                } else {
                    self.deactivate();
                }
                self.reply(&[b'A', on, 0xff, 0x77]);
            }
            [b'C', red, green, blue, ..] => self.light = [red, green, blue],
            [b'J', _, red, green, blue, ..] => {
                self.light = [red, green, blue];
                self.reply(b"J");
            }
            // Side lights and speaker settings, which this portal doesn't have.
            [b'L' | b'S' | b'V', ..] => {}
            [b'M', on, ..] => self.reply(&[b'M', on, 0x00, 0x19]),
            [b'Q', slot, block, ..] if usize::from(block) < BLOCK_COUNT => {
                self.query(slot & 0xf, block);
            }
            [b'W', slot, block, ref rest @ ..] if usize::from(block) < BLOCK_COUNT => {
                self.write(slot & 0xf, block, rest.first_chunk()?);
            }
            _ => return None,
        }
        Some(())
    }

    fn activate(&mut self) {
        if self.active {
            return;
        }
        self.active = true;
        for slot in &mut self.slots {
            if slot.is_occupied() {
                slot.upcoming = [Presence::Added, Presence::Ready].into();
            }
        }
    }

    /// The figure in a slot, if the game has been told that it's there.
    fn visible_figure(&mut self, slot: u8) -> Option<&mut Figure> {
        let slot = &mut self.slots[usize::from(slot)];
        slot.reported
            .has_figure()
            .then_some(slot.figure.as_mut())
            .flatten()
    }

    fn query(&mut self, slot: u8, block: u8) {
        let mut answer = [0; 3 + size_of::<Block>()];
        answer[0] = b'Q';
        answer[1] = 0x01;
        answer[2] = block;
        if let Some(figure) = self.visible_figure(slot) {
            answer[1] = 0x10 | slot;
            answer[3..].copy_from_slice(figure.block(block.into()));
        }
        self.reply(&answer);
    }

    fn write(&mut self, slot: u8, block: u8, data: &Block) {
        let result = self
            .visible_figure(slot)
            .map(|figure| figure.write_block(block.into(), data));
        let saved = matches!(result, Some(Ok(())));
        match result {
            Some(Ok(())) => self.save_error = None,
            Some(Err(error)) => {
                self.save_error = Some(format!(
                    "The game's progress couldn't be saved to the figure's file: {error}"
                ));
            }
            None => {}
        }
        self.reply(&[b'W', if saved { 0x10 | slot } else { 0x01 }, block]);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test_support::{TempDir, write_figure};

    fn figure(dir: &TempDir, name: &str) -> Figure {
        let path = dir.path().join(format!("{name}.sky"));
        if !path.exists() {
            write_figure(dir.path(), name, name.len() as u16);
        }
        Figure::load(path).unwrap()
    }

    fn active_portal() -> Portal {
        let mut portal = Portal::default();
        portal.command(&[b'A', 1]).unwrap();
        assert_eq!(portal.next_report()[..4], [b'A', 1, 0xff, 0x77]);
        portal
    }

    fn presence(report: &Report, slot: usize) -> u32 {
        assert_eq!(report[0], b'S');
        let bits = u32::from_le_bytes(report[1..5].try_into().unwrap());
        (bits >> (slot * 2)) & 3
    }

    fn next(portal: &mut Portal, slot: usize) -> u32 {
        presence(&portal.next_report(), slot)
    }

    #[test]
    fn the_game_can_start_the_portal() {
        let mut portal = Portal::default();
        portal.command(&[b'R', 0]).unwrap();
        assert_eq!(portal.next_report()[..3], [0x52, 0x02, 0x1b]);
        assert_eq!(portal.next_report()[6], 0);

        portal.command(&[b'A', 1]).unwrap();
        assert_eq!(portal.next_report()[..4], [0x41, 0x01, 0xff, 0x77]);
        let first = portal.next_report();
        let second = portal.next_report();
        assert_eq!((first[0], first[6]), (b'S', 1));
        assert_eq!(second[5], first[5].wrapping_add(1));

        portal.command(&[b'M', 1]).unwrap();
        assert_eq!(portal.next_report()[..4], [b'M', 1, 0, 0x19]);
    }

    #[test]
    fn the_game_sets_the_light() {
        let mut portal = active_portal();
        portal.command(&[b'C', 1, 2, 3]).unwrap();
        assert_eq!(portal.light(), [1, 2, 3]);
        assert_eq!(portal.next_report()[0], b'S', "colour needs no answer");
        portal.command(&[b'J', 0, 4, 5, 6, 0, 0]).unwrap();
        assert_eq!(portal.light(), [4, 5, 6]);
        assert_eq!(portal.next_report()[0], b'J');
    }

    #[test]
    fn unknown_and_cut_off_commands_are_refused() {
        let mut portal = active_portal();
        let commands: [&[u8]; 7] = [
            &[],
            &[0x7a, 0],
            b"A",
            &[b'C', 1, 2],
            &[b'Q', 0x10, 64],
            &[
                b'W', 0x10, 64, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            &[b'W', 0x10, 9, 1, 2, 3],
        ];
        for command in commands {
            assert_eq!(portal.command(command), None, "{command:?}");
        }
    }

    #[test]
    fn the_game_sees_every_step_of_placing_and_removing() {
        let dir = TempDir::new();
        let mut portal = active_portal();
        let slot = portal.place(figure(&dir, "Spyro")).unwrap();
        assert_eq!([(); 3].map(|()| next(&mut portal, slot)), [3, 1, 1]);
        portal.remove(slot).unwrap();
        assert_eq!([(); 3].map(|()| next(&mut portal, slot)), [2, 0, 0]);
    }

    #[test]
    fn answers_go_out_on_the_very_next_read() {
        let dir = TempDir::new();
        let mut portal = active_portal();
        let slot = portal.place(figure(&dir, "Spyro")).unwrap();
        next(&mut portal, slot);
        portal.command(&[b'Q', 0x10, 1]).unwrap();
        assert_eq!(portal.next_report()[..3], [b'Q', 0x10, 1]);
    }

    #[test]
    fn the_game_reads_every_block() {
        let dir = TempDir::new();
        let spyro = figure(&dir, "Spyro");
        let data = fs::read(spyro.path()).unwrap();
        let mut portal = active_portal();
        let slot = portal.place(spyro).unwrap();
        next(&mut portal, slot);
        for block in 0..BLOCK_COUNT {
            portal.command(&[b'Q', 0x10, block as u8]).unwrap();
            let answer = portal.next_report();
            assert_eq!(answer[1..3], [0x10, block as u8]);
            assert_eq!(answer[3..19], data[block * 16..][..16], "block {block}");
        }
    }

    #[test]
    fn reading_or_writing_an_empty_slot_reports_an_error() {
        let mut portal = active_portal();
        portal.command(&[b'Q', 0x1f, 1]).unwrap();
        assert_eq!(portal.next_report()[..3], [b'Q', 0x01, 1]);
        let mut write = [0; 19];
        write[..3].copy_from_slice(&[b'W', 0x1f, 1]);
        portal.command(&write).unwrap();
        assert_eq!(portal.next_report()[..3], [b'W', 0x01, 1]);
        assert_eq!(portal.save_error(), None);
    }

    #[test]
    fn a_save_that_fails_is_reported_to_the_game_and_the_user() {
        let dir = TempDir::new();
        let mut portal = active_portal();
        portal.place(figure(&dir, "Spyro")).unwrap();
        portal.next_report();
        let mut write = [7; 19];
        write[..3].copy_from_slice(&[b'W', 0x10, 9]);

        let obstacle = dir.path().join("Spyro.sky.tmp");
        fs::create_dir(&obstacle).unwrap();
        portal.command(&write).unwrap();
        assert_eq!(portal.next_report()[..3], [b'W', 0x01, 9]);
        assert!(portal.save_error().is_some());

        fs::remove_dir(&obstacle).unwrap();
        portal.command(&write).unwrap();
        assert_eq!(portal.next_report()[..3], [b'W', 0x10, 9]);
        assert_eq!(portal.save_error(), None);
    }

    #[test]
    fn a_figure_cannot_be_placed_twice() {
        let dir = TempDir::new();
        let mut portal = Portal::default();
        portal.place(figure(&dir, "Spyro")).unwrap();
        assert!(portal.place(figure(&dir, "Spyro")).is_err());
        assert_eq!(portal.figures().count(), 1);
    }

    #[test]
    fn a_refused_swap_leaves_the_portal_as_it_was() {
        let dir = TempDir::new();
        let mut portal = active_portal();
        portal.place(figure(&dir, "Spyro")).unwrap();
        portal.place(figure(&dir, "Gill Grunt")).unwrap();
        assert!(portal.swap(0, figure(&dir, "Gill Grunt")).is_err());
        assert!(portal.swap(9, figure(&dir, "Trigger Happy")).is_err());
        let slots: Vec<_> = portal.figures().map(|(slot, _)| slot).collect();
        assert_eq!(slots, [0, 1]);
        assert_eq!(portal.swap(0, figure(&dir, "Spyro")), Ok(0));
    }

    #[test]
    fn swapping_works_however_long_the_game_is_paused() {
        let dir = TempDir::new();
        for mut portal in [Portal::default(), active_portal()] {
            let mut slot = portal.place(figure(&dir, "Spyro")).unwrap();
            for turn in 0..50 {
                let name = if turn % 2 == 0 { "Gill Grunt" } else { "Spyro" };
                slot = portal.swap(slot, figure(&dir, name)).unwrap();
            }
            assert_eq!(portal.figures().count(), 1);
        }
    }

    #[test]
    fn all_sixteen_slots_can_be_used() {
        let dir = TempDir::new();
        let mut portal = active_portal();
        for number in 0..SLOT_COUNT {
            let slot = portal.place(figure(&dir, &format!("figure {number}")));
            assert_eq!(slot, Ok(number));
        }
        assert!(portal.place(figure(&dir, "one more")).is_err());
        portal.next_report();
        assert_eq!(portal.next_report()[1..5], [0x55; 4]);
    }

    #[test]
    fn a_figure_lifted_and_put_back_keeps_a_save_that_was_under_way() {
        let dir = TempDir::new();
        let mut portal = active_portal();
        let slot = portal.place(figure(&dir, "Spyro")).unwrap();
        portal.next_report();
        let stale = figure(&dir, "Spyro");
        portal.remove(slot).unwrap();
        let mut write = [7; 19];
        write[..3].copy_from_slice(&[b'W', 0x10, 9]);
        portal.command(&write).unwrap();
        portal.next_report();

        let slot = portal.place(stale).unwrap();
        while next(&mut portal, slot) != 1 {}
        portal.command(&[b'Q', 0x10 | slot as u8, 9]).unwrap();
        assert_eq!(portal.next_report()[3..19], [7; 16]);
    }

    #[test]
    fn a_game_that_stops_reading_is_no_longer_using_the_portal() {
        let mut portal = active_portal();
        portal.next_report();
        assert!(portal.is_in_use());

        portal.last_read = Instant::now().checked_sub(QUIET);
        assert!(!portal.is_in_use());

        // A paused game carries on where it was, without switching the portal on again.
        assert_eq!(portal.next_report()[6], 1);
        assert!(portal.is_in_use());
    }

    #[test]
    fn figures_stay_through_a_disconnect_and_are_announced_again() {
        let dir = TempDir::new();
        let mut portal = active_portal();
        portal.place(figure(&dir, "Spyro")).unwrap();
        let gone = portal.place(figure(&dir, "Gill Grunt")).unwrap();
        portal.next_report();
        portal.remove(gone).unwrap();
        portal.command(&[b'Q', 0x10, 1]).unwrap();
        portal.unplugged();
        assert!(!portal.is_active());
        assert_eq!(portal.figures().count(), 1);

        portal.command(&[b'A', 1]).unwrap();
        assert_eq!(portal.next_report()[0], b'A', "old answers are dropped");
        let report = portal.next_report();
        assert_eq!((presence(&report, 0), presence(&report, gone)), (3, 0));
        assert_eq!(next(&mut portal, 0), 1);
    }
}
