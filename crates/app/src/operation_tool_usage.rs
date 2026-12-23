//! A document-local display index of operation tool links, in program order.
//! Provenance: CamCraft's own setup order and operation records.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use flecs_ecs::core::{DataComponent, WorldGet};
use flecs_ecs::prelude::*;

use crate::schema::{Name, Operation, OperationMeta, SetupDef};

type Index = HashMap<String, Arc<[String]>>;
type Slot = Mutex<Option<(u64, Arc<Index>)>>;

#[derive(Component, Clone, Default)]
pub(crate) struct UsageCache {
    revision: Arc<AtomicU64>,
    index: Arc<Slot>,
    #[cfg(test)]
    builds: Arc<AtomicU64>,
}

fn observe<T: ComponentId + DataComponent>(world: &World, rev: &Arc<AtomicU64>) {
    let rev = Arc::clone(rev);
    world.observer::<flecs::OnSet, &T>()
        .add_event(flecs::OnRemove)
        .each(move |_| { rev.fetch_add(1, Relaxed); });
}

impl UsageCache {
    fn of(world: &World) -> Self {
        if let Some(cache) = world.try_get::<&Self>(Clone::clone) {
            return cache;
        }
        let cache = Self::default();
        world.set(cache.clone());
        // Observe actual writer records, including undo, redo and MCP.
        // Order changes also move the index.
        observe::<Operation>(world, &cache.revision);
        observe::<OperationMeta>(world, &cache.revision);
        observe::<SetupDef>(world, &cache.revision);
        observe::<Name>(world, &cache.revision);
        cache
    }

    fn read(&self, world: &World) -> Arc<Index> {
        let revision = self.revision.load(Relaxed);
        let mut slot = self.index.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((built, index)) = slot.as_ref()
            && *built == revision
        {
            return Arc::clone(index);
        }
        let index = Arc::new(build(world));
        *slot = Some((revision, Arc::clone(&index)));
        #[cfg(test)]
        self.builds.fetch_add(1, Relaxed);
        index
    }
}

fn build(world: &World) -> Index {
    let mut by_tool: HashMap<String, Vec<String>> = HashMap::new();
    for (name, entity) in crate::setup::operation_order(world) {
        let _ = entity.entity_view(world).try_get::<&Operation>(|op| {
            by_tool.entry(op.tool.clone()).or_default().push(name);
        });
    }
    by_tool.into_iter().map(|(tool, names)| (tool, names.into())).collect()
}

/// Shared list for the tool card and editor. A still frame reads no operation.
#[must_use]
pub fn users(world: &World, tool: &str) -> Arc<[String]> {
    UsageCache::of(world).read(world).get(tool).map(Arc::clone).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_s10_unchanged_usage_reads_do_not_rebuild_and_worlds_are_separate() {
        let world = crate::world::new_world();
        let cache = UsageCache::of(&world);
        let first = cache.read(&world);
        assert!(Arc::ptr_eq(&first, &cache.read(&world)));
        assert_eq!(cache.builds.load(Relaxed), 1);
        world.entity().set(Name("new".into()));
        assert!(!Arc::ptr_eq(&first, &cache.read(&world)));
        assert_eq!(cache.builds.load(Relaxed), 2);
        let second = crate::world::new_world();
        let other = UsageCache::of(&second);
        assert!(!Arc::ptr_eq(&first, &other.read(&second)));
        assert_eq!(other.builds.load(Relaxed), 1);
    }
}
