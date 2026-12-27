//! Fixed-capacity generational object pools for zero-allocation runtime frames.
//!
//! Pre-allocated at city load for glass shards, detached car parts, NPC traffic,
//! pursuit cops, particles, and audio emitters.

/// Generational handle referencing a slot inside a [`FixedPool`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PoolHandle {
    pub index: u32,
    pub generation: u32,
}

#[derive(Debug, Clone)]
struct Slot<T> {
    generation: u32,
    occupied: bool,
    value: T,
}

/// Fixed-capacity pool that never allocates after construction.
#[derive(Debug, Clone)]
pub struct FixedPool<T: Default + Clone> {
    slots: Vec<Slot<T>>,
    free_list: Vec<u32>,
    active_count: usize,
}

impl<T: Default + Clone> FixedPool<T> {
    /// Allocates all `capacity` slots up front.
    pub fn with_capacity(capacity: usize) -> Self {
        let mut slots = Vec::with_capacity(capacity);
        let mut free_list = Vec::with_capacity(capacity);
        for i in (0..capacity).rev() {
            slots.push(Slot {
                generation: 0,
                occupied: false,
                value: T::default(),
            });
            free_list.push(i as u32);
        }
        Self {
            slots,
            free_list,
            active_count: 0,
        }
    }

    /// Spawns a value into a free slot without heap allocation.
    pub fn spawn(&mut self, value: T) -> Option<PoolHandle> {
        let idx = self.free_list.pop()?;
        let slot = &mut self.slots[idx as usize];
        slot.occupied = true;
        slot.value = value;
        self.active_count += 1;
        Some(PoolHandle {
            index: idx,
            generation: slot.generation,
        })
    }

    /// Releases a handle back to the pool and bumps its generation.
    pub fn release(&mut self, handle: PoolHandle) -> bool {
        let Some(slot) = self.slots.get_mut(handle.index as usize) else {
            return false;
        };
        if !slot.occupied || slot.generation != handle.generation {
            return false;
        }
        slot.occupied = false;
        slot.generation = slot.generation.wrapping_add(1);
        self.free_list.push(handle.index);
        self.active_count -= 1;
        true
    }

    /// Returns a shared reference if the handle is still live.
    pub fn get(&self, handle: PoolHandle) -> Option<&T> {
        let slot = self.slots.get(handle.index as usize)?;
        if slot.occupied && slot.generation == handle.generation {
            Some(&slot.value)
        } else {
            None
        }
    }

    /// Returns a mutable reference if the handle is still live.
    pub fn get_mut(&mut self, handle: PoolHandle) -> Option<&mut T> {
        let slot = self.slots.get_mut(handle.index as usize)?;
        if slot.occupied && slot.generation == handle.generation {
            Some(&mut slot.value)
        } else {
            None
        }
    }

    pub fn active_count(&self) -> usize {
        self.active_count
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }
}

/// Pooled glass shard emitted when a car window shatters.
#[derive(Debug, Clone, Default)]
pub struct GlassShard {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub lifetime_sec: f32,
}

/// Pooled detached car part (bumper, hood, door, spoiler, mirror).
#[derive(Debug, Clone, Default)]
pub struct DetachedPart {
    pub part_id: u8,
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub lifetime_sec: f32,
}

/// Pooled NPC traffic vehicle slot.
#[derive(Debug, Clone, Default)]
pub struct TrafficSlot {
    pub car_id_hash: u32,
    pub position: [f32; 3],
    pub speed_mps: f32,
}

/// Pooled police pursuit unit slot.
#[derive(Debug, Clone, Default)]
pub struct CopSlot {
    pub unit_kind: u8,
    pub position: [f32; 3],
    pub heat_target: u8,
}

/// Pooled particle (sparks, tire smoke, engine smoke, nitro flame).
#[derive(Debug, Clone, Default)]
pub struct ParticleSlot {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub ttl_sec: f32,
}

/// Pooled 3D audio emitter slot.
#[derive(Debug, Clone, Default)]
pub struct AudioEmitterSlot {
    pub position: [f32; 3],
    pub gain: f32,
    pub pitch: f32,
}

/// Pre-allocated world pools for a city session.
#[derive(Debug)]
pub struct WorldPools {
    pub glass_shards: FixedPool<GlassShard>,
    pub detached_parts: FixedPool<DetachedPart>,
    pub traffic: FixedPool<TrafficSlot>,
    pub cops: FixedPool<CopSlot>,
    pub particles: FixedPool<ParticleSlot>,
    pub audio_emitters: FixedPool<AudioEmitterSlot>,
}

impl Default for WorldPools {
    fn default() -> Self {
        Self {
            glass_shards: FixedPool::with_capacity(128),
            detached_parts: FixedPool::with_capacity(32),
            traffic: FixedPool::with_capacity(48),
            cops: FixedPool::with_capacity(12),
            particles: FixedPool::with_capacity(512),
            audio_emitters: FixedPool::with_capacity(32),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_reuses_slots_and_invalidates_stale_handles() {
        let mut pool = FixedPool::<GlassShard>::with_capacity(2);
        let h1 = pool
            .spawn(GlassShard {
                position: [1.0, 2.0, 3.0],
                velocity: [0.0, 1.0, 0.0],
                lifetime_sec: 2.5,
            })
            .expect("slot 1");
        let h2 = pool.spawn(GlassShard::default()).expect("slot 2");
        assert!(pool.spawn(GlassShard::default()).is_none(), "pool must enforce fixed capacity");
        assert_eq!(pool.active_count(), 2);

        assert!(pool.release(h1));
        assert!(pool.get(h1).is_none(), "released handle must be invalid");

        let h3 = pool.spawn(GlassShard::default()).expect("reused slot");
        assert_eq!(h3.index, h1.index);
        assert_ne!(h3.generation, h1.generation);
        assert!(pool.get(h1).is_none(), "stale generation must not alias new occupant");
        assert!(pool.get(h3).is_some());
        assert!(pool.release(h2));
        assert!(pool.release(h3));
        assert_eq!(pool.active_count(), 0);
    }
}
