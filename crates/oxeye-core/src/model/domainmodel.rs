//! Port of `model.domainmodel`. Java's components register with the `DomainModel`, which snapshots them for undo.
//! Here the fundamental components are the fields of one state struct implementing [`FundamentalComponents`], so a
//! snapshot is a clone of that struct. Write locks, event lockers and subscriptions have no equivalent: callers own
//! `&mut DomainModel`, so there is exactly one writer.

/// A piece of undoable data. Notifies (sets `modified`) only when the value changes, like `ObservableField.set`.
#[derive(Debug, Clone)]
pub struct DataComponent<T> {
    value: T,
    default_value: T,
    modified: bool,
}

impl<T: Clone + PartialEq> DataComponent<T> {
    pub fn new(default_value: T) -> Self {
        Self { value: default_value.clone(), default_value, modified: false }
    }

    pub fn get(&self) -> &T {
        &self.value
    }

    pub fn set(&mut self, value: T) {
        if value != self.value {
            self.value = value;
            self.modified = true;
        }
    }

    pub fn reset(&mut self) {
        self.set(self.default_value.clone());
    }

    pub fn is_reset(&self) -> bool {
        self.value == self.default_value
    }

    /// Changes what [`reset`](Self::reset) returns to; the current value is untouched.
    pub fn set_default_value(&mut self, default_value: T) {
        self.default_value = default_value;
    }

    pub fn restore_from(&mut self, snapshot: &Self) {
        self.set(snapshot.value.clone());
    }

    /// Returns whether the component changed since the last call.
    pub fn take_modified(&mut self) -> bool {
        std::mem::take(&mut self.modified)
    }
}

impl<T: PartialEq> PartialEq for DataComponent<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IllegalModificationError(pub String);

impl std::fmt::Display for IllegalModificationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IllegalModificationError {}

/// A bounded list of undoable data. Unlike [`DataComponent`], every mutation counts as a modification
/// (Java's `ObservableList` always notifies, which makes dependents recompute).
#[derive(Debug, Clone)]
pub struct ListComponent<T> {
    items: Vec<T>,
    max_capacity: usize,
    modified: bool,
}

impl<T: Clone + PartialEq> ListComponent<T> {
    pub fn new(max_capacity: usize) -> Self {
        Self { items: Vec::new(), max_capacity, modified: false }
    }

    /// Returns false, leaving the list untouched, when it is full.
    pub fn add(&mut self, item: T) -> bool {
        if self.items.len() >= self.max_capacity {
            return false;
        }
        self.items.push(item);
        self.modified = true;
        true
    }

    pub fn replace_at(&mut self, index: usize, item: T) {
        self.items[index] = item;
        self.modified = true;
    }

    /// Replaces the first element equal to `old`.
    pub fn replace(&mut self, old: &T, new: T) -> bool {
        let Some(index) = self.items.iter().position(|x| x == old) else { return false };
        self.replace_at(index, new);
        true
    }

    pub fn remove_at(&mut self, index: usize) -> T {
        self.modified = true;
        self.items.remove(index)
    }

    /// Removes the first element equal to `item`; the list is notified either way, like Java.
    pub fn remove(&mut self, item: &T) {
        if let Some(index) = self.items.iter().position(|x| x == item) {
            self.items.remove(index);
        }
        self.modified = true;
    }

    pub fn set(&mut self, items: &[T]) -> Result<(), IllegalModificationError> {
        if items.len() > self.max_capacity {
            return Err(IllegalModificationError("Attempting to set list to size greater than maxCapacity.".into()));
        }
        self.items = items.to_vec();
        self.modified = true;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.items.clear();
        self.modified = true;
    }

    pub fn is_reset(&self) -> bool {
        self.items.is_empty()
    }

    pub fn restore_from(&mut self, snapshot: &Self) {
        self.items.clone_from(&snapshot.items);
        self.modified = true;
    }

    pub fn get(&self) -> &[T] {
        &self.items
    }

