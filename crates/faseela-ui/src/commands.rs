//! A tiny dependency-free command bus for GUI applications.
//!
//! View code dispatches commands instead of mutating application state
//! directly; the application drains the queue once per frame and handles
//! each command in order. The bus owns delivery only — what a command means
//! stays with the application, which defines its own command type (usually
//! an enum) and matches on it at the drain site.
//!
//! ```
//! use faseela_ui::commands::CommandBus;
//!
//! #[derive(Debug, PartialEq)]
//! enum AppCommand {
//!     Save,
//!     Delete(usize),
//! }
//!
//! let mut bus = CommandBus::new();
//! bus.dispatch(AppCommand::Save);
//! bus.dispatch(AppCommand::Delete(3));
//! assert_eq!(bus.len(), 2);
//!
//! // Once per frame, in the application (not in the view code):
//! let commands = bus.drain();
//! assert_eq!(commands, [AppCommand::Save, AppCommand::Delete(3)]);
//! assert!(bus.is_empty());
//! ```
//!
//! There is deliberately no subscriber list, no prioritization, and no
//! undo history: a queue plus one drain site is the whole mechanism, and
//! anything fancier belongs to the application. Commands dispatched during
//! a frame are handled at the end of that frame, so a button click takes
//! effect one frame after it is drawn — imperceptible, and it keeps every
//! state change in one place.

use std::collections::VecDeque;

/// A first-in, first-out queue of application commands of type `C`.
///
/// The bus is app-owned state, like [`crate::router::Router`]: create one
/// per application (or per view), dispatch from view code, and drain it at
/// one site per frame.
#[derive(Clone, Debug)]
pub struct CommandBus<C> {
    queue: VecDeque<C>,
}

impl<C> Default for CommandBus<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C> CommandBus<C> {
    /// An empty bus.
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
        }
    }

    /// Queue one command, to be handled at the next drain in order.
    pub fn dispatch(&mut self, command: C) {
        self.queue.push_back(command);
    }

    /// Queue several commands in iteration order.
    pub fn dispatch_all(&mut self, commands: impl IntoIterator<Item = C>) {
        self.queue.extend(commands);
    }

    /// The number of commands waiting to be handled.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Whether any command is waiting to be handled.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Drop all waiting commands without handling them.
    pub fn clear(&mut self) {
        self.queue.clear();
    }

    /// Take all waiting commands in dispatch order, leaving the bus empty.
    pub fn drain(&mut self) -> Vec<C> {
        self.queue.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum TestCommand {
        Save,
        Delete(usize),
        Open(String),
    }

    #[test]
    fn bus_starts_empty() {
        let bus: CommandBus<TestCommand> = CommandBus::new();
        assert_eq!(bus.len(), 0);
        assert!(bus.is_empty());
        assert_eq!(CommandBus::<TestCommand>::default().len(), 0);
    }

    #[test]
    fn dispatch_queues_in_order_and_drain_empties() {
        let mut bus = CommandBus::new();
        bus.dispatch(TestCommand::Save);
        bus.dispatch(TestCommand::Delete(3));
        bus.dispatch(TestCommand::Open("notes".to_owned()));
        assert_eq!(bus.len(), 3);
        assert!(!bus.is_empty());

        assert_eq!(
            bus.drain(),
            [
                TestCommand::Save,
                TestCommand::Delete(3),
                TestCommand::Open("notes".to_owned()),
            ]
        );
        assert_eq!(bus.len(), 0);
        assert!(bus.is_empty());
        assert!(bus.drain().is_empty());
    }

    #[test]
    fn dispatch_all_queues_in_iteration_order() {
        let mut bus = CommandBus::new();
        bus.dispatch_all([TestCommand::Save, TestCommand::Delete(1)]);
        bus.dispatch(TestCommand::Save);
        assert_eq!(
            bus.drain(),
            [TestCommand::Save, TestCommand::Delete(1), TestCommand::Save,]
        );
    }

    #[test]
    fn clear_drops_waiting_commands() {
        let mut bus = CommandBus::new();
        bus.dispatch(TestCommand::Save);
        bus.dispatch(TestCommand::Delete(2));
        bus.clear();
        assert!(bus.is_empty());
        assert!(bus.drain().is_empty());
    }
}
