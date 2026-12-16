//! Keyboard focus scoped to the open modal overlay.
//!
//! The stock `focus_next`/`focus_previous` operations walk the whole widget tree, so Tab would
//! land on inputs hidden behind a modal. These operations only treat focusables inside the
//! container tagged with [`MODAL_SCOPE`] as candidates, wrap around, and unfocus everything else.

use iced::advanced::widget::operation::focusable::{Count, Focusable};
use iced::advanced::widget::operation::{self, Operation, Outcome};
use iced::advanced::widget::{operate, Id};
use iced::{Rectangle, Task};

pub const MODAL_SCOPE: &str = "atunner-modal";

pub fn scope_id() -> Id {
    Id::new(MODAL_SCOPE)
}

#[derive(Default)]
struct Gate {
    inside: bool,
    armed: bool,
}

impl Gate {
    fn on_container(&mut self, id: Option<&Id>) {
        self.armed = !self.inside && id.is_some_and(|i| *i == scope_id());
    }

    fn enter(&mut self) -> bool {
        let entered = std::mem::take(&mut self.armed);
        if entered {
            self.inside = true;
        }
        entered
    }

    fn leave(&mut self, entered: bool) {
        if entered {
            self.inside = false;
        }
    }
}

#[derive(Default)]
struct CountScoped {
    gate: Gate,
    count: Count,
}

impl Operation<Count> for CountScoped {
    fn container(&mut self, id: Option<&Id>, _bounds: Rectangle) {
        self.gate.on_container(id);
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Count>)) {
        let entered = self.gate.enter();
        operate(self);
        self.gate.leave(entered);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if !self.gate.inside {
            return;
        }
        if state.is_focused() {
            self.count.focused = Some(self.count.total);
        }
        self.count.total += 1;
    }

    fn finish(&self) -> Outcome<Count> {
        Outcome::Some(self.count)
    }
}

struct FocusScoped {
    gate: Gate,
    count: Count,
    current: usize,
    forward: bool,
}

impl FocusScoped {
    fn new(count: Count, forward: bool) -> Self {
        Self {
            gate: Gate::default(),
            count,
            current: 0,
            forward,
        }
    }

    fn target(&self) -> usize {
        let total = self.count.total;
        match (self.count.focused, self.forward) {
            (None, true) => 0,
            (None, false) => total - 1,
            (Some(f), true) => (f + 1) % total,
            (Some(f), false) => (f + total - 1) % total,
        }
    }
}

impl<T> Operation<T> for FocusScoped {
    fn container(&mut self, id: Option<&Id>, _bounds: Rectangle) {
        self.gate.on_container(id);
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        let entered = self.gate.enter();
        operate(self);
        self.gate.leave(entered);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if !self.gate.inside {
            state.unfocus();
            return;
        }
        let index = self.current;
        self.current += 1;
        if self.count.total == 0 {
            return;
        }
        if index == self.target() {
            state.focus();
        } else if state.is_focused() {
            state.unfocus();
        }
    }
}

/// Moves focus to the next (or previous) input inside the modal and clears focus behind it.
pub fn step<T: Send + 'static>(forward: bool) -> Task<T> {
    let next: fn(Count) -> FocusScoped = if forward {
        |count| FocusScoped::new(count, true)
    } else {
        |count| FocusScoped::new(count, false)
    };
    operate(operation::then(CountScoped::default(), next))
}