    pub fn last(&self) -> Option<&T> {
        self.items.last()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn max_capacity(&self) -> usize {
        self.max_capacity
    }

    pub fn take_modified(&mut self) -> bool {
        std::mem::take(&mut self.modified)
    }
}

impl<T: PartialEq> PartialEq for ListComponent<T> {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

/// The set of undoable components. `PartialEq` compares content only, never the `modified` flags.
pub trait FundamentalComponents: Clone + PartialEq {
    fn reset(&mut self);
    fn is_reset(&self) -> bool;
    /// Sets every component to the value it had in `snapshot`.
    fn restore_from(&mut self, snapshot: &Self);
    /// Whether any component was modified since the last call.
    fn take_modified(&mut self) -> bool;
}

const HISTORY_CAPACITY: usize = 100;

/// Port of `DomainModelHistory`: a bounded list of snapshots with a cursor.
#[derive(Debug, Clone)]
pub struct DomainModelHistory<S> {
    snapshots: Vec<S>,
    current_index: usize,
    max_capacity: usize,
}

impl<S: Clone + PartialEq> DomainModelHistory<S> {
    pub fn new(initial: S, max_capacity: usize) -> Self {
        Self { snapshots: vec![initial], current_index: 0, max_capacity }
    }

    pub fn save_snapshot_if_unique_from_last_snapshot(&mut self, state: &S) {
        if self.snapshots[self.current_index] == *state {
            return;
        }
        self.current_index += 1;
        self.snapshots.truncate(self.current_index);
        self.snapshots.push(state.clone());
        if self.snapshots.len() > self.max_capacity {
            self.snapshots.remove(0);
            self.current_index -= 1;
        }
    }

    pub fn has_previous_snapshot(&self) -> bool {
        self.current_index > 0
    }

    pub fn has_next_snapshot(&self) -> bool {
        self.current_index + 1 < self.snapshots.len()
    }

    pub fn move_to_previous_snapshot_and_get(&mut self) -> &S {
        self.current_index -= 1;
        &self.snapshots[self.current_index]
    }

    pub fn move_to_next_snapshot_and_get(&mut self) -> &S {
        self.current_index += 1;
        &self.snapshots[self.current_index]
    }

    pub fn delete_history(&mut self) {
        let current = self.snapshots.swap_remove(self.current_index);
        self.snapshots.clear();
        self.snapshots.push(current);
        self.current_index = 0;
    }

    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }
}

/// Port of `DomainModel`: owns the fundamental state and its undo history.
#[derive(Debug, Clone)]
pub struct DomainModel<S: FundamentalComponents> {
    state: S,
    history: DomainModelHistory<S>,
    modified_during_current_write: bool,
}

impl<S: FundamentalComponents> DomainModel<S> {
    pub fn new(state: S) -> Self {
        let history = DomainModelHistory::new(state.clone(), HISTORY_CAPACITY);
        Self { state, history, modified_during_current_write: false }
    }

    pub fn state(&self) -> &S {
        &self.state
    }

    /// Mutable access for the duration of a write; finish it with [`release_write_lock`](Self::release_write_lock).
    pub fn state_mut(&mut self) -> &mut S {
        &mut self.state
    }

    /// Records that the state changed since the last [`release_write_lock`](Self::release_write_lock).
    pub fn mark_modified(&mut self) {
        self.modified_during_current_write = true;
    }

    /// Saves a snapshot of the state if it was modified and differs from the current snapshot.
    pub fn release_write_lock(&mut self) {
        self.modified_during_current_write |= self.state.take_modified();
        if self.modified_during_current_write {
            self.history.save_snapshot_if_unique_from_last_snapshot(&self.state);
        }
        self.modified_during_current_write = false;
    }

    /// Runs `f` as one undoable write.
    pub fn write<R>(&mut self, f: impl FnOnce(&mut S) -> R) -> R {
        let result = f(&mut self.state);
        self.release_write_lock();
        result
    }

    pub fn reset(&mut self) {
        self.state.reset();
    }

    pub fn is_reset(&self) -> bool {
        self.state.is_reset()
    }

    /// Returns false when there is nothing to undo. Never saves a snapshot.
    pub fn undo(&mut self) -> bool {
        if !self.history.has_previous_snapshot() {
            return false;
        }
        let snapshot = self.history.move_to_previous_snapshot_and_get().clone();
        self.state.restore_from(&snapshot);
        true
    }

    pub fn redo(&mut self) -> bool {
        if !self.history.has_next_snapshot() {
            return false;
        }
        let snapshot = self.history.move_to_next_snapshot_and_get().clone();
        self.state.restore_from(&snapshot);
        true
    }

    pub fn delete_history(&mut self) {
        self.history.delete_history();
    }

    /// Changes the state and every snapshot alike, for changes that are not the user's and must not be undone.
    pub fn rewrite_all(&mut self, change: impl Fn(&mut S)) {
        self.history.snapshots.iter_mut().for_each(&change);
        change(&mut self.state);
    }

