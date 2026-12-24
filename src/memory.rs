//! Hybrid memory management for Frottle.
//!
//! Frottle values are normally allocated and managed as ordinary immutable
//! values. On top of that, the runtime exposes "spaces": occupied slots that
//! can be updated either normally (replace the whole stored value) or
//! differentially (store only a structural diff against the previous value).
//!
//! The policy mirrors the ideas behind differential memory systems such as
//! DiffMem and differentiated/compacting memory managers: the current state of
//! a space is the base value plus a chain of patches, only changed parts are
//! written when a diff is worthwhile, and the chain is compacted into a fresh
//! base once it grows too long. Updates that are not cheaper as diffs fall
//! back to normal replacement, so the manager is hybrid: sometimes diff-based,
//! sometimes normal.

use std::sync::Arc;

use crate::error::{Error, Result};
use crate::eval::{values_equal, Value};

/// A handle to an occupied memory space. The generation makes handles
/// stale-safe: freeing or reusing a slot invalidates older handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpaceRef {
    pub id: usize,
    pub generation: u64,
}

/// One step in a structural patch path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathSeg {
    TupleElem(usize),
    DataField(usize),
    RecordField(String),
}

/// A structural change to a value at `path`.
#[derive(Clone, Debug)]
pub struct Patch {
    pub path: Vec<PathSeg>,
    pub value: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateMode {
    /// Pick diff or normal automatically based on estimated cost and chain length.
    Auto,
    /// Prefer differential storage even when the whole value is replaced.
    ForceDiff,
    /// Always replace the stored value and drop any diff chain.
    ForceNormal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateKind {
    Noop,
    Diff,
    Normal,
}

#[derive(Clone, Debug, Default)]
pub struct MemoryStats {
    pub normal_allocations: usize,
    pub normal_updates: usize,
    pub diff_updates: usize,
    pub noop_updates: usize,
    pub compactions: usize,
    pub frees: usize,
    pub reuses: usize,
    pub patches_stored: usize,
    pub occupied: usize,
    pub total_spaces: usize,
}

pub struct Space {
    occupied: bool,
    generation: u64,
    base: Value,
    patches: Vec<Patch>,
}

pub struct MemoryManager {
    spaces: Vec<Space>,
    free_list: Vec<usize>,
    pub stats: MemoryStats,
    pub max_diff_chain: usize,
}

impl Default for MemoryManager {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryManager {
    pub fn new() -> Self {
        MemoryManager {
            spaces: Vec::new(),
            free_list: Vec::new(),
            stats: MemoryStats::default(),
            max_diff_chain: 8,
        }
    }

    fn validate(&self, handle: SpaceRef) -> Result<&Space> {
        match self.spaces.get(handle.id) {
            Some(space) if space.occupied && space.generation == handle.generation => Ok(space),
            Some(space) if !space.occupied => Err(Error::new(format!(
                "space {} has been freed",
                handle.id
            ))),
            Some(_) => Err(Error::new(format!(
                "stale space handle: space {} was reused",
                handle.id
            ))),
            None => Err(Error::new(format!(
                "invalid space handle {}",
                handle.id
            ))),
        }
    }

    /// Normal allocation: occupy a fresh (or recycled) space with `value`.
    pub fn alloc(&mut self, value: Value) -> SpaceRef {
        let id = if let Some(id) = self.free_list.pop() {
            self.stats.reuses += 1;
            let space = &mut self.spaces[id];
            space.occupied = true;
            space.generation += 1;
            space.base = value;
            space.patches.clear();
            id
        } else {
            let id = self.spaces.len();
            self.spaces.push(Space {
                occupied: true,
                generation: 1,
                base: value,
                patches: Vec::new(),
            });
            id
        };
        self.stats.normal_allocations += 1;
        self.stats.occupied += 1;
        self.stats.total_spaces = self.spaces.len();
        SpaceRef {
            id,
            generation: self.spaces[id].generation,
        }
    }

    pub fn read(&self, handle: SpaceRef) -> Result<Value> {
        let space = self.validate(handle)?;
        if space.patches.is_empty() {
            return Ok(space.base.clone());
        }
        apply_patches(&space.base, &space.patches)
    }

    /// Update an occupied space using the hybrid policy.
    pub fn update(
        &mut self,
        handle: SpaceRef,
        new_value: Value,
        mode: UpdateMode,
    ) -> Result<UpdateKind> {
        self.validate(handle)?;
        if mode == UpdateMode::ForceNormal {
            let space = &mut self.spaces[handle.id];
            space.base = new_value;
            space.patches.clear();
            self.stats.normal_updates += 1;
            return Ok(UpdateKind::Normal);
        }
        let current = self.read(handle)?;
        if values_equal(&current, &new_value) {
            self.stats.noop_updates += 1;
            return Ok(UpdateKind::Noop);
        }

        let patches = diff_values(&current, &new_value);
        let full_cost = value_size(&new_value).max(1);
        let diff_cost: usize = patches.iter().map(|p| value_size(&p.value)).sum();
        let chain_len = self.validate(handle)?.patches.len();
        let room_in_chain = chain_len < self.max_diff_chain;

        let use_diff = match mode {
            UpdateMode::ForceNormal => false,
            UpdateMode::ForceDiff => !patches.is_empty() && room_in_chain,
            UpdateMode::Auto => !patches.is_empty() && diff_cost < full_cost && room_in_chain,
        };

        if use_diff {
            let added = patches.len();
            let space = &mut self.spaces[handle.id];
            space.patches.extend(patches);
            self.stats.diff_updates += 1;
            self.stats.patches_stored += added;
            if space.patches.len() >= self.max_diff_chain {
                let materialized = apply_patches(&space.base, &space.patches)?;
                space.base = materialized;
                space.patches.clear();
                self.stats.compactions += 1;
            }
            Ok(UpdateKind::Diff)
        } else {
            let space = &mut self.spaces[handle.id];
            space.base = new_value;
            space.patches.clear();
            self.stats.normal_updates += 1;
            Ok(UpdateKind::Normal)
        }
    }

    /// Force materialization of a space's diff chain into its base value.
    pub fn compact(&mut self, handle: SpaceRef) -> Result<()> {
        let has_patches = !self.validate(handle)?.patches.is_empty();
        if !has_patches {
            return Ok(());
        }
        let space = &mut self.spaces[handle.id];
        let materialized = apply_patches(&space.base, &space.patches)?;
        space.base = materialized;
        space.patches.clear();
        self.stats.compactions += 1;
        Ok(())
    }

    pub fn free(&mut self, handle: SpaceRef) -> Result<()> {
        self.validate(handle)?;
        let space = &mut self.spaces[handle.id];
        space.occupied = false;
        space.generation += 1;
        space.base = Value::Unit;
        space.patches.clear();
        self.free_list.push(handle.id);
        self.stats.frees += 1;
        self.stats.occupied -= 1;
        Ok(())
    }

    pub fn alive(&self, handle: SpaceRef) -> bool {
        matches!(
            self.spaces.get(handle.id),
            Some(space) if space.occupied && space.generation == handle.generation
        )
    }

    pub fn diff_depth(&self, handle: SpaceRef) -> Result<usize> {
        Ok(self.validate(handle)?.patches.len())
    }

    pub fn is_diff(&self, handle: SpaceRef) -> Result<bool> {
        Ok(!self.validate(handle)?.patches.is_empty())
    }

    pub fn active_patches(&self) -> usize {
        self.spaces.iter().map(|s| s.patches.len()).sum()
    }

    pub fn reset_stats(&mut self) {
        let occupied = self.spaces.iter().filter(|s| s.occupied).count();
        let total_spaces = self.spaces.len();
        self.stats = MemoryStats {
            occupied,
            total_spaces,
            ..MemoryStats::default()
        };
    }

    pub fn stats_summary(&self) -> String {
        format!(
            "spaces={} occupied={} free={} normalAllocs={} normalUpdates={} diffUpdates={} noops={} compactions={} frees={} reuses={} patchesStored={} activePatches={}",
            self.stats.total_spaces,
            self.stats.occupied,
            self.stats.total_spaces - self.stats.occupied,
            self.stats.normal_allocations,
            self.stats.normal_updates,
            self.stats.diff_updates,
            self.stats.noop_updates,
            self.stats.compactions,
            self.stats.frees,
            self.stats.reuses,
            self.stats.patches_stored,
            self.active_patches(),
        )
    }
}

/// Compute a structural diff between two values. If the values have the same
/// container shape the diff descends into changed children; otherwise the
/// diff is a replacement of the whole subtree at the current path.
pub fn diff_values(old: &Value, new: &Value) -> Vec<Patch> {
    let mut out = Vec::new();
    let mut path = Vec::new();
    diff_into(old, new, &mut path, &mut out);
    out
}

fn diff_into(old: &Value, new: &Value, path: &mut Vec<PathSeg>, out: &mut Vec<Patch>) {
    if values_equal(old, new) {
        return;
    }
    match (old, new) {
        (Value::Tuple(a), Value::Tuple(b)) if a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
                path.push(PathSeg::TupleElem(i));
                diff_into(x, y, path, out);
                path.pop();
            }
        }
        (Value::Data(n1, f1), Value::Data(n2, f2)) if n1 == n2 && f1.len() == f2.len() => {
            for (i, (x, y)) in f1.iter().zip(f2.iter()).enumerate() {
                path.push(PathSeg::DataField(i));
                diff_into(x, y, path, out);
                path.pop();
            }
        }
        (Value::Record(n1, f1), Value::Record(n2, f2))
            if n1 == n2
                && f1.len() == f2.len()
                && f1.iter().zip(f2.iter()).all(|((a, _), (b, _))| a == b) =>
        {
            for ((name, x), (_, y)) in f1.iter().zip(f2.iter()) {
                path.push(PathSeg::RecordField(name.clone()));
                diff_into(x, y, path, out);
                path.pop();
            }
        }
        _ => out.push(Patch {
            path: path.clone(),
            value: new.clone(),
        }),
    }
}

/// Apply a chain of patches to a base value.
pub fn apply_patches(base: &Value, patches: &[Patch]) -> Result<Value> {
    let mut value = base.clone();
    for patch in patches {
        value = apply_patch(&value, &patch.path, &patch.value)?;
    }
    Ok(value)
}

fn apply_patch(current: &Value, path: &[PathSeg], new_value: &Value) -> Result<Value> {
    if path.is_empty() {
        return Ok(new_value.clone());
    }
    match (&path[0], current) {
        (PathSeg::TupleElem(i), Value::Tuple(elems)) => {
            if *i >= elems.len() {
                return Err(Error::new(format!(
                    "diff patch tuple index {} out of range",
                    i
                )));
            }
            let mut elems = elems.clone();
            let updated = apply_patch(&elems[*i], &path[1..], new_value)?;
            elems[*i] = updated;
            Ok(Value::Tuple(elems))
        }
        (PathSeg::DataField(i), Value::Data(name, fields)) => {
            if *i >= fields.len() {
                return Err(Error::new(format!(
                    "diff patch constructor field {} out of range",
                    i
                )));
            }
            let mut fields = fields.as_ref().clone();
            let updated = apply_patch(&fields[*i], &path[1..], new_value)?;
            fields[*i] = updated;
            Ok(Value::Data(name.clone(), Arc::new(fields)))
        }
        (PathSeg::RecordField(fname), Value::Record(name, fields)) => {
            let idx = fields
                .iter()
                .position(|(n, _)| n == fname)
                .ok_or_else(|| {
                    Error::new(format!(
                        "diff patch references unknown field `{}`",
                        fname
                    ))
                })?;
            let mut fields = fields.as_ref().clone();
            let updated = apply_patch(&fields[idx].1, &path[1..], new_value)?;
            fields[idx].1 = updated;
            Ok(Value::Record(name.clone(), Arc::new(fields)))
        }
        _ => Err(Error::new("diff patch path does not match value shape")),
    }
}

/// Rough storage cost estimate for a value, used by the hybrid policy.
pub fn value_size(value: &Value) -> usize {
    match value {
        Value::Int(_)
        | Value::Float(_)
        | Value::Bool(_)
        | Value::String(_)
        | Value::Unit
        | Value::Closure(_)
        | Value::Function(_)
        | Value::Builtin(_)
        | Value::Space(_)
        | Value::Mapped(_) => 1,
        Value::Tuple(elems) => 1 + elems.iter().map(value_size).sum::<usize>(),
        Value::Data(_, fields) => 1 + fields.iter().map(value_size).sum::<usize>(),
        Value::Record(_, fields) => 1 + fields.iter().map(|(_, v)| value_size(v)).sum::<usize>(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_is_structural() {
        let old = Value::Tuple(vec![
            Value::Int(1),
            Value::Tuple(vec![Value::Int(2), Value::Int(3)]),
        ]);
        let new = Value::Tuple(vec![
            Value::Int(1),
            Value::Tuple(vec![Value::Int(2), Value::Int(9)]),
        ]);
        let patches = diff_values(&old, &new);
        assert_eq!(patches.len(), 1);
        assert_eq!(
            patches[0].path,
            vec![PathSeg::TupleElem(1), PathSeg::TupleElem(1)]
        );
        let applied = apply_patches(&old, &patches).unwrap();
        assert!(values_equal(&applied, &new));
    }

    #[test]
    fn hybrid_policy_and_compaction() {
        let mut mem = MemoryManager::new();
        let handle = mem.alloc(Value::Tuple(vec![Value::Int(1), Value::Int(2)]));
        // Partial update is cheaper as a diff.
        let kind = mem
            .update(
                handle,
                Value::Tuple(vec![Value::Int(1), Value::Int(9)]),
                UpdateMode::Auto,
            )
            .unwrap();
        assert_eq!(kind, UpdateKind::Diff);
        assert!(mem.is_diff(handle).unwrap());
        // Replacing a scalar value with another scalar is normal.
        let scalar = mem.alloc(Value::Int(1));
        let kind = mem
            .update(scalar, Value::Int(2), UpdateMode::Auto)
            .unwrap();
        assert_eq!(kind, UpdateKind::Normal);
        assert!(!mem.is_diff(scalar).unwrap());
        // Repeated diffs compact when the chain fills up.
        for i in 0..mem.max_diff_chain {
            mem.update(
                handle,
                Value::Tuple(vec![Value::Int(1), Value::Int(100 + i as i64)]),
                UpdateMode::Auto,
            )
            .unwrap();
        }
        assert_eq!(mem.diff_depth(handle).unwrap(), 1);
        assert!(mem.stats.compactions >= 1);
        assert!(values_equal(
            &mem.read(handle).unwrap(),
            &Value::Tuple(vec![Value::Int(1), Value::Int(107)])
        ));
    }

    #[test]
    fn freed_and_reused_handles_are_stale_safe() {
        let mut mem = MemoryManager::new();
        let a = mem.alloc(Value::Int(1));
        mem.free(a).unwrap();
        assert!(!mem.alive(a));
        assert!(mem.read(a).is_err());
        let b = mem.alloc(Value::Int(2));
        assert_eq!(a.id, b.id);
        assert!(!mem.alive(a));
        assert!(mem.alive(b));
        assert!(matches!(mem.read(b).unwrap(), Value::Int(2)));
    }
}
