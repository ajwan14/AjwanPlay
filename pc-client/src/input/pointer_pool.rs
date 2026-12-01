pub const MAX_POINTERS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchAction {
    Down = 0,
    Up = 1,
    Move = 2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchPacket {
    pub action: TouchAction,
    pub pointer_id: u8,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Slot {
    active: bool,
    x: f32,
    y: f32,
}

/// Allocates and tracks up to 10 simultaneous Android touch pointers (0..9).
pub struct PointerPool {
    slots: [Slot; MAX_POINTERS],
}

impl Default for PointerPool {
    fn default() -> Self {
        Self::new()
    }
}

impl PointerPool {
    pub fn new() -> Self {
        Self {
            slots: [Slot::default(); MAX_POINTERS],
        }
    }

    pub fn acquire(&mut self, x: f32, y: f32) -> Option<(u8, TouchPacket)> {
        let nx = x.clamp(0.0, 1.0);
        let ny = y.clamp(0.0, 1.0);
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            if !slot.active {
                slot.active = true;
                slot.x = nx;
                slot.y = ny;
                return Some((
                    idx as u8,
                    TouchPacket {
                        action: TouchAction::Down,
                        pointer_id: idx as u8,
                        x: nx,
                        y: ny,
                    },
                ));
            }
        }
        None
    }

    pub fn move_pointer(&mut self, id: u8, x: f32, y: f32) -> Option<TouchPacket> {
        let slot = self.slots.get_mut(id as usize)?;
        if !slot.active {
            return None;
        }
        let nx = x.clamp(0.0, 1.0);
        let ny = y.clamp(0.0, 1.0);
        slot.x = nx;
        slot.y = ny;
        Some(TouchPacket {
            action: TouchAction::Move,
            pointer_id: id,
            x: nx,
            y: ny,
        })
    }

    pub fn release(&mut self, id: u8) -> Option<TouchPacket> {
        let slot = self.slots.get_mut(id as usize)?;
        if !slot.active {
            return None;
        }
        slot.active = false;
        Some(TouchPacket {
            action: TouchAction::Up,
            pointer_id: id,
            x: slot.x,
            y: slot.y,
        })
    }

    /// Releases every active pointer (used on Alt+Tab, disconnect, or panic shortcut).
    pub fn release_all(&mut self) -> Vec<TouchPacket> {
        let mut packets = Vec::new();
        for id in 0..MAX_POINTERS {
            if let Some(pkt) = self.release(id as u8) {
                packets.push(pkt);
            }
        }
        packets
    }

    #[allow(dead_code)]
    pub fn active_count(&self) -> usize {
        self.slots.iter().filter(|s| s.active).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_touch_concurrent_and_panic_release() {
        let mut pool = PointerPool::new();
        let (p0, pkt0) = pool.acquire(0.1, 0.2).unwrap();
        let (p1, _) = pool.acquire(0.5, 0.5).unwrap();
        let (p2, _) = pool.acquire(0.8, 0.7).unwrap();
        assert_eq!(pkt0.action, TouchAction::Down);
        assert_ne!(p0, p1);
        assert_ne!(p1, p2);
        assert_eq!(pool.active_count(), 3);

        let mv = pool.move_pointer(p0, 0.15, 0.25).unwrap();
        assert_eq!(mv.action, TouchAction::Move);

        let all = pool.release_all();
        assert_eq!(all.len(), 3);
        assert_eq!(pool.active_count(), 0);
    }
}