    pub fn history(&self) -> &DomainModelHistory<S> {
        &self.history
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, PartialEq)]
    struct Ints {
        integer: DataComponent<i32>,
        list: ListComponent<i32>,
    }

    impl Ints {
        fn new() -> Self {
            Self { integer: DataComponent::new(0), list: ListComponent::new(10) }
        }
    }

    impl FundamentalComponents for Ints {
        fn reset(&mut self) {
            self.integer.reset();
            self.list.reset();
        }
        fn is_reset(&self) -> bool {
            self.integer.is_reset() && self.list.is_reset()
        }
        fn restore_from(&mut self, snapshot: &Self) {
            self.integer.restore_from(&snapshot.integer);
            self.list.restore_from(&snapshot.list);
        }
        fn take_modified(&mut self) -> bool {
            let a = self.integer.take_modified();
            let b = self.list.take_modified();
            a || b
        }
    }

    #[test]
    fn undo_redo_with_data_component() {
        let mut model = DomainModel::new(Ints::new());
        assert_eq!(*model.state().integer.get(), 0);
        model.write(|s| s.integer.set(1));
        assert_eq!(*model.state().integer.get(), 1);
        model.undo();
        assert_eq!(*model.state().integer.get(), 0);
        model.redo();
        assert_eq!(*model.state().integer.get(), 1);
        model.undo();
        model.write(|s| s.integer.set(2));
        model.redo();
        assert_eq!(*model.state().integer.get(), 2);
        model.undo();
        assert_eq!(*model.state().integer.get(), 0);
    }

    #[test]
    fn undo_redo_with_list_component() {
        let mut model = DomainModel::new(Ints::new());
        model.write(|s| s.list.add(0));
        model.write(|s| s.list.add(1));
        assert_eq!(model.state().list.get(), [0, 1]);
        model.undo();
        assert_eq!(model.state().list.get(), [0]);
        model.undo();
        assert!(model.state().list.is_empty());
        model.redo();
        assert_eq!(model.state().list.get(), [0]);
        model.redo();
        assert_eq!(model.state().list.get(), [0, 1]);
    }

    #[test]
    fn max_number_of_undo_steps() {
        let max = 100;
        let mut model = DomainModel::new(Ints::new());
        for i in 0..max {
            model.write(|s| s.integer.set(i + 1));
        }
        assert_eq!(*model.state().integer.get(), max);
        for i in 0..max - 1 {
            model.undo();
            assert_eq!(*model.state().integer.get(), max - i - 1);
        }
        for _ in 0..10 {
            model.undo();
            assert_eq!(*model.state().integer.get(), 1);
        }
        for i in 0..max - 1 {
            model.redo();
            assert_eq!(*model.state().integer.get(), i + 2);
        }
        for _ in 0..10 {
            model.redo();
            assert_eq!(*model.state().integer.get(), max);
        }
    }

    #[test]
    fn duplicate_states_are_not_saved_for_undo() {
        let mut model = DomainModel::new(Ints::new());
        model.write(|s| s.integer.set(123));
        model.write(|s| s.integer.set(123));
        model.write(|s| s.reset());
        model.write(|s| s.reset());
        assert_eq!(*model.state().integer.get(), 0);
        model.undo();
        assert_eq!(*model.state().integer.get(), 123);
        model.undo();
        assert_eq!(*model.state().integer.get(), 0);
        model.redo();
        assert_eq!(*model.state().integer.get(), 123);
        model.redo();
        assert_eq!(*model.state().integer.get(), 0);
    }

    #[test]
    fn list_component_respects_capacity() {
        let mut list = ListComponent::new(2);
        assert!(list.add(1));
        assert!(list.add(2));
        assert!(!list.add(3));
        assert_eq!(list.get(), [1, 2]);
        assert!(list.set(&[1, 2, 3]).is_err());
        let snapshot = list.clone();
        list.add(4);
        assert_eq!(snapshot.get(), [1, 2]);
    }

    #[test]
    fn delete_history_keeps_only_the_current_state() {
        let mut model = DomainModel::new(Ints::new());
        model.write(|s| s.integer.set(1));
        model.write(|s| s.integer.set(2));
        model.delete_history();
        assert!(!model.undo());
        assert_eq!(*model.state().integer.get(), 2);
        assert_eq!(model.history().len(), 1);
    }
}
